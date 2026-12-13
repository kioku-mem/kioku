//! Reading the `kioku admin` commands of the command line.

use crate::admin_install::Request;
use crate::admin_relocate::Relocation;
use crate::args::Command;
use crate::failure::Failure;
use crate::install_modes::read as read_modes;
use crate::install_questions::given;
use crate::parsed::Parsed;
use kioku_core::render::escape_line;
use kioku_core::{AgentKind, Language};

pub(crate) fn admin(parsed: &Parsed) -> Result<Command, Failure> {
    let second = parsed.words.get(1).map(String::as_str);
    let third = parsed.words.get(2).map(String::as_str);
    match (second, third) {
        (Some("init"), _) => {
            parsed.allow(&["owner"], "admin init")?;
            parsed.exactly(0, "admin init")?;
            Ok(Command::Init {
                owner: parsed.required("owner")?,
            })
        }
        (Some("doctor"), _) => {
            parsed.allow(&[], "admin doctor")?;
            parsed.exactly(0, "admin doctor")?;
            Ok(Command::Doctor)
        }
        (Some("agent"), Some("list")) => {
            parsed.allow(&[], "admin agent list")?;
            parsed.exactly(0, "admin agent list")?;
            Ok(Command::AgentList)
        }
        (Some("agent"), Some("add")) => agent_add(parsed),
        (Some("drawer"), Some("list")) => {
            parsed.allow(&[], "admin drawer list")?;
            parsed.exactly(0, "admin drawer list")?;
            Ok(Command::DrawerList)
        }
        (Some("drawer"), Some("add")) => drawer_add(parsed),
        (Some("drawer"), Some("name")) => drawer_name(parsed),
        (Some("drawer"), Some("folder")) => folder(parsed),
        (Some("drawer"), Some("alias")) => {
            parsed.allow(&[], "admin drawer alias")?;
            let [drawer, alias] = parsed.exactly(2, "admin drawer alias <drawer> <alias>")? else {
                return Err(Failure::usage(
                    "usage: kioku admin drawer alias <drawer> <alias>",
                ));
            };
            Ok(Command::DrawerAlias {
                drawer: drawer.clone(),
                alias: alias.clone(),
            })
        }
        (Some("relocate"), _) => relocate(parsed),
        (Some("thing"), _) => crate::admin_thing::parse(parsed),
        (Some("wire-text"), _) => crate::admin_wire_text::parse(parsed),
        (Some("search"), Some("tokenizer")) => tokenizer(parsed),
        (Some("language"), _) => language(parsed),
        (Some("common"), _) => crate::common_args::admin(parsed),
        (Some("hookup"), _) => hookup(parsed),
        (Some("install"), _) => install(parsed),
        (Some("uninstall"), _) => uninstall(parsed),
        (Some("sync"), _) => sync(parsed),
        (Some("detect"), _) => {
            parsed.allow(&[], "admin detect")?;
            parsed.exactly(0, "admin detect")?;
            Ok(Command::Detect)
        }
        _ => Err(Failure::usage(
            "usage: kioku admin init | doctor | agent add|list | drawer add|alias|name|list|folder | relocate | thing merge|move | wire-text | search tokenizer | language | common | detect | install | uninstall | sync | hookup",
        )),
    }
}

fn install(parsed: &Parsed) -> Result<Command, Failure> {
    let allowed = [
        "mode",
        "agent",
        "agent-for",
        "only",
        "owner",
        "home",
        "claude-dir",
        "package",
        "answer",
        "adopt",
        "yes",
    ];
    parsed.allow(&allowed, "admin install")?;
    parsed.exactly(0, "admin install")?;
    let agent = parsed.one("agent")?;
    let package = parsed.one("package")?;
    let answers = given(&parsed.values("answer"), package.is_some())?;
    let (mode, agent_for) = read_modes(
        (parsed.one("mode")?.as_deref(), agent.as_deref()),
        &parsed.values("agent-for"),
    )?;
    Ok(Command::Install(Request {
        mode,
        agent,
        agent_for,
        only: parsed.one("only")?,
        owner: parsed.one("owner")?,
        home: parsed.one("home")?,
        claude_dir: parsed.one("claude-dir")?,
        package,
        answers,
        adopt: parsed.flag("adopt"),
        yes: parsed.flag("yes"),
    }))
}

fn hookup(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["agent"], "admin hookup")?;
    let agent = parsed.one("agent")?;
    match (parsed.words.get(2..).unwrap_or_default(), agent) {
        ([platform], Some(agent)) => Ok(Command::Hookup {
            platform: platform.clone(),
            agent,
        }),
        _ => Err(Failure::usage(
            "usage: kioku admin hookup <platform> --agent <name>",
        )),
    }
}

fn relocate(parsed: &Parsed) -> Result<Command, Failure> {
    const USAGE: &str =
        "usage: kioku admin relocate [<task> --to <drawer> [--yes] | --undo <number> [--yes]]";
    parsed.allow(&["to", "undo", "yes"], "admin relocate")?;
    let words = parsed.words.get(2..).unwrap_or_default();
    let yes = parsed.flag("yes");
    if let Some(text) = parsed.one("undo")? {
        if !words.is_empty() || parsed.one("to")?.is_some() {
            return Err(Failure::usage(format!(
                "--undo goes alone: leave out the task and --to; {USAGE}"
            )));
        }
        let number = text.parse::<i64>().ok().filter(|n| *n >= 1).ok_or_else(|| {
            Failure::usage(
                "--undo takes the number of a relocation, like 3; list them with `kioku admin relocate`",
            )
        })?;
        return Ok(Command::Relocate(Relocation::Undo { number, yes }));
    }
    match words {
        [] if !yes && parsed.one("to")?.is_none() => Ok(Command::Relocate(Relocation::List)),
        [task] => Ok(Command::Relocate(Relocation::Tree {
            task: task.clone(),
            to: parsed.required("to")?,
            yes,
        })),
        _ => Err(Failure::usage(USAGE)),
    }
}

fn drawer_name(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["alias"], "admin drawer name")?;
    let [drawer, name] = parsed.exactly(2, "admin drawer name <drawer> <long name>")? else {
        return Err(Failure::usage(
            "usage: kioku admin drawer name <drawer> <long name> [--alias <alias>]",
        ));
    };
    Ok(Command::DrawerName {
        drawer: drawer.clone(),
        name: name.clone(),
        alias: parsed.one("alias")?,
    })
}

fn folder(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "admin drawer folder")?;
    match parsed.words.get(3).map(String::as_str) {
        Some("add") => {
            let [drawer, path] = parsed.exactly(2, "admin drawer folder add <drawer> <path>")?
            else {
                return Err(Failure::usage(
                    "usage: kioku admin drawer folder add <drawer> <path>",
                ));
            };
            Ok(Command::FolderAdd {
                drawer: drawer.clone(),
                path: path.clone(),
            })
        }
        Some("remove") => {
            let [drawer, path] = parsed.exactly(2, "admin drawer folder remove <drawer> <path>")?
            else {
                return Err(Failure::usage(
                    "usage: kioku admin drawer folder remove <drawer> <path>",
                ));
            };
            Ok(Command::FolderRemove {
                drawer: drawer.clone(),
                path: path.clone(),
            })
        }
        Some("list") => match parsed.words.get(4..).unwrap_or_default() {
            [] => Ok(Command::FolderList { drawer: None }),
            [drawer] => Ok(Command::FolderList {
                drawer: Some(drawer.clone()),
            }),
            _ => Err(Failure::usage(
                "usage: kioku admin drawer folder list [<drawer>]",
            )),
        },
        _ => Err(Failure::usage(
            "usage: kioku admin drawer folder add|remove <drawer> <path> | list [<drawer>]",
        )),
    }
}

fn agent_add(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["kind", "personal", "drawer"], "admin agent add")?;
    let [name] = parsed.exactly(1, "admin agent add <name>")? else {
        return Err(Failure::usage("usage: kioku admin agent add <name>"));
    };
    let kind = match parsed.one("kind")?.as_deref() {
        None | Some("agent") => AgentKind::Agent,
        Some("worker") => AgentKind::Worker,
        Some(other) => {
            return Err(Failure::usage(format!(
                "unknown agent kind '{}'; use agent or worker",
                escape_line(other)
            )));
        }
    };
    Ok(Command::AgentAdd {
        name: name.clone(),
        kind,
        personal: parsed.flag("personal"),
        drawers: parsed.values("drawer"),
    })
}

fn drawer_add(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["path", "name"], "admin drawer add")?;
    let [id] = parsed.exactly(1, "admin drawer add <id>")? else {
        return Err(Failure::usage(
            "usage: kioku admin drawer add <id> --path <path>",
        ));
    };
    Ok(Command::DrawerAdd {
        id: id.clone(),
        path: parsed.required("path")?,
        name: parsed.one("name")?,
    })
}

fn tokenizer(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "admin search tokenizer")?;
    let rest = parsed.words.get(3..).unwrap_or_default();
    match rest {
        [] => Ok(Command::Tokenizer { value: None }),
        [value] => Ok(Command::Tokenizer {
            value: Some(value.clone()),
        }),
        _ => Err(Failure::usage(
            "usage: kioku admin search tokenizer [unicode61|trigram]",
        )),
    }
}

fn language(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&[], "admin language")?;
    let rest = parsed.words.get(2..).unwrap_or_default();
    match rest {
        [] => Ok(Command::Language { value: None }),
        [value] => Ok(Command::Language {
            value: Some(value.clone()),
        }),
        _ => Err(Failure::usage(format!(
            "usage: kioku admin language [<language>], with one language of: {}; got '{}'",
            Language::list(),
            escape_line(&rest.join(" "))
        ))),
    }
}

fn sync(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["only", "yes"], "admin sync")?;
    parsed.exactly(0, "admin sync")?;
    Ok(Command::Sync(crate::admin_sync::Request {
        only: parsed.one("only")?,
        yes: parsed.flag("yes"),
    }))
}

fn uninstall(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(&["only", "yes"], "admin uninstall")?;
    parsed.exactly(0, "admin uninstall")?;
    Ok(Command::Uninstall(crate::admin_uninstall::Request {
        only: parsed.one("only")?,
        yes: parsed.flag("yes"),
    }))
}
