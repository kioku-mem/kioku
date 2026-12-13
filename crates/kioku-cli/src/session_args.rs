//! Reading the commands of the notes of a session from the command line.

use crate::args::Command;
use crate::failure::Failure;
use crate::nucleus;
use crate::parsed::Parsed;
use crate::session_fit;

/// What the person asked for about the notes of the session.
#[derive(Debug, Eq, PartialEq)]
pub enum SessionCommand {
    /// Show the notes.
    Show,
    /// Note how to work.
    Agree { key: String, text: String },
    /// Note what is left to check, and who brought it.
    Pending {
        key: String,
        text: String,
        from: Option<String>,
    },
    /// Take a line out.
    Drop { key: String },
    /// Archive the notes and the rung.
    Close,
}

fn session_command(command: SessionCommand) -> Command {
    Command::Session(command)
}

pub(crate) fn session(parsed: &Parsed) -> Result<Command, Failure> {
    let which = parsed.words.get(1).map(String::as_str);
    match which {
        None | Some("show") => {
            parsed.allow(&[], "session show")?;
            parsed.exactly(0, "session show")?;
            Ok(session_command(SessionCommand::Show))
        }
        Some("agree") => {
            parsed.allow(&[], "session agree")?;
            let [key, text] = parsed.exactly(2, "session agree <key> <text>")? else {
                return Err(Failure::usage("usage: kioku session agree <key> <text>"));
            };
            let key = nucleus::key(key)?;
            let text = session_fit::text(text, &format!("session agree {key}"), "")?;
            Ok(session_command(SessionCommand::Agree { key, text }))
        }
        Some("pending") => {
            parsed.allow(&["from"], "session pending")?;
            let [key, text] = parsed.exactly(2, "session pending <key> <text>")? else {
                return Err(Failure::usage(
                    "usage: kioku session pending <key> <text> [--from <who>]",
                ));
            };
            let key = nucleus::key(key)?;
            let from = parsed
                .one("from")?
                .map(|who| nucleus::who(&who))
                .transpose()?;
            let tail = from
                .as_ref()
                .map_or_else(String::new, |who| format!(" --from {who}"));
            let text = session_fit::text(text, &format!("session pending {key}"), &tail)?;
            Ok(session_command(SessionCommand::Pending { key, text, from }))
        }
        Some("drop") => {
            parsed.allow(&[], "session drop")?;
            let [key] = parsed.exactly(1, "session drop <key>")? else {
                return Err(Failure::usage("usage: kioku session drop <key>"));
            };
            Ok(session_command(SessionCommand::Drop {
                key: nucleus::key(key)?,
            }))
        }
        Some("close") => {
            parsed.allow(&[], "session close")?;
            parsed.exactly(0, "session close")?;
            Ok(session_command(SessionCommand::Close))
        }
        Some(other) => Err(Failure::usage(format!(
            "unknown session command '{}'; the ones there are: show, agree, pending, drop and close",
            kioku_core::render::escape_line(other)
        ))),
    }
}
