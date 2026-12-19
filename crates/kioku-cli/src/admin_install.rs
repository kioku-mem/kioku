//! `kioku admin install`: shows what the installer would write in each platform that is on the machine, one verdict for each
//! file. Without `--yes` it writes nothing, opens no house and never prints a value of the user; the only commands that it
//! runs are `opencode --version` when `opencode` is found (to pick the 1.x or 2.x form) and the checks of the requirements
//! of a package. With `--yes` the requirements that are missing are put first, the plan is the same and `install_yes`
//! writes it.

use crate::admin::say;
use crate::admin_detect::{Status, Surroundings};
use crate::admin_hookup::{NO_MCP_NOTE, Setup, Shown, written_home};
use crate::admin_modes::switch;
use crate::failure::Failure;
use crate::hookup_opencode::{OpenCodeLine, probe_version};
use crate::hookup_trust::{check_trusted, mcp_beside, path_text, running_executable, trust_notes};
use crate::install_agents::hookup_of;
use crate::install_check::who_runs;
use crate::install_checks_run::{checked, would};
use crate::install_file::{Judged, NOT_OURS, Target, Verdict, judge};
use crate::install_fill::owner_of;
use crate::install_foreign::known_in;
use crate::install_house::find_house;
use crate::install_modes::{Mode, Wanted, before, find_agents};
use crate::install_package::{Package, open as open_package};
use crate::install_package_plan::{add, skipped};
use crate::install_plan::{Folders, build};
use crate::install_preview::{lead, render};
use crate::install_questions::{answered, ids_answered};
use crate::install_refusal::refusal;
use crate::install_requires_run::{Marks, settle};
use crate::install_rows::{Row, status_line};
use crate::install_server::Server;
use crate::install_sha::of_value;
use crate::install_state::folder_of;
use crate::install_yes::{Ask, install};
use crate::session::declared_agent;
use crate::uninstall_manifest::{Loaded, open};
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
    /// The answers to the questions of the package, each as the id of its question and the answer.
    pub answers: Vec<(String, String)>,
    /// Whether to replace the hooks of a Kioku that the installer did not put with its own.
    pub adopt: bool,
    /// `--yes`: write what the preview shows, instead of only showing it.
    pub yes: bool,
}

/// What the plan holds for one platform.
pub(crate) struct Planned {
    pub(crate) name: &'static str,
    pub(crate) line: String,
    pub(crate) files: Vec<(Target, Judged)>,
    /// The server for assistants that Claude Code takes by a command.
    pub(crate) command: Option<Server>,
    /// What the run says of the files of the platform that it leaves out.
    pub(crate) notes: Vec<String>,
    /// Whether the plan includes hooks for this platform.
    pub(crate) hooks: bool,
}

pub(crate) fn plan(
    row: &Row,
    (hookup, setup, marks): (&Shown, &Setup<'_>, &Marks<'_>),
    (adopt, loaded, package): (bool, Option<&Loaded>, Option<&Package>),
) -> Result<Planned, Failure> {
    let folders = marks.folders;
    let mut built = build(row.name, (hookup, setup), folders)?;
    if let Some(package) = package {
        add(package, (row.name, setup.agent), marks, &mut built.files)?;
    }
    let (mut files, mut notes) = (Vec::new(), Vec::new());
    for mut target in built.files {
        target.adopt = adopt;
        target.known = known_in(loaded, &target.path);
        let judged = judge(&target);
        if let Some(note) = &target.theirs
            && judged.verdict == Verdict::Refused(NOT_OURS.to_owned())
        {
            notes.push(note.clone());
            continue;
        }
        files.push((target, judged));
    }
    let program = match &row.status {
        Status::Found { program, .. } => Some(program.clone()),
        _ => None,
    };
    let before = loaded.and_then(|manifest| manifest.server.as_ref());
    let command = built.server.map(|value| {
        let in_manifest = before.is_some_and(|added| added.sha == of_value(&value));
        let (in_state, taken) = if in_manifest {
            (false, false)
        } else {
            crate::install_server::state_of(&value, folders.claude_given.as_deref(), &folders.user)
        };
        Server {
            added: in_manifest || in_state,
            taken,
            value,
            program,
            config: folders.claude_given.clone(),
        }
    });
    Ok(Planned {
        name: row.name,
        line: status_line(row.name, &row.status),
        files,
        command,
        notes,
        hooks: setup.hooks,
    })
}

/// The folders where the platforms keep their settings; `claude_dir` is the folder of Claude Code that `--claude-dir` gives.
pub(crate) fn folders_of(claude_dir: Option<&str>, around: &Surroundings, home: &Path) -> Folders {
    let given = claude_dir
        .map(std::ffi::OsString::from)
        .or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").filter(|value| !value.is_empty()));
    let given = given.map(|dir| around.cwd.join(dir));
    let opencode = crate::install_folders::opencode_dir(Some(home), &around.cwd)
        .unwrap_or_else(|| home.join(".config").join("opencode"));
    Folders {
        claude: given.clone().unwrap_or_else(|| home.join(".claude")),
        claude_given: given,
        gemini: home.join(".gemini").join("config"),
        opencode,
        user: home.to_path_buf(),
        app_data: around.app_data.clone(),
        cwd: around.cwd.clone(),
    }
}

/// The package of the run, read and checked, with the answers of the run; none without `--package`.
fn opened(
    request: &Request,
    around: &Surroundings,
    user: &Path,
) -> Result<Option<Package>, Failure> {
    let Some(dir) = &request.package else {
        return Ok(None);
    };
    let package = open_package(&around.cwd.join(dir), user)?;
    answered(package, &request.answers).map(Some)
}

fn plan_chosen(
    request: &Request,
    rows: &[Row],
    wanted: &Wanted,
    texts: (&str, Option<&str>, &str),
    marks: &Marks<'_>,
    user: &Path,
    package: Option<&Package>,
) -> Result<(Vec<Planned>, Vec<String>), Failure> {
    let manifest = open(&folder_of(user)).ok().flatten();
    let (mut planned, mut notes) = (Vec::new(), trust_notes());
    for row in rows.iter().filter(|row| row.chosen) {
        let opencode = match &row.status {
            Status::Found { program, .. } if row.name == "opencode" => probe_version(program),
            _ => OpenCodeLine::V2,
        };
        let setup = Setup {
            agent: wanted.of(row.name).unwrap_or_default(),
            home: written_home(texts.2, Some(user)),
            exe: texts.0,
            mcp: texts.1,
            hooks: row.name != "opencode" || opencode.supports_plugin(),
            opencode,
        };
        let hookup = hookup_of(row.name, &setup)?;
        if hookup.notes.iter().any(|note| note == NO_MCP_NOTE)
            && !notes.iter().any(|note| note == NO_MCP_NOTE)
        {
            notes.push(NO_MCP_NOTE.to_owned());
        }
        let seen = (request.adopt, manifest.as_ref(), package);
        planned.push(plan(row, (&hookup, &setup, marks), seen)?);
    }
    Ok((planned, notes))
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
        let var = kioku_core::platform::USER_HOME_VAR;
        return Err(Failure::refused(format!(
            "{var} is not set to an absolute path, so the settings of the tools cannot be found"
        )));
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
    let package = opened(request, &around, &user)?;
    let exe = running_executable()?;
    let mcp = mcp_beside(&exe)?;
    check_trusted(&exe, mcp.as_deref())?;
    let exe_text = path_text("the executable path", &exe)?;
    let mcp_text = mcp
        .as_deref()
        .map(|path| path_text("the kioku-mcp path", path))
        .transpose()?;
    let home = path_text("the house path", house.path())?;
    let folders = folders_of(request.claude_dir.as_deref(), &around, &user);
    let (user_text, owner) = (user.display().to_string(), owner_of(&house)?);
    let marks = Marks {
        house: &home,
        user: &user_text,
        owner: &owner,
        folders: &folders,
    };
    let asked = (request.only.as_deref(), package.as_ref(), request.yes);
    let (rows, put) = settle(asked, &around, &marks, out)?;
    let chosen: Vec<&str> = rows
        .iter()
        .filter(|row| row.chosen)
        .map(|row| row.name)
        .collect();
    let wanted = Wanted::new(mode, given, &chosen)?;
    let agents = find_agents(&wanted, &house)?;
    let texts = (exe_text.as_str(), mcp_text.as_deref(), home.as_str());
    let (planned, mut notes) = plan_chosen(
        request,
        &rows,
        &wanted,
        texts,
        &marks,
        &user,
        package.as_ref(),
    )?;
    notes.extend(planned.iter().flat_map(|one| one.notes.clone()));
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
            put,
            answered: package.as_ref().and_then(ids_answered),
        };
        install(ask, out)?;
        return checked(package.as_ref(), (&planned, &chosen), &marks, out);
    }
    let lead = lead(&wanted, (&house, &home), &agents, planned.len());
    let mut text = render(&planned, &rows, (lead, notes));
    text.push_str(&would(package.as_ref(), &chosen, &marks));
    text.push_str("nothing was changed: add --yes to do it\n");
    say(out, &text)
}
