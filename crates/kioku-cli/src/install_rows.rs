//! The platforms that `kioku admin install` looks at: what the machine has of each one, and which ones the run takes.

use crate::admin_detect::{Status, Surroundings, status_of};
use crate::admin_hookup::unknown_platform;
use crate::failure::Failure;
use crate::install_agents::{installable, platforms};
use crate::install_file::shown;
use std::fmt::Write;

/// A platform of the machine and whether the run takes it.
pub(crate) struct Row {
    pub(crate) name: &'static str,
    pub(crate) status: Status,
    pub(crate) chosen: bool,
}

/// The platforms of the machine, with the ones that the run takes marked: the ones that `--only` names, or else the ones that
/// are found. A platform that is named and is not on the machine, or no platform at all, is a refusal, except a platform of
/// `provided`, whose program a requirement of the package puts.
pub(crate) fn choose(
    only: Option<&str>,
    around: &Surroundings,
    provided: &[&str],
) -> Result<Vec<Row>, Failure> {
    let wanted: Option<Vec<&str>> = only.map(|text| text.split(',').collect());
    for word in wanted.iter().flatten() {
        if installable(word).is_none() {
            return Err(unknown_platform(word));
        }
    }
    let rows: Vec<Row> = platforms()
        .iter()
        .filter(|platform| platform.form.is_some())
        .map(|platform| {
            let status = status_of(platform, around);
            let chosen = match &wanted {
                Some(names) => names.contains(&platform.name),
                None => status.found(),
            };
            Row {
                name: platform.name,
                status,
                chosen,
            }
        })
        .collect();
    if let Some(row) = rows.iter().find(|row| {
        row.chosen && matches!(row.status, Status::Absent) && !provided.contains(&row.name)
    }) {
        return Err(Failure::refused(format!(
            "{} was not found on this machine, so there is nothing to configure\nhint: `kioku admin detect` says what is found",
            row.name
        )));
    }
    if !rows.iter().any(|row| row.chosen) {
        return Err(Failure::refused(
            "no platform was found on this machine\nhint: `kioku admin detect` says what is found; --only names a platform to configure anyway",
        ));
    }
    Ok(rows)
}

/// The line of a platform: what was found and the path that is the evidence.
pub(crate) fn status_line(name: &str, status: &Status) -> String {
    match status {
        Status::Found { program, config } => {
            let mut text = format!("platform {name} | found | program {}", shown(program));
            if let Some(config) = config {
                write!(text, " | config {}", shown(config)).ok();
            }
            text
        }
        Status::Configured(config) => format!("platform {name} | found | config {}", shown(config)),
        Status::ConfigOnly(config) => {
            format!("platform {name} | config-only | config {}", shown(config))
        }
        Status::ProgramOnly(program) => {
            format!(
                "platform {name} | program-only | program {}",
                shown(program)
            )
        }
        Status::Absent => format!("platform {name} | absent"),
    }
}
