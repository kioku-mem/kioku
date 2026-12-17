//! How a failed command is reported: an exit status and a message.

use kioku_core::Class;

/// Exit status for a refusal, with its cause and its way forward.
pub const REFUSED: u8 = 1;
/// Exit status for a command line that is not understood.
pub const USAGE: u8 = 2;
/// Exit status when there is no house or the database does not answer.
pub const NO_HOME: u8 = 3;
/// Exit status for a command that stopped to ask before it wrote anything.
pub const ASKED: u8 = 4;
/// Exit status for an install whose checks did not all pass: what it wrote stays.
pub const CHECKS: u8 = 5;

/// A command that did not succeed.
#[derive(Debug, Eq, PartialEq)]
pub struct Failure {
    /// The exit status of the process, one of the constants above.
    pub code: u8,
    /// What to tell the person, in plain ASCII English.
    pub message: String,
    /// Whether the message is a whole answer, printed as it is on the standard output.
    pub whole: bool,
}

impl Failure {
    /// A command line that is not understood.
    #[must_use]
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            code: USAGE,
            message: message.into(),
            whole: false,
        }
    }

    /// A refusal.
    #[must_use]
    pub fn refused(message: impl Into<String>) -> Self {
        Self {
            code: REFUSED,
            message: message.into(),
            whole: false,
        }
    }

    /// The refusal of an output that could not be written.
    #[must_use]
    pub fn unwritten(error: &std::io::Error) -> Self {
        Self::refused(format!("cannot write the output: {error}"))
    }

    /// A problem with the house or its database.
    #[must_use]
    pub fn no_home(message: impl Into<String>) -> Self {
        Self {
            code: NO_HOME,
            message: message.into(),
            whole: false,
        }
    }

    /// An answer that is one line of its own, printed as it is on the standard output, with the given status.
    #[must_use]
    pub fn answer(code: u8, line: impl Into<String>) -> Self {
        Self {
            code,
            message: line.into(),
            whole: true,
        }
    }
}

impl From<kioku_core::Error> for Failure {
    fn from(error: kioku_core::Error) -> Self {
        let code = match error.class() {
            Class::Refused => REFUSED,
            Class::Usage => USAGE,
            Class::Home => NO_HOME,
            Class::Asked => ASKED,
        };
        Self {
            code,
            message: error.to_string(),
            whole: code == ASKED,
        }
    }
}
