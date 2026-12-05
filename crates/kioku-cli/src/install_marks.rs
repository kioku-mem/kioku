//! What the manifest says of the entries that the installer puts in a file of JSON: the place, the kind and the SHA-256 of
//! the value, and whether the user already had it. Never the value itself.

use crate::install_file::Want;
use crate::install_sha::of_value;
use serde_json::{Map, Value, json};

/// The object at `place`, from the top of the file.
pub(crate) fn at<'a>(
    top: &'a Map<String, Value>,
    place: &[String],
) -> Option<&'a Map<String, Value>> {
    let mut object = top;
    for name in place {
        object = object.get(name)?.as_object()?;
    }
    Some(object)
}

/// One line of the manifest for each entry that the wants put in a file that held `before`.
pub(crate) fn entries(wants: &[Want], before: &Map<String, Value>) -> Vec<Value> {
    let mut found = Vec::new();
    for want in wants {
        match want {
            Want::Keys { place, pairs } => {
                let object = at(before, place);
                for (name, value) in pairs {
                    let mut full = place.clone();
                    full.push(name.clone());
                    found.push(json!({
                        "place": full.join("."),
                        "kind": "key",
                        "sha256": of_value(value),
                        "pre_existing": object.and_then(|inside| inside.get(name)) == Some(value),
                    }));
                }
            }
            Want::Items { place, items } => {
                let list = place
                    .split_last()
                    .and_then(|(leaf, parents)| at(before, parents)?.get(leaf)?.as_array());
                for item in items {
                    found.push(json!({
                        "place": place.join("."),
                        "kind": "item",
                        "sha256": of_value(item),
                        "pre_existing": list.is_some_and(|all| all.contains(item)),
                    }));
                }
            }
        }
    }
    found
}
