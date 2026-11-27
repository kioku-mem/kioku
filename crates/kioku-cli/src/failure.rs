//! How a failed command is reported: an exit status and a message.

use kioku_core::Class;

/// Exit status for a refusal, with its cause and its way forward.
pub const REFUSED: u8 = 1;
/// Exit status for a command line that is not understood.
pub const USAGE: u8 = 2;
/// Exit status when there is no house or the database does not answer.
pub const NO_HOME: u8 = 3;

/// A command that did not succeed.
#[derive(Debug, Eq, PartialEq)]
pub struct Failure {
    /// The exit status.
    pub code: u8,
    /// What to tell the person, in plain ASCII English.
    pub message: String,
}

impl Failure {
    /// A command line that is not understood.
    #[must_use]
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            code: USAGE,
            message: message.into(),
        }
    }

    /// A refusal.
    #[must_use]
    pub fn refused(message: impl Into<String>) -> Self {
        Self {
            code: REFUSED,
            message: message.into(),
        }
    }

    /// A problem with the house or its database.
    #[must_use]
    pub fn no_home(message: impl Into<String>) -> Self {
        Self {
            code: NO_HOME,
            message: message.into(),
        }
    }
}

impl From<kioku_core::Error> for Failure {
    fn from(error: kioku_core::Error) -> Self {
        let code = match error.class() {
            Class::Refused => REFUSED,
            Class::Usage => USAGE,
            Class::Home => NO_HOME,
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}
