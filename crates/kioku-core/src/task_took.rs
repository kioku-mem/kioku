//! The note that taking a task writes on the task it parks, and how it is told from a note a person wrote. The form of
//! the text is the only mark there is, and the database does not change: a note that somebody wrote by hand in that
//! same form is the same as the one the program wrote.

/// What the note starts with. The program writes it, followed by the id of the task it took, and every reader tells the
/// note by the same text.
pub(crate) const TOOK: &str = "took ";

/// What a parked task says in the place of its note when a take parked it and nobody wrote a note on it.
pub(crate) const PARKED_BY_A_TAKE: &str = "parked by a take";

/// The note that parks a task because its holder took the task `id`.
pub(crate) fn took_note(id: &str) -> String {
    format!("{TOOK}{id}")
}

/// Whether `text` is, letter for letter, the note of a take: `took ` and the id of a task, which is a drawer (lowercase
/// letters, digits, `_` and `-`), a dash and four lowercase letters or digits.
pub(crate) fn is_took(text: &str) -> bool {
    let Some(id) = text.strip_prefix(TOOK) else {
        return false;
    };
    let Some((drawer, tail)) = id.rsplit_once('-') else {
        return false;
    };
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    !drawer.is_empty()
        && drawer.chars().all(|c| plain(c) || c == '_' || c == '-')
        && tail.len() == 4
        && tail.chars().all(plain)
}

/// The condition of a query that holds when what `column` says (a column or an expression) is the note of a take: the
/// same form as `is_took`.
pub(crate) fn took_form(column: &str) -> String {
    let from = TOOK.len().saturating_add(1);
    format!(
        "({column} GLOB '{TOOK}?*-[a-z0-9][a-z0-9][a-z0-9][a-z0-9]' AND substr({column}, {from}) NOT GLOB '*[^a-z0-9_-]*')"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    const TEXTS: [&str; 24] = [
        "took home-abcd",
        "took app-0a9z",
        "took a-b-1234",
        "took my_drawer-q1w2",
        "took --1234",
        "took -1234",
        "took home-abc",
        "took home-abcde",
        "took Home-abcd",
        "took home-ABCD",
        "took home-ab_d",
        "took home 1234",
        "took home-abcd ",
        "took home-abcd\n",
        "took home-abcd extra",
        "took ho me-abcd",
        "Took home-abcd",
        " took home-abcd",
        "took",
        "took ",
        "took home",
        "took home-",
        "I took home-abcd",
        "waiting for the planks",
    ];

    #[test]
    fn the_note_of_a_take_is_took_and_the_id_of_a_task() {
        assert_eq!(took_note("home-abcd"), "took home-abcd");
        for good in &TEXTS[..5] {
            assert!(is_took(good), "{good:?}");
        }
        for bad in &TEXTS[6..] {
            assert!(!is_took(bad), "{bad:?}");
        }
        assert!(!is_took("took -1234"));
    }

    #[test]
    fn the_form_in_a_query_and_the_form_in_the_program_are_the_same() {
        let conn = Connection::open_in_memory().expect("memory database");
        let sql = format!("SELECT {}", took_form("?1"));
        for text in TEXTS {
            let found: bool = conn
                .query_row(&sql, [text], |row| row.get(0))
                .expect("the query runs");
            assert_eq!(found, is_took(text), "{text:?}");
        }
        let none: Option<bool> = conn
            .query_row(&sql, [None::<String>], |row| row.get(0))
            .expect("the query runs");
        assert_eq!(none, None);
    }
}
