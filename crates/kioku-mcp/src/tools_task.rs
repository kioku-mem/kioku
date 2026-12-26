//! The tools of the work in tasks: open, take, note, park and close.

use crate::fields::{Field, Kind, Values, needed, optional};
use crate::spec::{Build, Run, Spec, Words};

const TASK: &str = "The id of the task, as memory_brief, memory_search or memory_open_task printed it, for example home-a1b2.";

const OPEN_FIELDS: [Field; 11] = [
    needed(
        "title",
        Kind::Text,
        "A short title of the work, as a later search would look for it; with idea, the text of the idea.",
    ),
    needed(
        "why",
        Kind::Text,
        "Why the task exists: what goes wrong or what is wanted without it.",
    ),
    optional(
        "parent",
        Kind::Text,
        "The id of the task this one is a step of, as an answer printed it.",
    ),
    optional(
        "name",
        Kind::Text,
        "A short name of the task, at most 32 letters, shown next to its title.",
    ),
    optional(
        "description",
        Kind::Text,
        "More about the work, at most 600 letters, when the title and the reason are not enough.",
    ),
    optional(
        "done_when",
        Kind::Text,
        "What has to be true for the task to be done.",
    ),
    optional(
        "after",
        Kind::Text,
        "The id of a task this one goes after: it waits for it while that one is open.",
    ),
    optional(
        "drawer",
        Kind::Text,
        "The id of the drawer to open it in, as memory_brief prints it; leave it out for the drawer of the folder.",
    ),
    optional(
        "for_owner",
        Kind::Boolean,
        "true when the task waits for the person who owns the memory, not for an agent.",
    ),
    optional(
        "idea",
        Kind::Boolean,
        "true writes the title down as an idea for later, not as a task to work on.",
    ),
    optional(
        "new",
        Kind::Boolean,
        "true opens it although an alive task looks alike; only after an answer showed that task.",
    ),
];

fn open(values: &Values) -> Run {
    let title = values.one("title").unwrap_or_default();
    let idea = values.flag("idea");
    let owner = values.flag("for_owner").then_some("owner");
    let words = Words::of("open")
        .value("drawer", values.one("drawer"))
        .value("parent", values.one("parent"))
        .value("why", values.one("why"))
        .value("name", values.one("name"))
        .value("description", values.one("description"))
        .value("done-when", values.one("done_when"))
        .value("after", values.one("after"))
        .value("for", owner)
        .flag("new", values.flag("new"));
    if idea {
        words.value("idea", Some(title)).run()
    } else {
        words.rest([title]).run()
    }
}

/// `memory_open_task`.
pub const OPEN: Spec = Spec {
    command: "open",
    title: "Open a task",
    description: "Opens a task: a piece of work that will take more than this answer, or one step of it under a parent, with the reason it exists. If an alive task looks alike, it opens nothing and shows it: take that one, open yours under it with parent, or call again with new. With idea, the title is kept as an idea for later. (command `kioku open`)",
    fields: &OPEN_FIELDS,
    reads: false,
    always: true,
    words: Build::Plain(open),
};

const TAKE_FIELDS: [Field; 2] = [
    needed("task", Kind::Text, TASK),
    optional(
        "relay",
        Kind::Boolean,
        "true takes over a task held by another still-live session of the same agent (for example after opening a new chat).",
    ),
];

fn take(values: &Values) -> Run {
    Words::of("take")
        .flag("relay", values.flag("relay"))
        .rest([values.one("task").unwrap_or_default()])
        .run()
}

/// `memory_take_task`.
pub const TAKE: Spec = Spec {
    command: "take",
    title: "Take a task",
    description: "Takes a task before you work on it: it becomes yours, held by this session and in progress. The answer gives the note where it was left, when there is one, and its agreements, decisions and memories. (command `kioku take`)",
    fields: &TAKE_FIELDS,
    reads: false,
    always: true,
    words: Build::Plain(take),
};

const NOTE_FIELDS: [Field; 2] = [
    needed("task", Kind::Text, TASK),
    needed(
        "text",
        Kind::Text,
        "Where the work stands: what is done, what is next, what is in the way.",
    ),
];

fn note(values: &Values) -> Run {
    let task = values.one("task").unwrap_or_default();
    Words::of("note")
        .rest([task, values.one("text").unwrap_or_default()])
        .run()
}

/// `memory_note_task`.
pub const NOTE: Spec = Spec {
    command: "note",
    title: "Note where a task stands",
    description: "Writes on a task where the work stands: call it before you stop or move to another task, so that the next session can go on from there. (command `kioku note`)",
    fields: &NOTE_FIELDS,
    reads: false,
    always: true,
    words: Build::Plain(note),
};

const PARK_FIELDS: [Field; 2] = [
    needed("task", Kind::Text, TASK),
    needed(
        "note",
        Kind::Text,
        "Where you leave the task and what comes next when it is taken again.",
    ),
];

fn park(values: &Values) -> Run {
    Words::of("park")
        .value("note", values.one("note"))
        .rest([values.one("task").unwrap_or_default()])
        .run()
}

/// `memory_park_task`.
pub const PARK: Spec = Spec {
    command: "park",
    title: "Park a task",
    description: "Sets a task aside when something more urgent comes, with a note that says where you leave it and what comes next. (command `kioku park`)",
    fields: &PARK_FIELDS,
    reads: false,
    always: false,
    words: Build::Plain(park),
};

const CLOSE_FIELDS: [Field; 5] = [
    needed("task", Kind::Text, TASK),
    needed(
        "outcome",
        Kind::OneOf(&["done", "abandoned"]),
        "done when the work is finished, abandoned when it will not be done.",
    ),
    needed(
        "reason",
        Kind::Text,
        "Why the task is closed: what was done, or why it is left.",
    ),
    optional(
        "proof",
        Kind::Text,
        "Needed for done: a commit hash, the number of a memory, or the path of a file that exists.",
    ),
    optional(
        "close_children",
        Kind::Boolean,
        "With abandoned only: true closes the open steps of the task too.",
    ),
];

fn close(values: &Values) -> Run {
    let done = values.one("outcome") == Some("done");
    Words::of("close")
        .flag("done", done)
        .flag("abandoned", !done)
        .value("reason", values.one("reason"))
        .value("proof", values.one("proof"))
        .flag("close-children", values.flag("close_children"))
        .rest([values.one("task").unwrap_or_default()])
        .run()
}

/// `memory_close_task`.
pub const CLOSE: Spec = Spec {
    command: "close",
    title: "Close a task",
    description: "Closes a task: done, with its proof (a commit, a memory number or the path of a file), or abandoned, with the reason. When something is still open in it, it closes nothing and says what to do first. (command `kioku close`)",
    fields: &CLOSE_FIELDS,
    reads: false,
    always: true,
    words: Build::Plain(close),
};
