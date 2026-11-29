//! What a moment of a hook does when running one command inside is not all of it: the fields of the input that it reads
//! besides the folder and the session, and the work it does inside the deadline.

use crate::hook::{Moment, Outcome, Stage};
use crate::hook_input::Fields;
use std::time::Instant;

/// The own work of a moment.
#[derive(Debug)]
pub(crate) struct Own {
    /// The fields of the first level of the input that the work reads.
    pub(crate) fields: &'static [&'static str],
    /// The work: it runs the commands inside by `stage`, or none, and says what happened. A work that has nothing to say
    /// makes an empty answer (`Outcome::Made`), which is not a failure.
    pub(crate) work: fn(&Work<'_>) -> Outcome,
}

/// What the own work of a moment is given, once the input is read and the call is set.
pub(crate) struct Work<'a> {
    /// The moment.
    pub(crate) moment: &'a Moment,
    /// What the input told.
    pub(crate) fields: &'a Fields,
    /// Runs a command inside.
    pub(crate) stage: Stage,
    /// When the deadline ends: the work does not begin a command after it.
    pub(crate) ends: Instant,
    /// The seconds of the deadline.
    pub(crate) seconds: u64,
}

impl Work<'_> {
    /// Whether the deadline is over.
    pub(crate) fn is_late(&self) -> bool {
        Instant::now() >= self.ends
    }
}

/// Takes away the record that an answer left, when the answer could not be written.
pub(crate) fn take_back(outcome: &Outcome) {
    if let Outcome::Recorded { record, .. } = outcome {
        std::fs::remove_file(record).ok();
    }
}
