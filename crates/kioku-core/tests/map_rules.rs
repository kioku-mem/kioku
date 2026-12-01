//! Each trigger and each unique index of the map has a case that gives another answer when it is dropped in a copy of
//! the house, so that taking a rule away is seen. The cases are those of `fixtures/map_cases.sql` and of
//! `fixtures/map_more_cases.sql`, and the list of what is dropped is `fixtures/map_rules.tsv`.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use map::{TestResult, case, world};

const RULES: &str = include_str!("fixtures/map_rules.tsv");

/// The rows of the list: what is dropped, its name and the id of its case.
fn rows() -> Vec<(&'static str, &'static str, &'static str)> {
    RULES
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [kind, name, id] = fields.as_slice() else {
                return None;
            };
            Some((*kind, *name, *id))
        })
        .collect()
}

/// The names of the triggers and the unique indexes that the migration of the map makes.
fn made_by_the_map() -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let (_temp, conn) = world()?;
    let mut statement = conn.prepare(
        "SELECT type, name FROM sqlite_schema
         WHERE ((type = 'trigger' AND tbl_name IN ('thing', 'thing_alias', 'cable', 'mention', 'thing_move'))
                OR name IN ('thing_one', 'thing_alias_one', 'cable_live_once'))
         ORDER BY rowid",
    )?;
    let found = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(found)
}

// the list names every trigger and every unique index of the map, once, and nothing else.
#[test]
fn the_list_names_every_trigger_and_unique_index_of_the_map() -> TestResult {
    assert_eq!(rows().len(), 58, "a row of the list is badly written");
    let mut listed: Vec<(String, String)> = rows()
        .into_iter()
        .map(|(kind, name, _)| (kind.to_owned(), name.to_owned()))
        .collect();
    let mut made = made_by_the_map()?;
    assert_eq!(made.len(), 58, "55 triggers and 3 unique indexes");
    listed.sort();
    made.sort();
    assert_eq!(listed, made);
    Ok(())
}

// with the rule dropped the case gives another answer than the one it gives with the rule; with it, it gives its own.
#[test]
fn each_trigger_and_unique_index_changes_a_case_when_it_is_dropped() -> TestResult {
    let mut kept = Vec::new();
    for (kind, name, id) in rows() {
        let case = case(id)?;
        let (_temp, conn) = world()?;
        if let Some(complaint) = case.complaint(&conn.execute_batch(case.sql)) {
            kept.push(format!("{name}: with the rule: {complaint}"));
        }
        let (_temp, conn) = world()?;
        conn.execute_batch(&format!("DROP {} {name}", kind.to_uppercase()))?;
        if case.complaint(&conn.execute_batch(case.sql)).is_none() {
            kept.push(format!(
                "{name}: dropped, the case {id} still gives its answer"
            ));
        }
    }
    assert!(kept.is_empty(), "{}", kept.join("\n"));
    Ok(())
}

// the cases about the internal drawer and those that need two statements keep giving their answer.
#[test]
fn the_extra_cases_give_what_the_rules_say() -> TestResult {
    let mut complaints = Vec::new();
    for id in [
        "X01", "X02", "X03", "X04", "X05", "X06", "X07", "X08", "X09", "X10", "X11", "X12", "X13",
        "X14", "X15", "X16", "X17", "X18", "X19",
    ] {
        complaints.extend(case(id)?.check()?);
    }
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
    Ok(())
}
