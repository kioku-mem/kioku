//! The `kioku admin` commands: opening a house, the list of agents and the list of drawers.

use crate::admin_archive;
use crate::admin_detect;
use crate::admin_hookup;
use crate::admin_install;
use crate::admin_relocate;
use crate::admin_sync;
use crate::admin_thing;
use crate::admin_uninstall;
use crate::args::Command;
use crate::failure::Failure;
use crate::install_house::opens_as_the_person;
use crate::session::{current_dir, declared_agent, locate_home, open_store};
use kioku_core::render::escape_line;
use kioku_core::{
    AgentInfo, AgentKind, DrawerInfo, Language, PersonalChange, Store, Tokenizer, home,
};
use std::io::Write;

pub(crate) fn say(out: &mut dyn Write, text: &str) -> Result<(), Failure> {
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| Failure::unwritten(&error))
}

fn init(owner: &str, out: &mut dyn Write) -> Result<(), Failure> {
    let cwd = current_dir()?;
    let var = std::env::var_os(crate::session::HOME_VAR);
    let home = match var.as_deref() {
        Some(_) => home::locate(var.as_deref(), &cwd)?,
        None => cwd,
    };
    opens_as_the_person(declared_agent()?.as_deref())?;
    Store::create(&home, owner)?;
    say(
        out,
        &format!(
            "opened a house in {} | owner {owner}\n",
            escape_line(&home.display().to_string())
        ),
    )
}

fn agent_line(agent: &AgentInfo) -> String {
    let mut line = format!("{} | {}", agent.name, agent.kind.as_str());
    if agent.personal && agent.kind != AgentKind::Owner {
        line.push_str(" | personal");
    }
    if !agent.drawers.is_empty() {
        line.push_str(" | drawers ");
        line.push_str(&agent.drawers.join(","));
    }
    line.push('\n');
    line
}

fn drawer_line(drawer: &DrawerInfo) -> String {
    let path = drawer.path.as_deref().unwrap_or("-");
    let mut line = format!("{} | {} | {}", drawer.id, path, escape_line(&drawer.name));
    if !drawer.aliases.is_empty() {
        line.push_str(" | aliases ");
        line.push_str(&drawer.aliases.join(","));
    }
    line.push('\n');
    line
}

fn tokenizer(value: Option<&str>, store: &mut Store, out: &mut dyn Write) -> Result<(), Failure> {
    let Some(text) = value else {
        return say(
            out,
            &format!("search tokenizer {}\n", store.search_tokenizer()?.as_str()),
        );
    };
    let wanted = Tokenizer::parse(text).ok_or_else(|| {
        Failure::usage(format!(
            "unknown tokenizer '{}'\nhint: the tokenizers are {}",
            escape_line(text),
            Tokenizer::list()
        ))
    })?;
    let count = store.set_search_tokenizer(wanted)?;
    say(
        out,
        &format!(
            "search tokenizer {} | index rebuilt for {count} memories\n",
            wanted.as_str()
        ),
    )
}

fn language(value: Option<&str>, store: &mut Store, out: &mut dyn Write) -> Result<(), Failure> {
    let Some(text) = value else {
        return say(out, &format!("language {}\n", store.language_setting()?));
    };
    let wanted = Language::parse(text).ok_or_else(|| {
        Failure::usage(format!(
            "unknown language '{}'\nhint: the languages are {}",
            escape_line(text),
            Language::list()
        ))
    })?;
    let was = store.set_language(wanted)?;
    say(out, &format!("language {} | was {was}\n", wanted.as_str()))
}

fn agent_personal(
    name: &str,
    allowed: bool,
    store: &mut Store,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let line = match (store.set_agent_personal(name, allowed)?, allowed) {
        (PersonalChange::Changed, true) => format!("allowed agent {name} | personal\n"),
        (PersonalChange::Changed, false) => format!("revoked agent {name} | personal\n"),
        (PersonalChange::Already, true) => {
            format!("agent {name} is already allowed in the personal drawer\n")
        }
        (PersonalChange::Already, false) => {
            format!("agent {name} is already not allowed in the personal drawer\n")
        }
    };
    say(out, &line)
}

fn owned(command: &Command, store: &mut Store, out: &mut dyn Write) -> Result<(), Failure> {
    match command {
        Command::AgentAdd {
            name,
            kind,
            personal,
            drawers,
        } => {
            store.add_agent(name, *kind, *personal, drawers)?;
            say(out, &format!("added agent {name} | {}\n", kind.as_str()))
        }
        Command::AgentPersonal { name, allowed } => agent_personal(name, *allowed, store, out),
        Command::AgentList => {
            for agent in store.agents()? {
                say(out, &agent_line(&agent))?;
            }
            Ok(())
        }
        Command::DrawerAdd { id, path, name } => {
            store.add_drawer(id, path, name.as_deref())?;
            say(out, &format!("added drawer {id} | {path}\n"))
        }
        Command::DrawerAlias { drawer, alias } => {
            store.add_alias(drawer, alias)?;
            say(out, &format!("added alias {alias} | drawer {drawer}\n"))
        }
        Command::DrawerList => {
            for drawer in store.drawers()? {
                say(out, &drawer_line(&drawer))?;
            }
            Ok(())
        }
        Command::DrawerName {
            drawer,
            name,
            alias,
        } => {
            let named = store.name_drawer(drawer, name, alias.as_deref())?;
            let mut line = format!("named {} | {}", named.id, escape_line(&named.name));
            if let Some(alias) = &named.alias {
                line.push_str(" | alias ");
                line.push_str(alias);
            }
            line.push('\n');
            say(out, &line)
        }
        Command::FolderAdd { drawer, path } => {
            let folder = store.add_folder(drawer, path)?;
            say(
                out,
                &format!(
                    "added folder {} | drawer {}\n",
                    escape_line(&folder.path),
                    folder.drawer
                ),
            )
        }
        Command::FolderRemove { drawer, path } => {
            let folder = store.remove_folder(drawer, path)?;
            say(
                out,
                &format!(
                    "removed folder {} | drawer {}\n",
                    escape_line(&folder.path),
                    folder.drawer
                ),
            )
        }
        Command::FolderList { drawer } => {
            let folders = store.folders(drawer.as_deref())?;
            if folders.is_empty() {
                return say(out, "no extra folders\n");
            }
            for folder in folders {
                say(
                    out,
                    &format!("{} | drawer {}\n", escape_line(&folder.path), folder.drawer),
                )?;
            }
            Ok(())
        }
        Command::Tokenizer { value } => tokenizer(value.as_deref(), store, out),
        Command::Language { value } => language(value.as_deref(), store, out),
        Command::Common(common) => crate::common_cmds::admin(common, store, out),
        _ => {
            for (name, value) in store.settings()? {
                say(out, &format!("{name} {value}\n"))?;
            }
            Ok(())
        }
    }
}

/// Runs an admin command, or `kioku setup`, which is the installer of the owner with its values given.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(command: &Command, out: &mut dyn Write) -> Result<(), Failure> {
    if let Command::Init { owner } = command {
        return init(owner, out);
    }
    if matches!(command, Command::Detect) {
        return admin_detect::run(out);
    }
    if let Command::Uninstall(request) = command {
        return admin_uninstall::run(request, out);
    }
    if let Command::Sync(request) = command {
        return admin_sync::run(request, out);
    }
    if let Command::Install(request) = command {
        return admin_install::run(request, out);
    }
    if let Command::Setup(way) = command {
        return crate::setup_args::run(way, out);
    }
    let caller = declared_agent()?;
    let (home, mut store) = if matches!(command, Command::Doctor) {
        let home = locate_home()?;
        let store = Store::open_checked(&home)?;
        (home, store)
    } else {
        open_store()?
    };
    store.require_owner(caller.as_deref())?;
    match command {
        Command::Relocate(relocation) => {
            admin_relocate::run(relocation, caller.as_deref(), &mut store, out)
        }
        Command::ArchiveClosed { apply } => {
            admin_archive::run(*apply, caller.as_deref(), &mut store, out)
        }
        Command::ThingOrders(order) => admin_thing::run(order, caller.as_deref(), &mut store, out),
        Command::Hookup { platform, agent } => {
            admin_hookup::run((platform, agent), &home, &store, out)
        }
        _ => owned(command, &mut store, out),
    }
}
