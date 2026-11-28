//! The language of the house lives in the table `meta`. The database refuses a form that is not one word of lowercase
//! letters and refuses to lose the row, even for a writer that skips the program. It cannot know which languages the
//! program has, so a well-formed word it does not know is let through.
//!
//! Every refusal is checked against the message of the rule that refuses it.

#[path = "support/house.rs"]
mod house;
#[path = "support/tasks.rs"]
mod tasks;

use tasks::{TestResult, ready, refused, scalar};

const FORM: &str = "the language of the house is one word of 1 to 32 lowercase letters";
const KEPT: &str = "the language of the house cannot be removed";
const LANGUAGE: &str = "SELECT value FROM meta WHERE key = 'language'";

// a house is born without a language.
#[test]
fn a_house_is_born_with_no_language() -> TestResult {
    let (_temp, conn) = ready()?;
    assert_eq!(scalar(&conn, LANGUAGE)?, "none");
    Ok(())
}

// a form that is not one word of lowercase letters is refused when the row is changed.
#[test]
fn a_form_that_is_not_a_lowercase_word_is_refused_on_change() -> TestResult {
    let (_temp, conn) = ready()?;
    for bad in ["Spanish!", "", "a b", "Spanish", "spanish1", "span-ish"] {
        refused(
            &conn,
            &format!("UPDATE meta SET value = '{bad}' WHERE key = 'language'"),
            FORM,
        );
    }
    assert_eq!(scalar(&conn, LANGUAGE)?, "none");
    Ok(())
}

// at most 32 letters, and at least one.
#[test]
fn the_word_has_between_one_and_thirty_two_letters() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(
        &conn,
        &format!(
            "UPDATE meta SET value = '{}' WHERE key = 'language'",
            "a".repeat(33)
        ),
        FORM,
    );
    refused(
        &conn,
        "UPDATE meta SET value = '' WHERE key = 'language'",
        FORM,
    );
    for good in ["a".repeat(32), "a".to_owned()] {
        conn.execute_batch(&format!(
            "UPDATE meta SET value = '{good}' WHERE key = 'language'"
        ))?;
        assert_eq!(scalar(&conn, LANGUAGE)?, good);
    }
    Ok(())
}

// writing the row again in place of the old one is a way to change it, and the form is checked there too.
#[test]
fn a_replacing_insert_is_checked_too() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(
        &conn,
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('language', 'Spanish!')",
        FORM,
    );
    refused(
        &conn,
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('language', '')",
        FORM,
    );
    refused(
        &conn,
        &format!(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('language', '{}')",
            "a".repeat(33)
        ),
        FORM,
    );
    refused(
        &conn,
        "INSERT INTO meta (key, value) VALUES ('language', 'a b') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        FORM,
    );
    assert_eq!(scalar(&conn, LANGUAGE)?, "none");
    conn.execute_batch("INSERT OR REPLACE INTO meta (key, value) VALUES ('language', 'english')")?;
    assert_eq!(scalar(&conn, LANGUAGE)?, "english");
    Ok(())
}

// the two languages of the program, and a word the program does not know, are only words for the database.
#[test]
fn a_well_formed_word_is_let_through_by_hand() -> TestResult {
    let (_temp, conn) = ready()?;
    for good in ["spanish", "english", "none", "klingon"] {
        conn.execute_batch(&format!(
            "UPDATE meta SET value = '{good}' WHERE key = 'language'"
        ))?;
        assert_eq!(scalar(&conn, LANGUAGE)?, good);
    }
    Ok(())
}

// the row cannot be deleted, and its key cannot be renamed, which would lose it as well.
#[test]
fn the_row_cannot_be_deleted_or_renamed() -> TestResult {
    let (_temp, conn) = ready()?;
    refused(&conn, "DELETE FROM meta WHERE key = 'language'", KEPT);
    refused(&conn, "DELETE FROM meta", KEPT);
    refused(
        &conn,
        "UPDATE meta SET key = 'moved' WHERE key = 'language'",
        KEPT,
    );
    assert_eq!(scalar(&conn, LANGUAGE)?, "none");
    // writing its own key again is no loss
    conn.execute_batch("UPDATE meta SET key = 'language' WHERE key = 'language'")?;
    assert_eq!(scalar(&conn, LANGUAGE)?, "none");
    Ok(())
}

// the rules are about the language only: the other settings of the house are as free as they were.
#[test]
fn the_other_settings_are_left_alone() -> TestResult {
    let (_temp, conn) = ready()?;
    conn.execute_batch("UPDATE meta SET value = 'Loose Value' WHERE key = 'search_tokenizer'")?;
    conn.execute_batch("INSERT INTO meta (key, value) VALUES ('Other Key', '')")?;
    conn.execute_batch("UPDATE meta SET key = 'Moved Key' WHERE key = 'Other Key'")?;
    conn.execute_batch("DELETE FROM meta WHERE key = 'Moved Key'")?;
    assert_eq!(
        scalar(
            &conn,
            "SELECT value FROM meta WHERE key = 'search_tokenizer'"
        )?,
        "Loose Value"
    );
    Ok(())
}
