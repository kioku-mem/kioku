//! The tools that write memories and hints: save, supersede and jot.

use crate::fields::{Field, Kind, Values, needed, optional};
use crate::spec::{Build, Run, Spec, Words};

const SAVE_FIELDS: [Field; 7] = [
    needed(
        "kind",
        Kind::OneOf(&["task", "lesson", "knowledge", "decision"]),
        "What the memory is. For what later sessions will need: lesson (learned the hard way), knowledge (how something is) or decision (what was decided and why). task is about the work of one task and is archived when the task is closed; its progress step by step goes to memory_note_task.",
    ),
    needed(
        "title",
        Kind::Text,
        "A short title that says what the memory is about, in words a later search would use.",
    ),
    needed(
        "body",
        Kind::Text,
        "The whole text of the memory: what was decided or learned, why, and where it comes from. It is kept as written.",
    ),
    optional(
        "task",
        Kind::Text,
        "The id of the task the memory belongs to, as memory_brief or memory_take_task printed it, for example home-a1b2; leave it out for a loose memory.",
    ),
    optional(
        "drawer",
        Kind::Text,
        "The id of the drawer to keep it in, as memory_brief prints it; leave it out for the drawer of the folder or of the task.",
    ),
    optional(
        "things",
        Kind::Texts,
        "Things of the map the memory is about, each as name or name:kind (for a thing of another drawer, the name, an at sign and the drawer). The words of the text are read for things anyway.",
    ),
    optional(
        "new",
        Kind::Text,
        "The ticket that a stop of memory_save printed in its last line, to save anyway when yours is another matter. Never invented.",
    ),
];

fn save(values: &Values) -> Run {
    let title = values.one("title").unwrap_or_default();
    Words::of("save")
        .value("kind", values.one("kind"))
        .value("task", values.one("task"))
        .value("drawer", values.one("drawer"))
        .each("thing", values.list("things"))
        .value("new", values.one("new"))
        .rest([title, "-"])
        .run_with(values.one("body"))
}

/// `memory_save`.
pub const SAVE: Spec = Spec {
    command: "save",
    title: "Save a memory",
    description: "Saves a memory for later sessions: call it as soon as something is decided, corrected or learned that will be needed again. The step by step progress of a task goes to memory_note_task and an unverified clue to memory_jot. It stops a memory with nearly the same words as a kept one and shows it: correct it with memory_supersede or, if yours is another matter, call again with the ticket it printed in new. One that says the same in other words passes, so when the matter may already be kept, call memory_search first. The answer says which things of the map it names. (command `kioku save`)",
    fields: &SAVE_FIELDS,
    reads: false,
    always: true,
    words: Build::Plain(save),
};

const SUPERSEDE_FIELDS: [Field; 5] = [
    needed(
        "number",
        Kind::Integer,
        "The number of the memory to replace, as memory_search, memory_show or a stop of memory_save printed it.",
    ),
    needed(
        "reason",
        Kind::Text,
        "Why the memory is replaced: what changed or what was wrong.",
    ),
    needed("title", Kind::Text, "The title of the new version."),
    needed(
        "body",
        Kind::Text,
        "The whole text of the new version: it stands alone, the old text is not kept in it.",
    ),
    optional(
        "merge",
        Kind::Integers,
        "Numbers of other memories that say the same thing, replaced by the same new version.",
    ),
];

fn supersede(values: &Values) -> Run {
    let number = values.one("number").unwrap_or_default();
    let title = values.one("title").unwrap_or_default();
    Words::of("supersede")
        .value("reason", values.one("reason"))
        .each("merge", values.list("merge"))
        .rest([number, title, "-"])
        .run_with(values.one("body"))
}

/// `memory_supersede`.
pub const SUPERSEDE: Spec = Spec {
    command: "supersede",
    title: "Replace a memory",
    description: "Replaces a memory with a new version when what you know now corrects it: the old one stays as history and stops counting. Use it and not memory_save, so that two versions never stand side by side. With merge, other memories that say the same go into the same new version. (command `kioku supersede`)",
    fields: &SUPERSEDE_FIELDS,
    reads: false,
    always: true,
    words: Build::Plain(supersede),
};

const JOT_FIELDS: [Field; 2] = [
    needed(
        "text",
        Kind::Text,
        "The hint in one or two lines, with where it comes from: a path, a command that works, a trap.",
    ),
    optional(
        "task",
        Kind::Text,
        "The id of the task the hint belongs to, as memory_brief or memory_take_task printed it.",
    ),
];

fn jot(values: &Values) -> Run {
    Words::of("jot")
        .value("task", values.one("task"))
        .rest([values.one("text").unwrap_or_default()])
        .run()
}

/// `memory_jot`.
pub const JOT: Spec = Spec {
    command: "jot",
    title: "Jot a hint",
    description: "Leaves an unverified hint for whoever comes next: a path, a command that works, a trap. Searches show it to everybody as a hint that nobody checked. For something decided or verified use memory_save. (command `kioku jot`)",
    fields: &JOT_FIELDS,
    reads: false,
    always: false,
    words: Build::Plain(jot),
};
