//! The requirements of a package, before anything is planned: the run looks at each requirement of the agents that it takes
//! and, with `--yes`, runs the command that puts what is missing and looks again. An agent that `--only` names and that is not
//! on the machine is taken when a requirement says that it puts its program; once the requirements are put, the machine is
//! looked at again and the agents are found as they are now.

use crate::admin::say;
use crate::admin_detect::Surroundings;
use crate::failure::Failure;
use crate::hookup_trust::plain;
use crate::install_command::{Ended, deadline, ends_well, run_shown};
use crate::install_package::Package;
use crate::install_package_plan::folder_of;
use crate::install_plan::Folders;
use crate::install_requires::{AGENT_MARK, Requirement};
use crate::install_rows::{Row, choose};
use std::io::Write;

/// What the marks of the commands become.
pub(crate) struct Marks<'a> {
    /// The house of the run, as the lines of the settings write it.
    pub(crate) house: &'a str,
    /// The home folder of the user.
    pub(crate) user: &'a str,
    /// The name of the owner of the house.
    pub(crate) owner: &'a str,
    pub(crate) folders: &'a Folders,
}

/// The words of a command with its marks changed: the folder of the package, the home of the user, the house, for a
/// requirement or a check of one agent the folder of the settings of that agent, and the answers.
pub(crate) fn words_of(
    words: &[String],
    (package, marks): (&Package, &Marks<'_>),
    agent: Option<&str>,
) -> Vec<String> {
    let root = package.root.display().to_string();
    let dir = agent.map(|name| folder_of(name, marks.folders).display().to_string());
    words
        .iter()
        .map(|word| {
            let word = word
                .replace("{{package_dir}}", &root)
                .replace("{{user_dir}}", marks.user)
                .replace("{{house_dir}}", marks.house);
            let word = match &dir {
                Some(dir) => word.replace(AGENT_MARK, dir),
                None => word,
            };
            package.answers.put_in(&word)
        })
        .collect()
}

/// A command in a line.
pub(crate) fn shown(words: &[String]) -> String {
    plain(&words.join(" "))
}

/// The refusal that stops the run at a requirement, with what the run put before it, which stays.
fn stop(cause: String, put: &[String]) -> Failure {
    let message = match put {
        [] => cause,
        [one] => format!("{cause}\nhint: the requirement {one} was put by this run, and it stays"),
        many => format!(
            "{cause}\nhint: the requirements {} were put by this run, and they stay",
            many.join(", ")
        ),
    };
    Failure::refused(message)
}

/// Looks at each requirement that the agents `chosen` take and, with `yes`, puts each one that is missing. Says the names of the
/// ones that it put.
fn put_missing(
    package: &Package,
    (chosen, yes): (&[&str], bool),
    marks: &Marks<'_>,
    out: &mut dyn Write,
) -> Result<Vec<String>, Failure> {
    let seconds = deadline();
    let system = std::env::consts::OS;
    let mut put: Vec<String> = Vec::new();
    for requirement in package.requires.iter().filter(|one| one.taken(chosen)) {
        let Requirement { name, check, .. } = requirement;
        let name = plain(name);
        let agent = requirement.one_agent();
        let check = words_of(check, (package, marks), agent);
        if ends_well(&check, seconds) {
            say(out, &format!("require {name} | there\n"))?;
            continue;
        }
        let Some(command) = requirement.command_for(system) else {
            let cause = format!(
                "the requirement {name} is missing and has no command to put it on {system}"
            );
            return Err(stop(cause, &put));
        };
        let words = words_of(command, (package, marks), agent);
        let line = shown(&words);
        if !yes {
            say(
                out,
                &format!("require {name} | missing | would run {line}\n"),
            )?;
            continue;
        }
        say(out, &format!("require {name} | missing | running {line}\n"))?;
        let cause = match run_shown(&words, seconds, out) {
            Ended::InTime if ends_well(&check, seconds) => None,
            Ended::InTime => Some(format!(
                "the requirement {name} is still missing after {line} ran"
            )),
            Ended::Late => Some(format!(
                "the requirement {name} is still missing: {line} did not end in {seconds} seconds and was stopped"
            )),
            Ended::NotStarted(why) => Some(format!(
                "the requirement {name} is still missing: {line} could not be started: {why}"
            )),
        };
        if let Some(cause) = cause {
            return Err(stop(cause, &put));
        }
        say(out, &format!("require {name} | put\n"))?;
        put.push(name);
    }
    Ok(put)
}

/// The platforms of the run, after the requirements of the package are looked at and, with `yes`, put; and the names of the
/// requirements that the run put.
///
/// # Errors
/// Returns the refusal of the choice of the platforms, and of a requirement that is missing and is not put.
pub(crate) fn settle(
    (only, package, yes): (Option<&str>, Option<&Package>, bool),
    around: &Surroundings,
    marks: &Marks<'_>,
    out: &mut dyn Write,
) -> Result<(Vec<Row>, Vec<String>), Failure> {
    let Some(package) = package else {
        return Ok((choose(only, around, &[])?, Vec::new()));
    };
    let provided: Vec<&str> = (package.requires.iter())
        .filter_map(|requirement| requirement.provides.as_deref())
        .collect();
    let rows = choose(only, around, &provided)?;
    let chosen: Vec<&str> = (rows.iter())
        .filter(|row| row.chosen)
        .map(|row| row.name)
        .collect();
    let put = put_missing(package, (&chosen, yes), marks, out)?;
    if !yes {
        return Ok((rows, put));
    }
    Ok((choose(only, &Surroundings::read()?, &[])?, put))
}
