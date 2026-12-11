//! The questions of a package: what the person who installs it answers (a name, a language, a folder), as the list says it
//! under `questions`. The program asks nothing: the answers come on the command line, one `--answer <id>=<value>` for each
//! question, and a question without an answer takes its default. In a file that asks to be filled, in the settings and in the
//! commands of the package, the mark `{{answer.<id>}}` becomes the answer.

use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_command::said;
use crate::install_package::Package;
use crate::install_requires::texts;
use serde_json::Value;

/// The start of the name of the mark of an answer, before the id of its question.
pub(crate) const ANSWER: &str = "answer.";

/// One question of a package, checked.
pub(crate) struct Question {
    /// Letters, digits and dashes; the mark of its answer is `{{answer.<id>}}`.
    pub(crate) id: String,
    /// The text of the question in each language that the list gives, as the language and the text.
    texts: Vec<(String, String)>,
    default: Option<String>,
    /// The answers that are valid, when the list closes them.
    choices: Option<Vec<String>>,
}

/// The answers of a run: the value of each question, given or its default, and the ids of the questions that were given one.
#[derive(Default)]
pub(crate) struct Answers {
    pub(crate) values: Vec<(String, String)>,
    pub(crate) answered: Vec<String>,
}

impl Answers {
    /// The text with the mark of each answer changed for the answer.
    pub(crate) fn put_in(&self, text: &str) -> String {
        self.values
            .iter()
            .fold(text.to_owned(), |text, (id, value)| {
                text.replace(&format!("{{{{{ANSWER}{id}}}}}"), value)
            })
    }
}

fn id_of(raw: &Value, at: &str) -> Result<String, String> {
    let id =
        (raw.get("id").and_then(Value::as_str)).ok_or_else(|| format!("{at} has no text `id`"))?;
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return Err(format!(
            "{at} has an id that is not made of letters, digits and dashes"
        ));
    }
    Ok(id.to_owned())
}

fn one(raw: &Value, at: &str) -> Result<Question, String> {
    let id = id_of(raw, at)?;
    let texts_of: Option<Vec<(String, String)>> = (raw.get("text").and_then(Value::as_object))
        .filter(|all| !all.is_empty())
        .and_then(|all| {
            all.iter()
                .map(|(language, text)| {
                    text.as_str()
                        .map(|text| (language.clone(), text.to_owned()))
                })
                .collect()
        });
    let texts_of = texts_of.ok_or_else(|| format!("{at} has no object of texts `text`"))?;
    let default = match raw.get("default") {
        None => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(_) => return Err(format!("{at} has a `default` that is not a text")),
    };
    let choices = match raw.get("choices") {
        None => None,
        some => Some(texts(some, "choices", at)?),
    };
    if let (Some(default), Some(choices)) = (&default, &choices)
        && !choices.contains(default)
    {
        return Err(format!("{at} has a default that is not one of its choices"));
    }
    Ok(Question {
        id,
        texts: texts_of,
        default,
        choices,
    })
}

/// The questions of the list, which may have none.
///
/// # Errors
/// Returns what is wrong with them: `questions` that is not a list, a question without an id made of letters, digits and
/// dashes or without its texts, a default out of the choices, two questions with one id.
pub(crate) fn read(list: &Value) -> Result<Vec<Question>, String> {
    let all = match list.get("questions") {
        None => return Ok(Vec::new()),
        Some(Value::Array(all)) => all,
        Some(_) => return Err("`questions` is not a list".to_owned()),
    };
    let mut found: Vec<Question> = Vec::new();
    for (number, raw) in all.iter().enumerate() {
        let question = one(raw, &format!("questions {}", number.saturating_add(1)))?;
        if found.iter().any(|before| before.id == question.id) {
            return Err(format!("two questions have the id {}", question.id));
        }
        found.push(question);
    }
    Ok(found)
}

/// The answers of the command line, each `<id>=<value>`, which only a run with a package takes.
///
/// # Errors
/// Returns a command line that is badly written: an answer without `=`, or answers without `--package`.
pub(crate) fn given(raw: &[String], package: bool) -> Result<Vec<(String, String)>, Failure> {
    if !package && !raw.is_empty() {
        return Err(Failure::usage("--answer goes with --package"));
    }
    raw.iter()
        .map(|one| {
            one.split_once('=')
                .map(|(id, value)| (id.to_owned(), value.to_owned()))
                .ok_or_else(|| {
                    Failure::usage(format!(
                        "--answer takes <id>=<value>, like name=Ada; got {}",
                        plain(one)
                    ))
                })
        })
        .collect()
}

/// The ids of the questions that the run was given an answer to, when the package asks any.
pub(crate) fn ids_answered(package: &Package) -> Option<Vec<String>> {
    (!package.questions.is_empty()).then(|| package.answers.answered.clone())
}

/// The texts of a question in one line: each language with its text, with their letters as they are.
fn line_of(question: &Question) -> String {
    let texts: Vec<String> = (question.texts.iter())
        .map(|(language, text)| format!("{}: {}", said(language), said(text)))
        .collect();
    format!("question {} | {}", question.id, texts.join(" | "))
}

/// The package with the answers of the run: the given ones, and the default of each question that was not given one.
///
/// # Errors
/// Refuses an answer to a question that the package does not ask, or out of the choices of its question, an answer given
/// twice, and questions that have neither an answer nor a default, with a line for each.
pub(crate) fn answered(
    mut package: Package,
    given: &[(String, String)],
) -> Result<Package, Failure> {
    let name = plain(&package.name);
    let mut answers = Answers::default();
    for (id, value) in given {
        let Some(question) = package.questions.iter().find(|question| question.id == *id) else {
            return Err(Failure::refused(format!(
                "--answer {} names no question of the package {name}",
                plain(id)
            )));
        };
        if let Some(choices) = &question.choices
            && !choices.contains(value)
        {
            return Err(Failure::refused(format!(
                "--answer {id} is {}, which is not one of {}",
                plain(value),
                plain(&choices.join(", "))
            )));
        }
        if answers.answered.contains(id) {
            return Err(Failure::refused(format!("--answer {id} is given twice")));
        }
        answers.answered.push(id.clone());
    }
    let mut missing = Vec::new();
    for question in &package.questions {
        let value = (given.iter())
            .find(|(id, _)| *id == question.id)
            .map(|(_, value)| value.clone())
            .or_else(|| question.default.clone());
        match value {
            Some(value) => answers.values.push((question.id.clone(), value)),
            None => missing.push(line_of(question)),
        }
    }
    if !missing.is_empty() {
        return Err(Failure::refused(format!(
            "the package {name} asks questions that have no answer and no default\n{}\nhint: give each one with --answer <id>=<value>",
            missing.join("\n")
        )));
    }
    package.answers = answers;
    Ok(package)
}
