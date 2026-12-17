//! An install of this installer that is still in a file as the installer wrote it, when what the install of now would write is
//! another thing (another program, another house). The manifest knows the entries by their fingerprint: an entry of the file whose
//! fingerprint is in the manifest is ours. If the file has entries of ours and the install would add or change something that
//! the manifest does not have, the install would put a second set beside the first, so the file is refused and `kioku admin sync`
//! is said to be the way to bring it up to date. An entry of ours that is missing, and that the install writes as it was
//! written, is not another thing: it is written again. This code never says what an entry holds: it says how many there are.

use crate::install_file::Want;
use crate::install_sha::of_value;
use serde_json::{Map, Value};

/// The cause that stops a file that has `count` entries of an earlier install and that the install would write another way.
pub(crate) fn cause(count: usize) -> String {
    format!(
        "has entries of an earlier install of this installer that are not the ones it would write now: {count} found; `kioku admin sync` brings them up to date, and the installer adds nothing beside them"
    )
}

/// The object at `place`, from the top, when the file has it.
fn object_at<'a>(root: &'a Map<String, Value>, place: &[String]) -> Option<&'a Map<String, Value>> {
    let mut object = root;
    for name in place {
        object = object.get(name)?.as_object()?;
    }
    Some(object)
}

/// What the file holds of the places of the wants: how many entries are ours, and whether something that the install would
/// write is not in the manifest.
#[derive(Default)]
struct Look {
    ours: usize,
    differs: bool,
}

fn look_keys(
    root: &Map<String, Value>,
    (place, pairs): (&[String], &[(String, Value)]),
    known: &[String],
    seen: &mut Look,
) {
    let object = object_at(root, place);
    for (name, value) in pairs {
        match object.and_then(|inside| inside.get(name)) {
            Some(found) if known.contains(&of_value(found)) => {
                seen.ours = seen.ours.saturating_add(1);
                seen.differs |= found != value;
            }
            Some(_) => {}
            None => seen.differs |= !known.contains(&of_value(value)),
        }
    }
}

fn look_items(
    root: &Map<String, Value>,
    (place, items): (&[String], &[Value]),
    known: &[String],
    seen: &mut Look,
) {
    let list = place
        .split_last()
        .and_then(|(leaf, parents)| object_at(root, parents)?.get(leaf)?.as_array());
    let found = list.map_or(&[][..], Vec::as_slice);
    let mine = found.iter().filter(|item| known.contains(&of_value(item)));
    seen.ours = seen.ours.saturating_add(mine.count());
    for item in items {
        seen.differs |= !found.contains(item) && !known.contains(&of_value(item));
    }
}

/// The cause that stops the file when the content `root` holds entries of an earlier install and the wants would add or change
/// something that the manifest does not have.
pub(crate) fn stale(wants: &[Want], root: &Map<String, Value>, known: &[String]) -> Option<String> {
    let mut seen = Look::default();
    if known.is_empty() {
        return None;
    }
    for want in wants {
        match want {
            Want::Keys { place, pairs } => look_keys(root, (place, pairs), known, &mut seen),
            Want::Items { place, items } => look_items(root, (place, items), known, &mut seen),
            // A switch holds false, the same for every install: it is never an entry of an earlier one that differs.
            Want::Off { .. } => {}
        }
    }
    (seen.ours > 0 && seen.differs).then(|| cause(seen.ours))
}
