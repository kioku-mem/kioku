//! `kioku admin install`: shows what the installer would write in each platform that is on the machine, one verdict for each
//! file. Without `--yes` it only reads: it writes nothing, starts no tool, opens no house and never prints a value of the
//! user. With `--yes` the plan is the same and `install_yes` writes it.

use crate::admin::say;
use crate::admin_detect::{Status, Surroundings};
use crate::admin_hookup::{NO_MCP_NOTE, Setup, Shown, builder, unknown_platform};
use crate::failure::Failure;
use crate::hookup_trust::{check_trusted, line_text, mcp_beside, running_executable};
use crate::install_check::who_runs;
use crate::install_file::{Judged, Target, Verdict, judge, shown};
use crate::install_house::{House, find_agent, find_house};
use crate::install_other::others;
use crate::install_plan::{Folders, build};
use crate::install_rows::{Row, choose, status_line};
use crate::install_yes::{Ask, install};
use crate::session::declared_agent;
use serde_json::Value;
use std::fmt::Write;
use std::path::Path;

/// The command that adds the server for assistants to Claude Code.
pub(crate) const MCP_COMMAND: &str = "command claude mcp add-json kioku --scope user";

/// What the owner asked for.
#[derive(Debug, Eq, PartialEq)]
pub struct Request {
    /// The agent that every platform starts.
    pub agent: Option<String>,
    /// The platforms to limit the run to, with commas between them.
    pub only: Option<String>,
    /// The owner of a house that is opened.
    pub owner: Option<String>,
    /// The folder where a house is opened.
    pub home: Option<String>,
    /// The folder of the settings of Claude Code.
    pub claude_dir: Option<String>,
    /// Whether to write.
    pub yes: bool,
}

/// What the plan holds for one platform.
pub(crate) struct Planned {
    pub(crate) name: &'static str,
    pub(crate) line: String,
    pub(crate) files: Vec<(Target, Judged)>,
    /// The server for assistants that Claude Code takes by a command, and whether the program can run it.
    pub(crate) command: Option<(Value, bool)>,
}

fn plan(
    row: &Row,
    hookup: &Shown,
    setup: &Setup<'_>,
    folders: &Folders,
) -> Result<Planned, Failure> {
    let built = build(row.name, (hookup, setup), folders)?;
    let files = built.files.into_iter().map(|target| {
        let judged = judge(&target);
        (target, judged)
    });
    let runs = matches!(row.status, Status::Found { .. });
    Ok(Planned {
        name: row.name,
        line: status_line(row.name, &row.status),
        files: files.collect(),
        command: built.server.map(|server| (server, runs)),
    })
}

/// The refusal for the files and commands that stop the run, with a line for each and the way forward.
fn refusal(planned: &[Planned], agent: &str) -> Option<Failure> {
    let mut problems: Vec<(&str, String)> = Vec::new();
    for platform in planned {
        for (target, judged) in &platform.files {
            if let Verdict::Manual(cause) | Verdict::Refused(cause) = &judged.verdict {
                problems.push((platform.name, format!("{} {cause}", shown(&target.path))));
            }
        }
        if platform.command.as_ref().is_some_and(|(_, runs)| !runs) {
            problems.push((
                platform.name,
                format!("{MCP_COMMAND} cannot run here: claude was not found on this machine; run it by hand when it is installed"),
            ));
        }
    }
    let ((_, first), others) = problems.split_first()?;
    let mut message = first.clone();
    for (_, text) in others {
        write!(message, "\nhint: also {text}").ok();
    }
    let stopped: Vec<&str> = problems.iter().map(|(name, _)| *name).collect();
    let left: Vec<&str> = planned
        .iter()
        .map(|platform| platform.name)
        .filter(|name| !stopped.contains(name))
        .collect();
    if !left.is_empty() {
        write!(
            message,
            "\nhint: run again with --only {} to leave the others out",
            left.join(",")
        )
        .ok();
    }
    let mut seen: Vec<&str> = Vec::new();
    for name in stopped {
        if !seen.contains(&name) {
            seen.push(name);
            write!(message, "\nhint: the block that would be added is printed by `kioku admin hookup {name} --agent {agent}`").ok();
        }
    }
    Some(Failure::refused(message))
}

fn file_lines(target: &Target, judged: &Judged) -> String {
    let path = shown(&target.path);
    let mut text = match &judged.verdict {
        Verdict::Create => format!("file {path} | would create\n"),
        Verdict::Update => format!(
            "file {path} | would update | {} | would back up\n",
            judged.added.join(" | ")
        ),
        _ => format!("file {path} | unchanged\n"),
    };
    for line in &target.shows {
        writeln!(text, "{line}").ok();
    }
    text
}

/// The platforms of the plan, then the notes and the counts.
fn render(planned: &[Planned], rows: &[Row], (lead, mut notes): (String, Vec<String>)) -> String {
    let (mut update, mut create, mut keep, mut run) = (0_usize, 0_usize, 0_usize, 0_usize);
    let mut text = lead;
    for row in rows {
        let Some(platform) = planned.iter().find(|platform| platform.name == row.name) else {
            writeln!(text, "{} | skipped", status_line(row.name, &row.status)).ok();
            continue;
        };
        writeln!(text, "{}", platform.line).ok();
        for (target, judged) in &platform.files {
            text.push_str(&file_lines(target, judged));
            match judged.verdict {
                Verdict::Create => create = create.saturating_add(1),
                Verdict::Update => update = update.saturating_add(1),
                _ => keep = keep.saturating_add(1),
            }
            for name in others(target) {
                notes.push(format!(
                    "another memory is set up in {}: {name}",
                    shown(&target.path)
                ));
            }
        }
        if let Some((server, _)) = &platform.command {
            run = run.saturating_add(1);
            writeln!(text, "{MCP_COMMAND} | would run\n  server {server}").ok();
        }
    }
    for note in notes {
        writeln!(text, "note: {note}").ok();
    }
    writeln!(
        text,
        "plan | update {update} | create {create} | unchanged {keep} | run {run}"
    )
    .ok();
    text
}

/// The folders where the platforms keep their settings.
fn folders_of(request: &Request, around: &Surroundings, home: &Path) -> Folders {
    let given = request
        .claude_dir
        .as_ref()
        .map(std::ffi::OsString::from)
        .or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").filter(|value| !value.is_empty()));
    Folders {
        claude: given.map_or_else(|| home.join(".claude"), |dir| around.cwd.join(dir)),
        gemini: home.join(".gemini").join("config"),
        opencode: home.join(".config").join("opencode"),
    }
}

/// Shows the plan of an install and, with `--yes`, writes it.
///
/// # Errors
/// Returns a refusal for each check of the order of work that fails, and for a file or a command that stops the run.
pub(crate) fn run(request: &Request, out: &mut dyn std::io::Write) -> Result<(), Failure> {
    let caller = declared_agent()?;
    let house = find_house(
        (request.home.as_deref(), request.owner.as_deref()),
        caller.as_deref(),
    )?;
    if request.yes {
        who_runs()?;
    }
    let around = Surroundings::read()?;
    let Some(user) = around.home.clone() else {
        return Err(Failure::refused(
            "HOME is not set to an absolute path, so the settings of the tools cannot be found",
        ));
    };
    let rows = choose(request.only.as_deref(), &around)?;
    let (agent, registered) = find_agent(request.agent.as_deref(), &house)?;
    let exe = running_executable()?;
    let mcp = mcp_beside(&exe)?;
    check_trusted(&exe, mcp.as_deref())?;
    let exe_text = line_text("the executable path", &exe)?;
    let mcp_text = mcp
        .as_deref()
        .map(|path| line_text("the kioku-mcp path", path))
        .transpose()?;
    let home = line_text("the house path", house.path())?;
    let setup = Setup {
        agent: &agent,
        home: &home,
        exe: &exe_text,
        mcp: mcp_text.as_deref(),
    };
    let folders = folders_of(request, &around, &user);
    let (mut planned, mut notes) = (Vec::new(), Vec::new());
    for row in rows.iter().filter(|row| row.chosen) {
        let make = builder(row.name).ok_or_else(|| unknown_platform(row.name))?;
        let hookup = make(&setup)?;
        if hookup.notes.iter().any(|note| note == NO_MCP_NOTE)
            && !notes.iter().any(|note| note == NO_MCP_NOTE)
        {
            notes.push(NO_MCP_NOTE.to_owned());
        }
        planned.push(plan(row, &hookup, &setup, &folders)?);
    }
    if let Some(failure) = refusal(&planned, &agent) {
        return Err(failure);
    }
    if request.yes {
        let ask = Ask {
            house,
            agent: &agent,
            registered,
            texts: (&home, &exe_text),
            user: &user,
            shown: (&planned, &rows),
            notes,
        };
        return install(ask, out);
    }
    let mut lead = format!(
        "install | mode simple | agent {agent} | {} platforms\n",
        planned.len()
    );
    match &house {
        House::Exists { .. } => writeln!(lead, "house | exists | {home}").ok(),
        House::Opens { owner, .. } => {
            writeln!(lead, "house | would open | {home} | owner {owner}").ok()
        }
    };
    let verb = if registered {
        "registered"
    } else {
        "would register"
    };
    writeln!(lead, "agent | {verb} | {agent}").ok();
    let mut text = render(&planned, &rows, (lead, notes));
    text.push_str("nothing was changed: add --yes to do it\n");
    say(out, &text)
}
