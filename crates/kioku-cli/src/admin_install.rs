//! `kioku admin install`: shows what the installer would write in each platform that is on the machine, one verdict for each
//! file. Without `--yes` it only reads: it writes nothing, starts no tool, opens no house and never prints a value of the
//! user. With `--yes` the plan is the same and `install_yes` writes it.

use crate::admin::say;
use crate::admin_detect::{Status, Surroundings};
use crate::admin_hookup::{NO_MCP_NOTE, Setup, Shown, builder, unknown_platform};
use crate::admin_modes::switch;
use crate::failure::Failure;
use crate::hookup_trust::{check_trusted, line_text, mcp_beside, running_executable};
use crate::install_check::who_runs;
use crate::install_file::{Judged, Target, Verdict, judge, shown};
use crate::install_foreign::known_in;
use crate::install_house::{House, find_house};
use crate::install_modes::{Mode, Wanted, before, find_agents};
use crate::install_other::others;
use crate::install_package::{Package, open as open_package, skipped};
use crate::install_package_plan::add;
use crate::install_plan::{Folders, build};
use crate::install_refusal::refusal;
use crate::install_rows::{Row, choose, status_line};
use crate::install_server::Server;
use crate::install_sha::of_value;
use crate::install_state::folder_of;
use crate::install_yes::{Ask, install};
use crate::session::declared_agent;
use crate::uninstall_manifest::{Loaded, open};
use std::fmt::Write;
use std::path::Path;

/// The command that adds the server for assistants to Claude Code.
pub(crate) const MCP_COMMAND: &str = "command claude mcp add-json kioku --scope user";

/// What the owner asked for.
#[derive(Debug, Eq, PartialEq)]
pub struct Request {
    /// The mode: one agent for every platform, or one for each. Without it, the simple one.
    pub mode: Option<Mode>,
    /// The agent that every platform starts, in the simple mode.
    pub agent: Option<String>,
    /// The agent of some platforms in the multi mode, each one as a platform and a name.
    pub agent_for: Vec<(String, String)>,
    /// The platforms to limit the run to, with commas between them.
    pub only: Option<String>,
    /// The owner of a house that is opened.
    pub owner: Option<String>,
    /// The folder where a house is opened.
    pub home: Option<String>,
    /// The folder of the settings of Claude Code.
    pub claude_dir: Option<String>,
    /// The folder of a package whose files and settings the run puts too.
    pub package: Option<String>,
    /// Whether to replace the hooks of a Kioku that the installer did not put with its own.
    pub adopt: bool,
    /// Whether to write.
    pub yes: bool,
}

/// What the plan holds for one platform.
pub(crate) struct Planned {
    pub(crate) name: &'static str,
    pub(crate) line: String,
    pub(crate) files: Vec<(Target, Judged)>,
    /// The server for assistants that Claude Code takes by a command.
    pub(crate) command: Option<Server>,
}

fn plan(
    row: &Row,
    hookup: &Shown,
    setup: &Setup<'_>,
    (folders, adopt, loaded, package): (&Folders, bool, Option<&Loaded>, Option<&Package>),
) -> Result<Planned, Failure> {
    let mut built = build(row.name, (hookup, setup), folders)?;
    if let Some(package) = package {
        add(package, row.name, folders, &mut built.files)?;
    }
    let files = built.files.into_iter().map(|mut target| {
        target.adopt = adopt;
        target.known = known_in(loaded, &target.path);
        let judged = judge(&target);
        (target, judged)
    });
    let program = match &row.status {
        Status::Found { program, .. } => Some(program.clone()),
        _ => None,
    };
    let before = loaded.and_then(|manifest| manifest.server.as_ref());
    let command = built.server.map(|value| Server {
        added: before.is_some_and(|added| added.sha == of_value(&value)),
        value,
        program,
        config: folders.claude_given.clone(),
    });
    Ok(Planned {
        name: row.name,
        line: status_line(row.name, &row.status),
        files: files.collect(),
        command,
    })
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
        if let Some(server) = &platform.command {
            let verb = if server.added {
                "unchanged"
            } else {
                run = run.saturating_add(1);
                "would run"
            };
            writeln!(text, "{MCP_COMMAND} | {verb}\n  server {}", server.value).ok();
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
    let given = given.map(|dir| around.cwd.join(dir));
    Folders {
        claude: given.clone().unwrap_or_else(|| home.join(".claude")),
        claude_given: given,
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
    let installed = before(&user, request.mode)?;
    let mode = request.mode.unwrap_or(Mode::Simple);
    let given = (request.agent.as_deref(), request.agent_for.as_slice());
    if let Some(loaded) = &installed {
        let names = loaded.platforms();
        let inside: Vec<(String, String)> = (request.agent_for.iter())
            .filter(|(platform, _)| names.contains(&platform.as_str()))
            .cloned()
            .collect();
        if Wanted::new(mode, (given.0, &inside), &names)?.changes(loaded) {
            let wanted = Wanted::new(mode, given, &names)?;
            return switch(request, (loaded, wanted), house, out);
        }
    }
    let rows = choose(request.only.as_deref(), &around)?;
    let chosen: Vec<&str> = rows
        .iter()
        .filter(|row| row.chosen)
        .map(|row| row.name)
        .collect();
    let wanted = Wanted::new(mode, given, &chosen)?;
    let package = (request.package.as_ref())
        .map(|dir| open_package(&around.cwd.join(dir), &user))
        .transpose()?;
    let agents = find_agents(&wanted, &house)?;
    let exe = running_executable()?;
    let mcp = mcp_beside(&exe)?;
    check_trusted(&exe, mcp.as_deref())?;
    let exe_text = line_text("the executable path", &exe)?;
    let mcp_text = mcp
        .as_deref()
        .map(|path| line_text("the kioku-mcp path", path))
        .transpose()?;
    let home = line_text("the house path", house.path())?;
    let folders = folders_of(request, &around, &user);
    let manifest = open(&folder_of(&user)).ok().flatten();
    let (mut planned, mut notes) = (Vec::new(), Vec::new());
    for row in rows.iter().filter(|row| row.chosen) {
        let setup = Setup {
            agent: wanted.of(row.name).unwrap_or_default(),
            home: &home,
            exe: &exe_text,
            mcp: mcp_text.as_deref(),
        };
        let make = builder(row.name).ok_or_else(|| unknown_platform(row.name))?;
        let hookup = make(&setup)?;
        if hookup.notes.iter().any(|note| note == NO_MCP_NOTE)
            && !notes.iter().any(|note| note == NO_MCP_NOTE)
        {
            notes.push(NO_MCP_NOTE.to_owned());
        }
        let seen = (&folders, request.adopt, manifest.as_ref(), package.as_ref());
        planned.push(plan(row, &hookup, &setup, seen)?);
    }
    notes.extend(package.iter().flat_map(|package| skipped(package, &chosen)));
    if let Some(failure) = refusal(&planned, &wanted) {
        return Err(failure);
    }
    if request.yes {
        let ask = Ask {
            house,
            wanted: &wanted,
            agents: &agents,
            texts: (&home, &exe_text),
            user: &user,
            shown: (&planned, &rows),
            notes,
            package: package.as_ref().map(Package::record),
        };
        return install(ask, out);
    }
    let lead = lead(&wanted, (&house, &home), &agents, planned.len());
    let mut text = render(&planned, &rows, (lead, notes));
    text.push_str("nothing was changed: add --yes to do it\n");
    say(out, &text)
}

/// The first lines of the preview: the mode, the house and the agents.
fn lead(
    wanted: &Wanted,
    (house, home): (&House, &str),
    agents: &[(String, bool)],
    count: usize,
) -> String {
    let mut lead = wanted.head(count);
    match house {
        House::Exists { .. } => writeln!(lead, "house | exists | {home}").ok(),
        House::Opens { owner, .. } => {
            writeln!(lead, "house | would open | {home} | owner {owner}").ok()
        }
    };
    for (agent, registered) in agents {
        let verb = if *registered {
            "registered"
        } else {
            "would register"
        };
        writeln!(lead, "agent | {verb} | {agent}").ok();
    }
    lead
}
