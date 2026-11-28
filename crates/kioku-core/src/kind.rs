//! The type of a memory.

/// The type of a memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Work to do or work done.
    Task,
    /// Something learned.
    Lesson,
    /// A fact worth keeping.
    Knowledge,
    /// A choice that was made, and why.
    Decision,
}

impl Kind {
    /// Every type, in the order they are listed to people.
    pub const ALL: [Kind; 4] = [Self::Task, Self::Lesson, Self::Knowledge, Self::Decision];

    /// The word stored in the database and shown to people.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Task => "task",
            Self::Lesson => "lesson",
            Self::Knowledge => "knowledge",
            Self::Decision => "decision",
        }
    }

    /// Reads a type from its word.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }

    /// The list of types, ready to show in a message.
    #[must_use]
    pub fn list() -> String {
        Self::ALL.map(Self::as_str).join(", ")
    }
}
