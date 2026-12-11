//! The files of a package that ask to be filled: text in UTF-8 whose marks become what the run knows and what the person
//! answered. A mark is `{{`, a name made of letters, digits, `_`, `.` and `-`, and `}}`; anything else between braces is text.
//! A mark that is not one of the known ones refuses the whole package.

use crate::failure::Failure;
use crate::install_house::House;
use crate::install_package::Item;
use crate::install_questions::{ANSWER, Question};
use kioku_core::AgentKind;

/// The names of the marks that a filled file may have besides the answers.
pub(crate) const FIXED: [&str; 6] = [
    "package_dir",
    "user_dir",
    "house_dir",
    "agent_dir",
    "owner_name",
    "agent_name",
];

/// The marks of a text, in order, each with where it starts and where it ends (the whole `{{name}}`) and its name.
fn marks(text: &str) -> Vec<(usize, usize, &str)> {
    let mut found = Vec::new();
    let mut from = 0_usize;
    while let Some(start) = (text.get(from..))
        .and_then(|rest| rest.find("{{"))
        .map(|at| at.saturating_add(from))
    {
        let inner = start.saturating_add(2);
        let rest = text.get(inner..).unwrap_or_default();
        let length = (rest.bytes())
            .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
            .count();
        let name = rest.get(..length).unwrap_or_default();
        if length > 0
            && rest
                .get(length..)
                .is_some_and(|after| after.starts_with("}}"))
        {
            let end = inner.saturating_add(length).saturating_add(2);
            found.push((start, end, name));
            from = end;
        } else {
            from = start.saturating_add(1);
        }
    }
    found
}

/// Checks each file that asks to be filled: text in UTF-8, with no mark but the known ones and the answers of `questions`.
///
/// # Errors
/// Returns what is wrong: a file that is not text in UTF-8, or the first mark that is not known, with its file.
pub(crate) fn check(files: &[Item], questions: &[Question]) -> Result<(), String> {
    for item in files.iter().filter(|item| item.fill) {
        let source = &item.source;
        let text = std::str::from_utf8(&item.bytes)
            .map_err(|_| format!("the file {source} asks to be filled and is not text in UTF-8"))?;
        for (_, _, name) in marks(text) {
            let answer = name.strip_prefix(ANSWER);
            let known = FIXED.contains(&name)
                || answer.is_some_and(|id| questions.iter().any(|question| question.id == id));
            if !known {
                return Err(format!(
                    "the file {source} has the mark {{{{{name}}}}}, which is not a mark of a filled file"
                ));
            }
        }
    }
    Ok(())
}

/// The bytes of a filled file with each mark changed for its value in `values`, given by the name of the mark.
pub(crate) fn fill(bytes: &[u8], values: &[(String, String)]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return bytes.to_vec();
    };
    let mut out = String::new();
    let mut at = 0_usize;
    for (start, end, name) in marks(text) {
        out.push_str(text.get(at..start).unwrap_or_default());
        match values.iter().find(|(known, _)| known == name) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(text.get(start..end).unwrap_or_default()),
        }
        at = end;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out.into_bytes()
}

/// The name of the owner of the house of the run.
///
/// # Errors
/// Returns the failure of a house whose agents cannot be read.
pub(crate) fn owner_of(house: &House) -> Result<String, Failure> {
    match house {
        House::Opens { owner, .. } => Ok(owner.clone()),
        House::Exists { store, .. } => Ok(store
            .agents()?
            .into_iter()
            .find(|agent| agent.kind == AgentKind::Owner)
            .map_or_default(|agent| agent.name)),
    }
}
