//! What the database refuses about the common marks of an area when a writer skips the program: who marks, what is
//! marked and where, how a folder is written, and that a mark is of one thing and is never repeated or changed.
//!
//! Every refusal is checked against the message of the rule that refuses it, and each rule is dropped in a throwaway
//! house to see that its message is the one that goes away.

#[path = "support/areas.rs"]
mod areas;
#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use areas::area;
use house::Temp;
use rusqlite::Connection;
use tasks::{TestResult, abandon, ready, refused, reopen, scalar, task};

/// A house with the area `home-aaaa`, a plain task `home-bbbb`, a closed area `home-cccc` and the drawer `shop`.
fn world() -> Result<(Temp, Connection), Box<dyn std::error::Error>> {
    let (temp, conn) = ready()?;
    conn.execute_batch(
        "INSERT INTO drawer (id, name, class, path) VALUES ('shop', 'Shop', 'repo', 'shop')",
    )?;
    conn.execute_batch(&area(
        "home-aaaa",
        "Everything the next client needs",
        "Clients",
        "ana",
    ))?;
    conn.execute_batch(&task("home-bbbb", "How a client is handled", "ana"))?;
    conn.execute_batch(&area("home-cccc", "A subject that ended", "Gone", "ana"))?;
    conn.execute_batch(&abandon("home-cccc", "ana", "Settled"))?;
    Ok((temp, conn))
}

fn marks(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    scalar(conn, "SELECT count(*) FROM common_area")
}

/// One rule of the database: the statements it refuses with its message, and what it needs set up first.
struct Rule {
    trigger: &'static str,
    setup: &'static str,
    bad: &'static [&'static str],
    message: &'static str,
}

const RULES: [Rule; 8] = [
    Rule {
        trigger: "common_area_by_the_owner",
        setup: "",
        bad: &[
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'ana')",
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'wil')",
            "INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'shop', 'kai')",
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'nobody')",
        ],
        message: "only the owner marks an area as common",
    },
    Rule {
        trigger: "common_area_on_an_area",
        setup: "",
        bad: &[
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-bbbb', 'clients', 'pat')",
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-zzzz', 'clients', 'pat')",
        ],
        message: "is not an area",
    },
    Rule {
        trigger: "common_area_on_a_live_area",
        setup: "",
        bad: &[
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-cccc', 'clients', 'pat')",
        ],
        message: "is closed",
    },
    Rule {
        trigger: "common_area_not_of_a_personal_area",
        setup: "INSERT INTO task (id, drawer, title, why, created_by, area, name) VALUES ('personal-aaaa', 'personal', 'Mine', 'x', 'kai', 1, 'Mine')",
        bad: &[
            "INSERT INTO common_area (area, folder, agent) VALUES ('personal-aaaa', 'clients', 'pat')",
        ],
        message: "lives in a personal or internal drawer",
    },
    Rule {
        trigger: "common_area_known_drawer",
        setup: "",
        bad: &[
            "INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'nowhere', 'pat')",
            "INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'system', 'pat')",
        ],
        message: "unknown drawer '",
    },
    Rule {
        trigger: "common_area_not_to_personal",
        setup: "",
        bad: &[
            "INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'personal', 'pat')",
        ],
        message: "the personal drawer is never common",
    },
    Rule {
        trigger: "common_area_not_to_its_own_drawer",
        setup: "",
        bad: &["INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'home', 'pat')"],
        message: "its own drawer",
    },
    Rule {
        trigger: "common_area_not_twice",
        setup:
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'pat');
                INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'shop', 'pat')",
        bad: &[
            "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'pat')",
            "INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'shop', 'pat')",
        ],
        message: "already marked",
    },
];

// a mark of a folder and a mark of a drawer, put by the owner on a live area, are written as they come.
#[test]
fn the_owner_marks_a_live_area_with_a_folder_or_a_drawer() -> TestResult {
    let (_temp, conn) = world()?;
    conn.execute_batch(
        "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'pat');
         INSERT INTO common_area (area, drawer, agent) VALUES ('home-aaaa', 'shop', 'pat');
         INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'a/b', 'pat')",
    )?;
    assert_eq!(marks(&conn)?, "3");
    assert_eq!(
        scalar(
            &conn,
            "SELECT group_concat(coalesce(folder, '-') || '~' || coalesce(drawer, '-') || '~' || agent, ' ') FROM (SELECT * FROM common_area ORDER BY id)"
        )?,
        "clients~-~pat -~shop~pat a/b~-~pat"
    );
    Ok(())
}

// each rule refuses its statements with its own message and writes nothing; without the rule the message is gone.
#[test]
fn each_rule_refuses_with_its_own_message_and_goes_away_with_its_trigger() -> TestResult {
    for rule in &RULES {
        let (_temp, conn) = world()?;
        if !rule.setup.is_empty() {
            conn.execute_batch(rule.setup)?;
        }
        let before = marks(&conn)?;
        for sql in rule.bad {
            refused(&conn, sql, rule.message);
        }
        assert_eq!(marks(&conn)?, before, "{} wrote something", rule.trigger);
        conn.execute_batch(&format!("DROP TRIGGER {}", rule.trigger))?;
        for sql in rule.bad {
            if let Err(error) = conn.execute_batch(sql) {
                assert!(
                    !error.to_string().contains(rule.message),
                    "{} is still answered after dropping it: {error}",
                    rule.trigger
                );
            }
        }
    }
    Ok(())
}

// a folder is a clean path below the house; the database refuses the rest with the name of the rule.
#[test]
fn a_folder_is_written_clean() -> TestResult {
    let (_temp, conn) = world()?;
    for folder in [
        "",
        ".",
        "/clients",
        "clients/",
        "a//b",
        "../clients",
        "clients/..",
        "./clients",
        "a/./b",
        "a\\b",
    ] {
        refused(
            &conn,
            &format!(
                "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', '{folder}', 'pat')"
            ),
            "common_area_folder_has_a_form",
        );
    }
    assert_eq!(marks(&conn)?, "0");
    Ok(())
}

// a mark is of a folder or of a drawer: not of neither and not of both.
#[test]
fn a_mark_is_of_a_folder_or_of_a_drawer() -> TestResult {
    let (_temp, conn) = world()?;
    for sql in [
        "INSERT INTO common_area (area, agent) VALUES ('home-aaaa', 'pat')",
        "INSERT INTO common_area (area, folder, drawer, agent) VALUES ('home-aaaa', 'clients', 'shop', 'pat')",
    ] {
        refused(&conn, sql, "common_area_is_of_a_folder_or_a_drawer");
    }
    assert_eq!(marks(&conn)?, "0");
    Ok(())
}

// a mark is not changed, and it is taken away by deleting it.
#[test]
fn a_mark_is_not_changed_and_is_removed_by_deleting_it() -> TestResult {
    let (_temp, conn) = world()?;
    conn.execute_batch(
        "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'pat')",
    )?;
    refused(
        &conn,
        "UPDATE common_area SET folder = 'other'",
        "a common mark is not changed",
    );
    refused(
        &conn,
        "UPDATE common_area SET agent = 'ana'",
        "a common mark is not changed",
    );
    assert_eq!(scalar(&conn, "SELECT folder FROM common_area")?, "clients");
    conn.execute_batch("DROP TRIGGER common_area_keep")?;
    conn.execute_batch("UPDATE common_area SET folder = 'other'")?;
    assert_eq!(scalar(&conn, "SELECT folder FROM common_area")?, "other");
    conn.execute_batch("DELETE FROM common_area")?;
    assert_eq!(marks(&conn)?, "0");
    Ok(())
}

// closing an area takes nothing away: the mark stays, and the database cannot tell a closed area from a live one
// once it is marked.
#[test]
fn closing_an_area_keeps_its_mark() -> TestResult {
    let (_temp, conn) = world()?;
    conn.execute_batch(
        "INSERT INTO common_area (area, folder, agent) VALUES ('home-aaaa', 'clients', 'pat')",
    )?;
    conn.execute_batch(&abandon("home-aaaa", "ana", "No more clients"))?;
    assert_eq!(marks(&conn)?, "1");
    conn.execute_batch(&reopen("home-aaaa", "ana", "More came"))?;
    assert_eq!(marks(&conn)?, "1");
    assert_eq!(scalar(&conn, "PRAGMA integrity_check")?, "ok");
    Ok(())
}
