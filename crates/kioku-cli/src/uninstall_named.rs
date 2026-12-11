//! The plans of `kioku admin uninstall` for the files of a run, with the files that an edited entry still names kept. An item of
//! a list that the owner edited stays; when it names, by its path, a file that the installer wrote whole (the script of a hook
//! of a package), that file stays too, with its record, so that the hook that stays does not start a file that is gone.

use crate::failure::Failure;
use crate::uninstall_entries::still_names;
use crate::uninstall_manifest::{Entry, Kind, Loaded, Record};
use crate::uninstall_plan::{Act, Plan, plan};
use serde_json::Value;

/// The paths of the files that the items of lists that stay in the files of `plans` name, from `whole`.
fn named_by_left(plans: &[Plan<'_>], whole: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for one in plans {
        let items: Vec<&Entry> = (one.left.iter().copied())
            .filter(|entry| entry.kind == Kind::Item)
            .collect();
        if items.is_empty() {
            continue;
        }
        let Ok(Value::Object(mut root)) = serde_json::from_slice::<Value>(&one.old) else {
            continue;
        };
        for entry in items {
            found.extend(still_names(&mut root, entry, whole));
        }
    }
    found
}

/// The plan of each file of `chosen`. A file that an item that stays names by its path is kept, with a `left` line.
///
/// # Errors
/// Returns the refusal of a file that cannot be read.
pub(crate) fn plans_of<'a>(
    loaded: &'a Loaded,
    chosen: &[&'a Record],
) -> Result<Vec<Plan<'a>>, Failure> {
    let whole: Vec<String> = (loaded.records.iter())
        .filter(|record| {
            (record.entries.iter()).any(|entry| entry.kind == Kind::File && !entry.pre_existing)
        })
        .map(|record| record.path.display().to_string())
        .collect();
    let mut names = vec![loaded.executable.clone()];
    names.extend(whole.iter().cloned());
    let mut plans = (chosen.iter())
        .map(|record| plan(record, &names))
        .collect::<Result<Vec<_>, _>>()?;
    let kept = named_by_left(&plans, &whole);
    for one in &mut plans {
        let path = one.record.path.display().to_string();
        let goes = matches!(one.act, Act::Delete | Act::Restore(_) | Act::Rewrite(_));
        if goes && kept.contains(&path) {
            one.act = Act::Keep;
            one.left = (one.record.entries.iter())
                .filter(|entry| !entry.pre_existing)
                .collect();
            one.held = true;
        }
    }
    Ok(plans)
}
