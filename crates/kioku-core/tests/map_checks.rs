//! Each check of the tables of the map refuses a statement with its own name, and accepts the twin of that statement with
//! only the defect taken away. A check that a trigger of the same table refuses first is tried in a copy of the house
//! where that trigger is dropped, so that the check is the one that answers. `fixtures/map_checks.tsv` has the list.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use map::{TestResult, world};

const CHECKS: &str = include_str!("fixtures/map_checks.tsv");

/// One row of the list.
struct Check {
    says: &'static str,
    guards: Vec<&'static str>,
    bad: &'static str,
    twin: &'static str,
}

fn rows() -> Vec<Check> {
    CHECKS
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [says, guards, bad, twin] = fields.as_slice() else {
                return None;
            };
            Some(Check {
                says,
                guards: guards.split(',').filter(|guard| *guard != "-").collect(),
                bad,
                twin,
            })
        })
        .collect()
}

fn world_without(
    guards: &[&str],
) -> Result<(house::Temp, rusqlite::Connection), Box<dyn std::error::Error>> {
    let (temp, conn) = world()?;
    for guard in guards {
        conn.execute_batch(&format!("DROP TRIGGER {guard}"))?;
    }
    Ok((temp, conn))
}

// every check of the five tables is in the list, and the list has no check that is not in a table.
#[test]
fn the_list_has_every_check_of_the_tables_of_the_map() -> TestResult {
    let (_temp, conn) = world()?;
    let mut checks = 0;
    let mut text = String::new();
    for table in ["thing", "thing_alias", "cable", "mention", "thing_move"] {
        let sql: String = conn.query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )?;
        checks += sql.matches("CHECK (").count();
        text.push_str(&sql);
    }
    assert_eq!(rows().len(), 36, "a row of the list is badly written");
    let mut says: Vec<&str> = rows().iter().map(|row| row.says).collect();
    says.sort_unstable();
    says.dedup();
    assert_eq!(checks, 35);
    assert_eq!(says.len(), 35, "{says:?}");
    for check in says {
        assert!(text.contains(check), "{check} is not in the tables");
    }
    Ok(())
}

// each check refuses its statement with its own name or its own expression, and accepts the twin.
#[test]
fn each_check_refuses_its_statement_and_accepts_its_twin() -> TestResult {
    let mut complaints = Vec::new();
    for row in rows() {
        let (_temp, conn) = world_without(&row.guards)?;
        let wanted = format!("CHECK constraint failed: {}", row.says);
        match conn.execute_batch(row.bad) {
            Ok(()) => complaints.push(format!("{}: accepted: {}", row.says, row.bad)),
            Err(error) if !error.to_string().contains(&wanted) => {
                complaints.push(format!("{}: refused for another reason: {error}", row.says));
            }
            Err(_) => {}
        }
        let (_temp, conn) = world_without(&row.guards)?;
        if let Err(error) = conn.execute_batch(row.twin) {
            complaints.push(format!("{}: the twin was refused: {error}", row.says));
        }
    }
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
    Ok(())
}
