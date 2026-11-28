//! Reading the memory a task comes from out of the command line: `--decision <number>` and `--no-decision`.

use crate::failure::Failure;
use crate::parsed::Parsed;
use kioku_core::DecisionChange;

/// The number given with `--decision`, when there is one.
pub(crate) fn given(parsed: &Parsed) -> Result<Option<i64>, Failure> {
    parsed
        .one("decision")?
        .map(|text| crate::memory_args::number(&text))
        .transpose()
}

/// What an edit asks for the memory a task comes from.
pub(crate) fn change(parsed: &Parsed) -> Result<DecisionChange, Failure> {
    match (given(parsed)?, parsed.flag("no-decision")) {
        (Some(_), true) => Err(Failure::usage(
            "give --decision to pin the task to a memory or --no-decision to take it away, not both",
        )),
        (Some(number), false) => Ok(DecisionChange::Set(number)),
        (None, true) => Ok(DecisionChange::Clear),
        (None, false) => Ok(DecisionChange::Keep),
    }
}
