//! Editing a task: its title, its reason, its description and its short name change with a reason, and the history
//! keeps the text from before.

use crate::connection::Store;
use crate::error::{Error, Result};
use crate::task::{self, MAX_REASON_BYTES, MAX_TITLE_BYTES, MAX_WHY_BYTES, TaskRow};
use crate::task_decision::DecisionChange;
use crate::{task_door, task_order, task_owner};

/// What an edit does to the short name of a task.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameChange<'a> {
    /// The name stays as it is.
    Keep,
    /// The task gets this name.
    Set(&'a str),
    /// The task has no name afterwards.
    Clear,
}

/// An edit to make: the fields that are given change, the others stay.
#[derive(Clone, Copy, Debug)]
pub struct EditTask<'a> {
    /// The new title.
    pub title: Option<&'a str>,
    /// The new reason the task exists.
    pub why: Option<&'a str>,
    /// The new description.
    pub description: Option<&'a str>,
    /// What happens to the short name.
    pub name: NameChange<'a>,
    /// Why the task is edited.
    pub reason: &'a str,
    /// The new done-when.
    pub done_when: Option<&'a str>,
    /// What happens to the memory the task comes from.
    pub decision: DecisionChange,
    /// The tasks it goes after from now on, as the person named them.
    pub after: &'a [String],
    /// The tasks it stops going after, as the person named them.
    pub drop_after: &'a [String],
    /// The phrase of the owner that lets a task that waits for him change, kept as a decision of the task.
    pub ok: Option<&'a str>,
}

/// One field that an edit changed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Changed {
    /// `title`, `why`, `description`, `name`, `done-when` or `decision`.
    pub field: &'static str,
    /// What the field said before; `None` for a field that had nothing.
    pub before: Option<String>,
    /// What the field says now; `None` for a field that has nothing now.
    pub after: Option<String>,
}

/// What an edit did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edited {
    /// The id of the task.
    pub id: String,
    /// The fields that changed, in the order title, why, description, name, done-when and decision.
    pub changes: Vec<Changed>,
    /// The ids of the tasks it goes after now and did not before, by id.
    pub added: Vec<String>,
    /// The ids of the tasks it stopped going after, by id.
    pub dropped: Vec<String>,
    /// The number of the decision that keeps the phrase of the owner, when one was given.
    pub phrase: Option<i64>,
}

/// The text of a task, as an edit leaves it.
struct Text {
    title: String,
    why: String,
    description: Option<String>,
    name: Option<String>,
}

fn changed(field: &'static str, before: Option<&str>, after: Option<&str>) -> Changed {
    Changed {
        field,
        before: before.map(str::to_owned),
        after: after.map(str::to_owned),
    }
}

/// What the task says after the edit, and the fields that change. A field that already says what is asked for is left
/// alone.
fn plan(row: &TaskRow, edit: &EditTask<'_>) -> (Text, Vec<Changed>) {
    let mut next = Text {
        title: row.title.clone(),
        why: row.why.clone(),
        description: row.description.clone(),
        name: row.name.clone(),
    };
    let mut changes = Vec::new();
    if let Some(title) = edit.title.filter(|title| *title != row.title) {
        changes.push(changed("title", Some(&row.title), Some(title)));
        title.clone_into(&mut next.title);
    }
    if let Some(why) = edit.why.filter(|why| *why != row.why) {
        changes.push(changed("why", Some(&row.why), Some(why)));
        why.clone_into(&mut next.why);
    }
    if let Some(text) = edit
        .description
        .filter(|text| Some(*text) != row.description.as_deref())
    {
        changes.push(changed(
            "description",
            row.description.as_deref(),
            Some(text),
        ));
        next.description = Some(text.to_owned());
    }
    match edit.name {
        NameChange::Set(name) if row.name.as_deref() != Some(name) => {
            changes.push(changed("name", row.name.as_deref(), Some(name)));
            next.name = Some(name.to_owned());
        }
        NameChange::Clear if row.name.is_some() => {
            changes.push(changed("name", row.name.as_deref(), None));
            next.name = None;
        }
        _ => {}
    }
    (next, changes)
}

fn check_given(edit: &EditTask<'_>) -> Result<()> {
    task::check_text(
        "reason for the edit (--reason)",
        edit.reason,
        MAX_REASON_BYTES,
    )?;
    if let Some(title) = edit.title {
        task::check_text("title", title, MAX_TITLE_BYTES)?;
    }
    if let Some(why) = edit.why {
        task::check_text("reason of the task (--why)", why, MAX_WHY_BYTES)?;
    }
    if let Some(description) = edit.description {
        task::check_description(description)?;
    }
    if let NameChange::Set(name) = edit.name {
        task::check_name(name)?;
    }
    if let Some(done_when) = edit.done_when {
        crate::task_rod::check_done_when(done_when)?;
    }
    Ok(())
}

/// The options of an edit that need the phrase of the owner when the task waits for him: everything but the name.
fn asked(edit: &EditTask<'_>) -> Vec<&'static str> {
    let mut named = Vec::new();
    let flags = [
        (edit.title.is_some(), "--title"),
        (edit.why.is_some(), "--why"),
        (edit.description.is_some(), "--description"),
        (edit.done_when.is_some(), "--done-when"),
        (
            matches!(edit.decision, DecisionChange::Set(_)),
            "--decision",
        ),
        (edit.decision == DecisionChange::Clear, "--no-decision"),
        (!edit.after.is_empty(), "--after"),
        (!edit.drop_after.is_empty(), "--drop-after"),
    ];
    named.extend(
        flags
            .iter()
            .filter(|(given, _)| *given)
            .map(|(_, name)| *name),
    );
    named
}

/// Whether the only thing an edit asks for is the memory.
fn lone_decision(edit: &EditTask<'_>) -> bool {
    edit.title.is_none()
        && edit.why.is_none()
        && edit.description.is_none()
        && edit.name == NameChange::Keep
        && edit.done_when.is_none()
}

fn nothing_to_change(row: &TaskRow, edit: &EditTask<'_>) -> Error {
    let lone_removal = edit.name == NameChange::Clear
        && row.name.is_none()
        && edit.title.is_none()
        && edit.why.is_none()
        && edit.description.is_none()
        && edit.done_when.is_none()
        && edit.decision == DecisionChange::Keep;
    if lone_removal {
        return Error::Refused(format!(
            "task {} already has no name, so there is no name to take away",
            row.id
        ));
    }
    if edit.decision == DecisionChange::Clear && row.decision.is_none() && lone_decision(edit) {
        return Error::Refused(format!(
            "task {} has no decision, so there is none to take away",
            row.id
        ));
    }
    Error::Refused(format!(
        "task {} already says that: nothing was changed; see it with `kioku show {}`",
        row.id, row.id
    ))
}

impl Store {
    /// Edits a task for `caller`: the fields that are given change, with the reason, and the history keeps the text
    /// from before. A task that nobody holds is edited by any agent that may write in its drawer; one that an agent
    /// holds, only by that agent; a closed one never.
    ///
    /// # Errors
    /// Returns an error when the text is not allowed, the task does not exist, is closed, is held by another agent or
    /// is in a drawer the caller may not write in, when nothing would change, or when the new title is the one of
    /// another task that is alive.
    pub fn edit_task(&mut self, caller: &str, token: &str, edit: &EditTask<'_>) -> Result<Edited> {
        check_given(edit)?;
        let (tx, info) = task::begin(self, caller, "edit")?;
        let row = task::find(&tx, &info, token)?;
        task::check_may_write(&tx, &info, &row)?;
        if row.state == "closed" {
            return Err(task::closed(&row));
        }
        let asks = asked(edit);
        if asks.is_empty() {
            task_owner::check_applies(&row, edit.ok)?;
        } else {
            let what = format!("changing it with {}", asks.join(", "));
            task_owner::check_phrase_given(&info, &row, edit.ok, &what)?;
        }
        if let Some(holder) = row
            .holder
            .as_deref()
            .filter(|holder| *holder != caller && !row.for_owner)
        {
            return Err(task::held_by(&row.id, holder));
        }
        let order = task_order::check_edit(&tx, &info, &row, edit.after, edit.drop_after)?;
        let (next, mut changes) = plan(&row, edit);
        let (more, decision) = crate::task_edit_rod::changes(&tx, &info, &row, edit)?;
        changes.extend(more);
        if changes.is_empty() && order.is_empty() {
            return Err(nothing_to_change(&row, edit));
        }
        if changes.iter().any(|change| change.field == "title") {
            let twin = task_door::twin(
                &tx,
                &row.drawer,
                row.parent.as_deref(),
                &next.title,
                row.idea,
                Some(&row.id),
            )?;
            if let Some(twin) = twin {
                return Err(Error::Refused(format!(
                    "the same task is already alive: {twin}; take it with `kioku take {twin}` or choose another title"
                )));
            }
        }
        let phrase = task_owner::keep_given(&tx, caller, &row, edit.ok)?;
        if !changes.is_empty() {
            tx.execute(
                "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when, decision) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                (
                    &row.id,
                    caller,
                    edit.reason,
                    &next.title,
                    &next.why,
                    &next.description,
                    &next.name,
                    edit.done_when.or(row.done_when.as_deref()),
                    decision,
                ),
            )?;
        }
        task_order::apply(&tx, caller, &row.id, &order, edit.reason)?;
        task_owner::seal(&tx, phrase)?;
        tx.commit()?;
        Ok(Edited {
            id: row.id,
            changes,
            added: order.add.into_iter().map(|before| before.id).collect(),
            dropped: order.drop,
            phrase,
        })
    }
}
