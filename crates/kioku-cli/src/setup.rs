//! `kioku setup`: puts Kioku in every tool that is on the computer, with nothing asked, and says what it did in plain words.
//! It is `kioku admin install --yes` with its values given: the house in the home folder of the user, the user of the system
//! as its owner, the simple mode with the agent `assistant`, and every tool that is found. The plan, the copies, the manifest
//! and the write that is put back when it fails are the ones of `admin install`.

use crate::admin::say;
use crate::admin_detect::{Surroundings, status_of};
use crate::admin_hookup::{Setup, written_home};
use crate::admin_install::{Planned, folders_of, plan};
use crate::failure::Failure;
use crate::hookup_trust::{check_trusted, mcp_beside, path_text, running_executable};
use crate::install_agents::{hookup_of, platforms};
use crate::install_check::who_runs;
use crate::install_file::Verdict;
use crate::install_fill::owner_of;
use crate::install_house::{
    DEFAULT_AGENT, House, Settled, existing, has_house, named, settle, system_owner,
};
use crate::install_modes::{Mode, Wanted};
use crate::install_other::others;
use crate::install_requires_run::Marks;
use crate::install_rows::Row;
use crate::install_state::folder_of;
use crate::install_yes::{Ask, install};
use crate::session::{HOME_VAR, current_dir, declared_agent};
use crate::setup_report::{Done, Tool, none, set_up};
use crate::setup_skip::left_of;
use crate::uninstall_manifest::{Loaded, open};
use kioku_core::{DrawerChoice, Store};
use std::io::Write;
use std::path::Path;

/// The tools whose hooks were tried with the tool itself, each with the system where they were tried. Only there does
/// `kioku setup` write the hooks, and the tool works on its own; elsewhere it works when the agent asks for it. A system
/// that is tried is one more line.
const TRIED: [(&str, &str); 3] = [
    ("claude-code", "linux"),
    ("antigravity", "linux"),
    ("opencode", "linux"),
];

/// Whether `kioku setup` writes the hooks of a tool on a system.
fn on_its_own(tool: &str, system: &str) -> bool {
    TRIED.contains(&(tool, system))
}

fn no_home() -> Failure {
    Failure::refused(
        "HOME is not set to the home folder of the user, so Kioku cannot find where the memory goes",
    )
}

/// The house of `setup`: the one in the home folder of the user, there or to be opened with the user of the system as its
/// owner. A house that `KIOKU_HOME` or a folder above the command names elsewhere is left to `kioku admin install`, so that
/// `setup` never writes the path of another house in a setting.
fn house_of(user: &Path, caller: Option<&str>) -> Result<House, Failure> {
    let home = std::fs::canonicalize(user).map_err(|_| no_home())?;
    let var = std::env::var_os(HOME_VAR);
    let near = kioku_core::home::locate_near(var.as_deref(), &current_dir()?)?;
    if near.is_some_and(|found| found != home) {
        return Err(Failure::refused(
            "kioku setup keeps the memory in your home folder, and from here Kioku finds another house\nhint: that house is set up with kioku admin install",
        ));
    }
    if has_house(&home) {
        return existing(home, None, caller);
    }
    let owner = system_owner(&|name| std::env::var(name).ok());
    if caller.is_some_and(|name| name != owner) {
        return Err(kioku_core::Error::NotOwner.into());
    }
    Ok(House::Opens { home, owner })
}

/// A manifest of `kioku admin install` that `setup` would not write the same way: another house, another mode or another
/// agent. `setup` leaves it as it is.
fn other_install(loaded: &Loaded, house: &Path) -> Result<(), Failure> {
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

/// The tools of the table, each with what the computer has of it: the run takes the ones that are found.
fn rows(around: &Surroundings) -> Vec<Row> {
    platforms()
        .iter()
        .filter(|platform| platform.form.is_some())
        .map(|platform| {
            let status = status_of(platform, around);
            Row {
                name: platform.name,
                chosen: status.found(),
                status,
            }
        })
        .collect()
}

/// Writes in the drawer `home` of a house that this run opened what it is, so that the house is not new to the first
/// interview, which would look at every folder under the home folder.
fn describe(user: &Path, owner: &str) -> Result<(), Failure> {
    let mut store = Store::open(user)?;
    let text = format!("The memory of {owner}");
    store.describe_drawer(owner, DrawerChoice::Named("home"), &text)?;
    Ok(())
}

/// What the text says of each tool of the plan.
fn tools_of(planned: &[Planned], before: Option<&Loaded>) -> Vec<Tool> {
    let had = before.map_or_else(Vec::new, Loaded::platforms);
    planned
        .iter()
        .map(|platform| {
            let alone = on_its_own(platform.name, std::env::consts::OS);
            if let Some(left) = left_of(platform, had.contains(&platform.name)) {
                return Tool {
                    name: platform.name,
                    done: Done::Nothing,
                    alone,
                    off: false,
                    others: Vec::new(),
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
            for name in platform.files.iter().flat_map(|(target, _)| others(target)) {
                if !found.contains(&name) {
                    found.push(name);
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
    let around = Surroundings::read()?;
    let user = around.home.clone().ok_or_else(no_home)?;
    who_runs()?;
    let house = house_of(&user, caller.as_deref())?;
    let home = house.path().to_path_buf();
    let opened = match &house {
        House::Opens { owner, .. } => Some(owner.clone()),
        House::Exists { .. } => None,
    };
    let before = open(&folder_of(&user))?;
    if let Some(loaded) = &before {
        other_install(loaded, &home)?;
    }
    let mut rows = rows(&around);
    rows.retain(|row| row.chosen);
    let agents = [named(DEFAULT_AGENT, &house, "--agent")?];
    if rows.is_empty() {
        settle(house, &agents, &mut Settled::default())?;
        if let Some(owner) = &opened {
            describe(&home, owner)?;
        }
        return say(out, &none());
    }
    let exe = running_executable()?;
    let mcp = mcp_beside(&exe)?.ok_or_else(|| {
        Failure::refused(
            "kioku-mcp is not next to kioku, so the tools would have no way to reach the memory\nhint: install Kioku again with its install line, which puts the two programs together",
        )
    })?;
    check_trusted(&exe, Some(&mcp))?;
    let exe_text = path_text("the executable path", &exe)?;
    let mcp_text = path_text("the kioku-mcp path", &mcp)?;
    let home_text = path_text("the house path", &home)?;
    let folders = folders_of(None, &around, &user);
    let (user_text, owner) = (user.display().to_string(), owner_of(&house)?);
    let marks = Marks {
        house: &home_text,
        user: &user_text,
        owner: &owner,
        folders: &folders,
    };
    let mut planned = Vec::new();
    for row in &rows {
        let setup = Setup {
            agent: DEFAULT_AGENT,
            home: written_home(&home_text, Some(&user)),
            exe: &exe_text,
            mcp: Some(&mcp_text),
            hooks: on_its_own(row.name, std::env::consts::OS),
        };
        let hookup = hookup_of(row.name, &setup)?;
        planned.push(plan(
            row,
            (&hookup, &setup, &marks),
            (false, before.as_ref(), None),
        )?);
    }
    let tools = tools_of(&planned, before.as_ref());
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
    install(ask, &mut Vec::new())?;
    if let Some(owner) = &opened {
        describe(&home, owner)?;
    }
    let text = set_up(&tools);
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
        let named = target.path.ends_with("hooks.json") || target.path.ends_with("index.js");
        let listed = matches!(&target.body, Body::Json(wants) if wants.iter().any(|want| {
            matches!(want, Want::Items { place, .. } if place.first().is_some_and(|name| name == "hooks"))
        }));
        named || listed
    }

    // the plan of each of the three tools has its hooks when they are written, and none when they are not.
    #[test]
    fn a_plan_without_hooks_has_none() {
        let folders = Folders {
            claude: "/u/.claude".into(),
            claude_given: None,
            gemini: "/u/.gemini/config".into(),
            opencode: "/u/.config/opencode".into(),
            user: "/u".into(),
            app_data: None,
            cwd: "/".into(),
        };
        for tool in ["claude-code", "antigravity", "opencode"] {
            for hooks in [true, false] {
                let setup = Setup {
                    agent: "assistant",
                    home: None,
                    exe: "/x/kioku",
                    mcp: Some("/x/kioku-mcp"),
                    hooks,
                };
                let shown = hookup_of(tool, &setup).expect("hookup");
                let built = build(tool, (&shown, &setup), &folders).expect("plan");
                assert_eq!(built.files.iter().any(holds_hooks), hooks, "{tool}");
                assert!(!built.files.is_empty(), "{tool}");
            }
        }
    }

    // the hooks are written only for the three tools whose hooks were tried, and only on Linux, where they were tried.
    #[test]
    fn the_hooks_are_written_only_where_they_were_tried() {
        for tool in ["claude-code", "antigravity", "opencode"] {
            assert!(on_its_own(tool, "linux"), "{tool}");
            assert!(!on_its_own(tool, "macos"), "{tool}");
            assert!(!on_its_own(tool, "windows"), "{tool}");
        }
        assert!(!on_its_own("cursor", "linux"));
    }
}
