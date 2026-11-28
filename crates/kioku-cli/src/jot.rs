//! The `kioku jot` command.

use crate::failure::Failure;
use crate::notes::{read_body, say};
use crate::session::{current_dir, declared_job, locate_home, required_agent};
use kioku_core::render::jotted_line;
use kioku_core::{DrawerChoice, NewJot, Store, context};
use std::io::{Read, Write};

/// Leaves a jot and says where it fell. A text of `-` is read from the input.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    drawer: Option<&str>,
    task: Option<&str>,
    text: String,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let text = read_body(text, input)?;
    let caller = required_agent()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let choice = drawer.map_or(DrawerChoice::Here(folder.as_deref()), DrawerChoice::Named);
    let job = declared_job();
    let jotted = store.jot(
        &caller,
        &NewJot {
            drawer: choice,
            text: &text,
            job: job.as_deref(),
            task,
        },
    )?;
    let mut answer = format!("{}\n", jotted_line(&jotted));
    if jotted.job_refused {
        answer.push_str(
            "note: KIOKU_JOB is not a job label (1 to 64 lowercase letters, digits, - and _); the jot was kept without a job\n",
        );
    }
    say(out, &answer)
}
