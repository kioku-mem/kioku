//! The `kioku describe` command.

use crate::failure::Failure;
use crate::notes::{read_body, say};
use crate::session::{current_dir, locate_home, required_agent};
use kioku_core::render_drawers::description_report;
use kioku_core::{DrawerChoice, Store, context};
use std::io::{Read, Write};

/// Writes the description of a drawer, or shows it when there is no text. A text of `-` is read from the input.
///
/// # Errors
/// Returns the failure of the command.
pub fn run(
    drawer: Option<&str>,
    text: Option<String>,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let caller = required_agent()?;
    let text = text.map(|text| read_body(text, input)).transpose()?;
    let home = locate_home()?;
    let folder = context::folder(&home, &current_dir()?);
    let mut store = Store::open(&home)?;
    let choice = drawer.map_or(DrawerChoice::Here(folder.as_deref()), DrawerChoice::Named);
    match text {
        Some(text) => {
            let described = store.describe_drawer(&caller, choice, &text)?;
            say(
                out,
                &format!(
                    "described {} | lines {}\n",
                    described.drawer, described.lines
                ),
            )
        }
        None => say(
            out,
            &description_report(&store.drawer_description(&caller, choice)?),
        ),
    }
}
