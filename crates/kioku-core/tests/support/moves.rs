//! Helpers for the tests that move tasks and order them by writing into the database by hand, skipping the program.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

/// The statement that moves a task under another parent.
pub fn mv(task: &str, agent: &str, to: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_move (task, agent, to_parent, reason) VALUES ('{task}', '{agent}', '{to}', '{reason}')"
    )
}

/// The statement that says a task goes after another one, with no reason, as opening a task does.
pub fn after(task: &str, earlier: &str, agent: &str) -> String {
    format!(
        "INSERT INTO task_after (task, earlier, agent) VALUES ('{task}', '{earlier}', '{agent}')"
    )
}

/// The statement that says a task goes after another one, with the reason of an edit.
pub fn after_because(task: &str, earlier: &str, agent: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_after (task, earlier, agent, reason) VALUES ('{task}', '{earlier}', '{agent}', '{reason}')"
    )
}

/// The statement that takes away the order that says a task goes after another one.
pub fn unorder(task: &str, earlier: &str, agent: &str, reason: &str) -> String {
    format!(
        "INSERT INTO task_after_drop (task, earlier, agent, reason) VALUES ('{task}', '{earlier}', '{agent}', '{reason}')"
    )
}
