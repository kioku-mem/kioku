//! `kioku setup`: puts Kioku in every tool that is on the computer, with nothing asked, and says what it did in plain words.
//! It is `kioku admin install --yes` with its values given: the house in the home folder of the user, the user of the system
//! as its owner, the simple mode with the agent `assistant`, and every tool that is found. The plan, the copies, the manifest
//! and the write that is put back when it fails are the ones of `admin install`.

use crate::admin::say;
use crate::admin_install::Planned;
use crate::failure::Failure;
use crate::hookup_trust::path_text;
use crate::install_file::{Verdict, shown};
use crate::install_house::{DEFAULT_AGENT, House, Settled, has_house, named, settle};
use crate::install_instructions::mention_for;
use crate::install_modes::{Mode, Wanted};
use crate::install_other::{extra_for, others, short_name};
use crate::install_state::folder_of;
use crate::install_yes::{Ask, Stopped, write_plan};
use crate::session::declared_agent;
use crate::setup_ready::{Plans, Ready, no_server, plans, ready};
use crate::setup_report::{Done, Tool, none, set_up, unfinished};
use crate::setup_skip::left_of;
use crate::uninstall_manifest::Loaded;
use kioku_core::{DrawerChoice, Store};
use std::io::Write;
use std::path::Path;

/// The tools and systems where `kioku setup` writes hooks so the memory opens sessions on its own; elsewhere the memory
/// works when the agent asks for it. On Linux, Claude Code, Antigravity and `OpenCode` were all measured with the real
/// tools using the current hooks. On macOS, all three tools use the same hook format as on Linux and tests run on
/// GitHub macOS runners, though no live conversation has been seen on a Mac yet. On Windows, `OpenCode` 2.x was
/// measured in a live conversation on Windows 11 (`opencode v2.6.4`), and Claude Code's startup, prompt and
/// session-end hooks were observed firing with `claude.exe 2.1.353` without an account (no live model conversation and
/// no tool-turn, stop or compact hooks observed on Windows); for Antigravity the lines of `hooks.json` were run through
/// `cmd.exe`, the interpreter its documentation names for Windows, while `agy.exe` itself stops at sign-in before
/// firing a hook. Codex (`codex-cli 0.179.0`) fired `SessionStart` and `UserPromptSubmit` from `hooks.json` on Linux and
/// took their context; on macOS it reads the same file, and on Windows its hooks were not run, so there it stays on level
/// 1.
const TRIED: [(&str, &str); 11] = [
    ("claude-code", "linux"),
    ("antigravity", "linux"),
    ("opencode", "linux"),
    ("codex", "linux"),
    ("claude-code", "macos"),
    ("antigravity", "macos"),
    ("opencode", "macos"),
    ("codex", "macos"),
    ("claude-code", "windows"),
    ("antigravity", "windows"),
    ("opencode", "windows"),
];

/// Whether `kioku setup` writes the hooks of a tool on a system.
pub(crate) fn on_its_own(tool: &str, system: &str) -> bool {
    TRIED.contains(&(tool, system))
}

/// A manifest of `kioku admin install` that `setup` would not write the same way: another house, another mode or another
/// agent. `setup` leaves it as it is, and so does `setup --undo`.
pub(crate) fn other_install(loaded: &Loaded, house: &Path) -> Result<(), Failure> {
    let names = loaded.platforms();
    let wanted = Wanted::new(Mode::Simple, (Some(DEFAULT_AGENT), &[]), &names)?;
    let same_house = std::fs::canonicalize(&loaded.house).is_ok_and(|held| held == house);
    if same_house && !wanted.changes(loaded) {
        return Ok(());
    }
    Err(Failure::refused(
        "Kioku is set up in your tools by kioku admin install, for another house or with other agents, so kioku setup leaves it as it is\nhint: kioku admin uninstall takes that out first",
    ))
}

/// Writes in the drawer `home` of a house that this run opened what it is, so that the house is not new to the first
/// interview, which would look at every folder under the home folder.
fn describe(user: &Path, owner: &str) -> Result<(), Failure> {
    let mut store = Store::open(user)?;
    let text = format!("The memory of {owner}");
    store.describe_drawer(owner, DrawerChoice::Named("home"), &text)?;
    Ok(())
}

/// When the settings that `setup` wrote start a program of another folder, as after an install in another folder, puts them
/// on the program that runs, as `kioku admin sync --yes` does, and gives the folder of this program. An entry that the person
/// changed by hand is left, as `sync` leaves it, and the plan of the run says it.
fn follow(ready: &Ready) -> Result<Option<String>, Failure> {
    let Some(loaded) = &ready.before else {
        return Ok(None);
    };
    if path_text("the executable path", &ready.exe)? == loaded.executable {
        return Ok(None);
    }
    if ready.mcp.is_none() {
        return Err(no_server());
    }
    let synced = crate::admin_sync::follow(&ready.home, &mut Vec::new())?;
    if synced.written == 0 && !synced.server {
        return Ok(None);
    }
    // The folder is said as a setting writes a path, which on Windows has no long form of a resolved path.
    ready
        .exe
        .parent()
        .map(|dir| path_text("the folder of the program", dir))
        .transpose()
}

/// What a run that stopped says: the refusal of `admin install` when it stopped before any write, and after one the text in
/// plain words, with status 1.
fn said_of(stopped: Stopped, user: &Path) -> Failure {
    if stopped.at.is_none() && !stopped.touched {
        return stopped.failure;
    }
    let stuck: Vec<String> = stopped.stuck.iter().map(|path| shown(path)).collect();
    let copies = shown(&folder_of(user).join("backups"));
    let at = (stopped.at.as_ref()).map(|(name, cause)| (name.as_str(), *cause));
    Failure::answer(1, unfinished(at, &stuck, &copies).trim_end_matches('\n'))
}

/// What the text says of each tool of the plan.
fn tools_of(
    planned: &[Planned],
    before: Option<&Loaded>,
    user: &Path,
    claude_given: Option<&Path>,
    opencode_dir: &Path,
) -> Vec<Tool> {
    let had = before.map_or_else(Vec::new, Loaded::platforms);
    planned
        .iter()
        .map(|platform| {
            let alone = platform.hooks;
            if let Some(left) = left_of(platform, had.contains(&platform.name)) {
                return Tool {
                    name: platform.name,
                    done: Done::Nothing,
                    alone,
                    off: false,
                    others: Vec::new(),
                    instructions: None,
                    left: Some(left),
                };
            }
            let writes = (platform.files.iter())
                .filter(|(_, judged)| matches!(judged.verdict, Verdict::Create | Verdict::Update));
            let off = writes
                .clone()
                .any(|(_, judged)| judged.added.iter().any(|said| said.starts_with("off ")));
            let wrote = writes.count() > 0
                || (platform.command.as_ref()).is_some_and(|server| !server.added);
            let mut found: Vec<String> = Vec::new();
            let extra = extra_for(platform.name, user, claude_given, opencode_dir);
            for name in platform
                .files
                .iter()
                .flat_map(|(target, _)| others(target))
                .chain(extra)
            {
                let clean = short_name(&name);
                if !found.iter().any(|held| held.eq_ignore_ascii_case(clean)) {
                    found.push(clean.to_owned());
                }
            }
            let done = match (wrote, before.is_some() && !had.contains(&platform.name)) {
                (false, _) => Done::Nothing,
                (true, false) => Done::Wrote,
                (true, true) => Done::Added,
            };
            Tool {
                name: platform.name,
                done,
                alone,
                off,
                others: found,
                instructions: mention_for(platform.name, user, claude_given, opencode_dir),
                left: None,
            }
        })
        .collect()
}

/// Puts Kioku in the tools that are found and says what it did. A tool whose plan has a problem is left as it was, and the
/// others are connected.
///
/// # Errors
/// Returns a refusal when an agent runs it or when the house of the folder is another one, a write that failed and was put
/// back, and the whole text with status 1 when a tool was left.
pub(crate) fn run(out: &mut dyn Write) -> Result<(), Failure> {
    let caller = declared_agent()?;
    let mut ready = ready(caller.as_deref())?;
    if let Some(loaded) = &ready.before {
        other_install(loaded, &ready.home)?;
    }
    let moved = follow(&ready)?;
    if moved.is_some() {
        ready = crate::setup_ready::ready(caller.as_deref())?;
    }
    let opened = match &ready.house {
        House::Opens { owner, .. } => Some(owner.clone()),
        House::Exists { .. } => None,
    };
    let agents = [named(
        DEFAULT_AGENT,
        &ready.house,
        "kioku admin install --agent",
    )?];
    if ready.rows.is_empty() {
        settle(ready.house, &agents, &mut Settled::default())?;
        if let Some(owner) = &opened {
            describe(&ready.home, owner)?;
        }
        return say(out, &none());
    }
    let Plans {
        mut planned,
        home: home_text,
        exe: exe_text,
    } = plans(&ready)?;
    let Ready {
        around,
        user,
        house,
        home,
        before,
        mut rows,
        ..
    } = ready;
    let claude_given = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(|value| around.cwd.join(value));
    let opencode_dir = crate::install_folders::opencode_dir(Some(&user), &around.cwd)
        .unwrap_or_else(|| user.join(".config").join("opencode"));
    let tools = tools_of(
        &planned,
        before.as_ref(),
        &user,
        claude_given.as_deref(),
        &opencode_dir,
    );
    let left: Vec<&str> = (tools.iter())
        .filter(|tool| tool.left.is_some())
        .map(|tool| tool.name)
        .collect();
    planned.retain(|platform| !left.contains(&platform.name));
    rows.retain(|row| !left.contains(&row.name));
    let kept: Vec<&str> = rows.iter().map(|row| row.name).collect();
    let wanted = Wanted::new(Mode::Simple, (Some(DEFAULT_AGENT), &[]), &kept)?;
    let ask = Ask {
        house,
        wanted: &wanted,
        agents: &agents,
        texts: (&home_text, &exe_text),
        user: &user,
        shown: (&planned, &rows),
        notes: Vec::new(),
        package: None,
        put: Vec::new(),
        answered: None,
    };
    // The lines of `admin install` name every file and copy; the person reads the plain text, and `--list` the details.
    let stopped = write_plan(ask, &mut Vec::new()).err();
    // A run that stops after it opened the house keeps the house, so it is described all the same. What the stop says
    // comes first: it names the settings that could not be put back, and a house that cannot be described must not hide
    // them.
    let described = match opened.as_ref().filter(|_| has_house(&home)) {
        Some(owner) => describe(&home, owner),
        None => Ok(()),
    };
    if let Some(stopped) = stopped {
        return Err(said_of(stopped, &user));
    }
    described?;
    let text = set_up(&tools, moved.as_deref());
    if left.is_empty() {
        return say(out, &text);
    }
    Err(Failure::answer(1, text.trim_end_matches('\n')))
}

#[cfg(test)]
mod tests {
    use super::on_its_own;
    use crate::admin_hookup::Setup;
    use crate::install_agents::hookup_of;
    use crate::install_file::{Body, Target, Want};
    use crate::install_plan::{Folders, build};

    /// Whether a file of a plan holds hooks: the file of the hooks of Antigravity, the plugin of `OpenCode`, or a list under
    /// `hooks` in the settings of Claude Code.
    fn holds_hooks(target: &Target) -> bool {
        let named = target.path.ends_with("hooks.json")
            || target.path.ends_with("index.js")
            || target.path.ends_with("kioku.js");
        let listed = matches!(&target.body, Body::Json(wants) if wants.iter().any(|want| {
            matches!(want, Want::Items { place, .. } if place.first().is_some_and(|name| name == "hooks"))
        }));
        named || listed
    }

    // the plan of each of the four tools has its hooks when they are written, and none when they are not.
    #[test]
    fn a_plan_without_hooks_has_none() {
        let folders = Folders {
            claude: "/u/.claude".into(),
            claude_given: None,
            gemini: "/u/.gemini/config".into(),
            opencode: "/u/.config/opencode".into(),
            user: "/u".into(),
            app_data: Some("/u/AppData".into()),
            cwd: "/".into(),
        };
        for tool in ["claude-code", "antigravity", "opencode", "codex"] {
            for hooks in [true, false] {
                let setup = Setup {
                    agent: "assistant",
                    home: None,
                    exe: "/x/kioku",
                    mcp: Some("/x/kioku-mcp"),
                    hooks,
                    opencode: crate::hookup_opencode::OpenCodeLine::V2,
                };
                let shown = hookup_of(tool, &setup).expect("hookup");
                let built = build(tool, (&shown, &setup), &folders).expect("plan");
                assert_eq!(built.files.iter().any(holds_hooks), hooks, "{tool}");
                assert!(!built.files.is_empty(), "{tool}");
            }
        }
    }

    // the hooks are written for the four hook tools on Linux and macOS, and for Claude Code, OpenCode and Antigravity on
    // Windows; Codex on Windows and other tools stay on level 1.
    #[test]
    fn the_hooks_are_written_only_where_they_were_tried() {
        for tool in ["claude-code", "antigravity", "opencode", "codex"] {
            assert!(on_its_own(tool, "linux"), "{tool}");
            assert!(on_its_own(tool, "macos"), "{tool}");
        }
        assert!(!on_its_own("codex", "windows"));
        assert!(on_its_own("claude-code", "windows"));
        assert!(on_its_own("opencode", "windows"));
        assert!(on_its_own("antigravity", "windows"));
        assert!(!on_its_own("cursor", "linux"));
        assert!(!on_its_own("cursor", "macos"));
        assert!(!on_its_own("cursor", "windows"));
    }
}
