//! Parsing `kioku import` command-line arguments.

use crate::args::Command;
use crate::failure::Failure;
use crate::import::format::SourceFormat;
use crate::parsed::Parsed;
use kioku_core::render::escape_line;

/// Default maximum number of records accepted in one import file.
pub(crate) const DEFAULT_MAX_RECORDS: usize = 50_000;

/// Parsed `kioku import` request.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Request {
    /// Path to the export file.
    pub(crate) file: String,
    /// Explicit format, or `None` to autodetect.
    pub(crate) from: Option<SourceFormat>,
    /// Put every imported memory into this drawer.
    pub(crate) drawer: Option<String>,
    /// Put memories from unmapped projects into `home`.
    pub(crate) to_home: bool,
    /// Maximum number of records accepted before refusing.
    pub(crate) max_records: usize,
    /// Write to the database when true; dry-run otherwise.
    pub(crate) yes: bool,
}

pub(crate) fn parse(parsed: &Parsed) -> Result<Command, Failure> {
    parsed.allow(
        &["from", "drawer", "to-home", "max-records", "yes"],
        "import",
    )?;
    let [file] = parsed.exactly::<1>("import")?;
    let from = parsed
        .one("from")?
        .map(|text| SourceFormat::parse(&text))
        .transpose()?;
    let drawer = parsed.one("drawer")?;
    let to_home = parsed.flag("to-home");
    if drawer.is_some() && to_home {
        return Err(Failure::usage(
            "use either --drawer <id> or --to-home, not both",
        ));
    }
    let max_records = match parsed.one("max-records")? {
        None => DEFAULT_MAX_RECORDS,
        Some(text) => text
            .parse::<usize>()
            .ok()
            .filter(|n| *n >= 1)
            .ok_or_else(|| {
                Failure::usage(format!(
                    "--max-records must be a positive whole number (got '{}')",
                    escape_line(&text)
                ))
            })?,
    };
    Ok(Command::Import(Request {
        file: file.clone(),
        from,
        drawer,
        to_home,
        max_records,
        yes: parsed.flag("yes"),
    }))
}
