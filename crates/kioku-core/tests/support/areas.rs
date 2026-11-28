//! Helpers for the tests that make and keep areas by writing into the database by hand, skipping the program.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

/// The statement that opens an area at the first level of its drawer, with its short name.
pub fn area(id: &str, title: &str, name: &str, by: &str) -> String {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by, area, name) VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', 1, '{name}')"
    )
}

/// The statement for an edit that changes nothing but the name and the mark: it copies the text, the done-when and the
/// pinned memory of the task, and says what the mark and the name are afterwards. `name` is a piece of SQL.
pub fn edit_to(task: &str, agent: &str, reason: &str, name: &str, area: u8) -> String {
    format!(
        "INSERT INTO task_edit (task, agent, reason, title, why, description, name, done_when, decision, area) \
         SELECT id, '{agent}', '{reason}', title, why, description, {name}, done_when, decision, {area} FROM task WHERE id = '{task}'"
    )
}

/// The statement that opens a task that says when it is done, with a short name.
pub fn step_with_rod(id: &str, title: &str, by: &str) -> String {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by, name, done_when) VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', 'Step', 'It is done')"
    )
}

/// The statement that opens an idea, with a short name.
pub fn idea(id: &str, title: &str, by: &str) -> String {
    let drawer = id.rsplit_once('-').map_or(id, |(drawer, _)| drawer);
    format!(
        "INSERT INTO task (id, drawer, title, why, created_by, name, idea) VALUES ('{id}', '{drawer}', '{title}', 'Because it is needed', '{by}', 'Thought', 1)"
    )
}
