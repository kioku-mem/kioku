//! Puts what the installer wants into the content of a file of JSON, without taking out or moving anything that is in it:
//! what is new goes at the end of the object or of the list where it belongs.

use crate::install_file::{Verdict, Want};
use crate::install_marks::at;
use serde_json::{Map, Value};

fn dotted(place: &[String]) -> String {
    place.join(".")
}

/// The object at `place`, made of nothing but objects, which are created when they are not there.
pub(crate) fn descend<'a>(
    mut object: &'a mut Map<String, Value>,
    place: &[String],
) -> Result<&'a mut Map<String, Value>, Verdict> {
    for (depth, name) in place.iter().enumerate() {
        let next = object
            .entry(name.clone())
            .or_insert_with(|| Value::Object(Map::new()));
        let here = place.get(..=depth).unwrap_or_default();
        object = next
            .as_object_mut()
            .ok_or_else(|| Verdict::Manual(format!("`{}` is not a JSON object", dotted(here))))?;
    }
    Ok(object)
}

/// Puts the pairs in the object at `place`; the pairs that are already there with the same value are left. Says how many
/// were added.
fn add_keys(
    root: &mut Map<String, Value>,
    (place, pairs): (&[String], &[(String, Value)]),
) -> Result<usize, Verdict> {
    let object = descend(root, place)?;
    let mut added = 0_usize;
    for (name, value) in pairs {
        match object.get(name) {
            None => {
                object.insert(name.clone(), value.clone());
                added = added.saturating_add(1);
            }
            Some(found) if found == value => {}
            Some(_) => {
                let mut full = place.to_vec();
                full.push(name.clone());
                return Err(Verdict::Refused(format!(
                    "`{}` exists and is not from this installer",
                    dotted(&full)
                )));
            }
        }
    }
    Ok(added)
}

/// Puts the items at the end of the list at `place`, leaving the ones that are already in it. Says how many were added.
fn add_items(
    root: &mut Map<String, Value>,
    (place, items): (&[String], &[Value]),
) -> Result<usize, Verdict> {
    let (Some((leaf, parents)), true) = (place.split_last(), !place.is_empty()) else {
        return Ok(0);
    };
    let object = descend(root, parents)?;
    let entry = object
        .entry(leaf.clone())
        .or_insert_with(|| Value::Array(Vec::new()));
    let Value::Array(list) = entry else {
        return Err(Verdict::Manual(format!(
            "`{}` is not a JSON array",
            dotted(place)
        )));
    };
    let mut added = 0_usize;
    for item in items {
        if !list.contains(item) {
            list.push(item.clone());
            added = added.saturating_add(1);
        }
    }
    Ok(added)
}

/// Turns off the key `name` of the object at `place`: it becomes false when it is true, or when it is not there and
/// `absent_on`. Says whether it changed; the objects on the way are made only when it does.
fn turn_off(
    root: &mut Map<String, Value>,
    (place, name): (&[String], &str),
    absent_on: bool,
) -> Result<bool, Verdict> {
    let found = at(root, place).and_then(|object| object.get(name));
    let on = match found {
        Some(Value::Bool(on)) => *on,
        None => absent_on,
        Some(_) => {
            let mut full = place.to_vec();
            full.push(name.to_owned());
            return Err(Verdict::Manual(format!(
                "`{}` is not true or false",
                dotted(&full)
            )));
        }
    };
    if on {
        descend(root, place)?.insert(name.to_owned(), Value::Bool(false));
    }
    Ok(on)
}

/// Applies the wants to the content of a file and says what was added, in words that name no value of the file.
pub(crate) fn apply(wants: &[Want], root: &mut Map<String, Value>) -> Result<Vec<String>, Verdict> {
    let mut said = Vec::new();
    let mut groups: Vec<(String, usize)> = Vec::new();
    for want in wants {
        match want {
            Want::Keys { place, pairs } => {
                let count = add_keys(root, (place, pairs))?;
                match (count, pairs.first()) {
                    (0, _) => {}
                    (1, Some((name, _))) => {
                        let mut full = place.clone();
                        full.push(name.clone());
                        said.push(format!("key {}", dotted(&full)));
                    }
                    _ => said.push(format!("{} +{count} keys", dotted(place))),
                }
            }
            Want::Off {
                place,
                name,
                absent_on,
            } => {
                if turn_off(root, (place, name), *absent_on)? {
                    let mut full = place.clone();
                    full.push(name.clone());
                    said.push(format!("off {}", dotted(&full)));
                }
            }
            Want::Items { place, items } => {
                let count = add_items(root, (place, items))?;
                let label = place.first().cloned().unwrap_or_default();
                match groups.iter_mut().find(|(name, _)| *name == label) {
                    Some((_, total)) => *total = total.saturating_add(count),
                    None => groups.push((label, count)),
                }
            }
        }
    }
    for (label, count) in groups.into_iter().filter(|(_, count)| *count > 0) {
        let noun = if label == "hooks" { "group" } else { "item" };
        let plural = if count == 1 { "" } else { "s" };
        said.insert(0, format!("{label} +{count} {noun}{plural}"));
    }
    Ok(said)
}
