//! Reading `kioku open`: a task with its title and its reason, or an idea with `--idea`.

use crate::args::Command;
use crate::failure::Failure;
use crate::parsed::Parsed;
use crate::task_args::{TaskCommand, task};

const OPEN_USAGE: &str = "usage: kioku open [--drawer <id>] [--parent <task>] [--debt] [--new] [--name <name>] [--description <text>] [--done-when <text>] [--decision <memory>] [--after <task>] [--for owner] --why <why> [--] <title>, or kioku open [--drawer <id>] [--why <why>] --idea <text>";

fn open_idea(parsed: &Parsed, mut ideas: Vec<String>) -> Result<Command, Failure> {
    let (Some(text), true) = (ideas.pop(), ideas.is_empty()) else {
        return Err(Failure::usage(
            "--idea was given twice: an idea is one thought, so write one per `kioku open --idea`",
        ));
    };
    if text.trim().is_empty() {
        return Err(Failure::usage(
            "--idea needs the text of the idea, for example `kioku open --idea \"a quieter fan\"`",
        ));
    }
    if parsed.words.len() > 1 {
        return Err(Failure::usage(
            "--idea is the text of the idea itself: leave out the title, or open a task without --idea",
        ));
    }
    for other in [
        "parent",
        "debt",
        "new",
        "name",
        "description",
        "done-when",
        "decision",
        "after",
        "for",
    ] {
        if parsed.flag(other) {
            return Err(Failure::usage(format!(
                "--idea does not go with --{other}: an idea is its text and, when wanted, --why, and it hangs from the ideas of its drawer; leave out --{other}, or open a task without --idea"
            )));
        }
    }
    let why = parsed.one("why")?;
    if why.as_deref().is_some_and(|why| why.trim().is_empty()) {
        return Err(Failure::usage(
            "--why cannot be blank with --idea: leave it out and the text of the idea is the reason",
        ));
    }
    Ok(task(TaskCommand::OpenIdea {
        drawer: parsed.one("drawer")?,
        why,
        text,
    }))
}

pub(crate) fn open(parsed: &Parsed) -> Result<Command, Failure> {
    if parsed.flag("area") {
        return crate::task_area_args::open_area(parsed);
    }
    parsed.allow(
        &[
            "drawer",
            "parent",
            "debt",
            "new",
            "why",
            "name",
            "description",
            "idea",
            "done-when",
            "decision",
            "after",
            "for",
        ],
        "open",
    )?;
    let ideas = parsed.values("idea");
    if parsed.flag("idea") {
        return open_idea(parsed, ideas);
    }
    let [title] = parsed.words.get(1..).unwrap_or_default() else {
        return Err(Failure::usage(OPEN_USAGE));
    };
    let decision = crate::task_decision_args::given(parsed)?;
    let why = parsed.one("why")?.filter(|text| !text.trim().is_empty());
    if why.is_none() && decision.is_none() {
        return Err(Failure::usage(
            "--why is required: say why the task exists, for example `kioku open --why \"the printer must work on Monday\" \"Fix the printer\"`, give the memory it comes from with --decision <number>, or write an idea down with `kioku open --idea \"<text>\"`",
        ));
    }
    let for_owner = match parsed.one("for")?.as_deref() {
        None => false,
        Some("owner") => true,
        Some(other) => {
            return Err(Failure::refused(format!(
                "--for takes only the word owner when a task is opened: `kioku open --for owner` asks the owner of the house; '{}' is not the way to give a task to somebody, which is `kioku edit <task> --for <agent> --reason <why>`",
                kioku_core::render::escape_line(other)
            )));
        }
    };
    let parent = parsed.one("parent")?;
    let debt = parsed.flag("debt");
    if debt && parent.is_none() {
        return Err(Failure::usage(
            "--debt needs --parent: a debt is a child task that records what its parent left owing",
        ));
    }
    Ok(task(TaskCommand::Open {
        drawer: parsed.one("drawer")?,
        parent,
        debt,
        new: parsed.flag("new"),
        why,
        name: parsed.one("name")?,
        description: parsed.one("description")?,
        title: title.clone(),
        done_when: parsed.one("done-when")?,
        decision,
        after: parsed.values("after"),
        for_owner,
    }))
}
