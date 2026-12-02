//! The plain form of a name: the form with which two names are compared. It has no capitals, no accents, no quotes and no
//! control characters, one space between words and none at the edges; the database only checks that shape, so the
//! function has to give a form that the database accepts for every name the database accepts.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use kioku_core::{PLAIN_VERSION, plain};
use map::{TestResult, world};
use rusqlite::Connection;

/// Names and their plain form: the example of the first version, the two kinds of quotes, extra spaces, letters that
/// have no decomposition, and the forms that a compatibility decomposition changes.
const EXAMPLES: [(&str, &str); 36] = [
    (
        "  \u{d3}f\u{ed}c\u{ed}na   \u{ab}Nimbus\u{bb}  \u{f1}u ",
        "oficina nimbus nu",
    ),
    ("Orion", "orion"),
    ("ORION sl", "orion sl"),
    ("\"Orion\"", "orion"),
    ("say \"Orion\" twice", "say orion twice"),
    ("\u{ab}Orion\u{bb}", "orion"),
    ("\u{201c}Orion\u{201d} \u{201c}SL\u{201d}", "orion sl"),
    ("a\tb\n\nc\r\nd", "a b c d"),
    ("a\u{1}b\u{7f}c\u{85}d", "a b c d"),
    ("\u{a0}a\u{2003}b\u{3000}", "a b"),
    ("", ""),
    ("   ", ""),
    ("\u{ab}\u{bb}\"\"", ""),
    ("Caf\u{e9} Cr\u{e8}me Br\u{fb}l\u{e9}e", "cafe creme brulee"),
    (
        "\u{c1}\u{c0}\u{c2}\u{c4}\u{c3}\u{c9}\u{c8}\u{ca}\u{cb}",
        "aaaaaeeee",
    ),
    (
        "\u{cd}\u{cc}\u{ce}\u{cf}\u{d3}\u{d2}\u{d4}\u{d6}\u{d5}",
        "iiiiooooo",
    ),
    ("\u{da}\u{d9}\u{db}\u{dc}\u{d1}\u{c7}", "uuuunc"),
    ("e\u{301}", "e"),
    ("A\u{30a}ngstro\u{308}m", "angstrom"),
    ("\u{130}stanbul", "istanbul"),
    ("\u{f8}re", "\u{f8}re"),
    ("Stra\u{df}e", "stra\u{df}e"),
    ("\u{c6}ther \u{152}uvre", "\u{e6}ther \u{153}uvre"),
    (
        "\u{141}\u{f3}d\u{17a} \u{110}ur\u{111}evac",
        "\u{142}odz \u{111}ur\u{111}evac",
    ),
    ("o\u{ef}l \u{1e9e}", "oil \u{df}"),
    ("\u{fb01}sh \u{fb03}", "fish ffi"),
    ("\u{ff21}\u{ff22}\u{ff23} \u{ff11}\u{ff12}", "abc 12"),
    ("m\u{b2} \u{2460}", "m2 1"),
    ("\u{210c}\u{2162}", "hiii"),
    ("\u{1d400}\u{1d41a}", "aa"),
    (
        "\u{3b1}\u{3ac} \u{43a}\u{439}",
        "\u{3b1}\u{3b1} \u{43a}\u{438}",
    ),
    ("\u{2026}", "..."),
    ("a\u{ff02}b", "a b"),
    ("\u{c5}ngstr\u{f6}m \u{d8}re", "angstrom \u{f8}re"),
    ("na\u{ef}ve", "naive"),
    ("  Alpha   BETA  gamma  ", "alpha beta gamma"),
];

fn long(length: usize) -> String {
    "a".repeat(length)
}

// the plain form of each example is the one written, and the plain form of a plain form is itself.
#[test]
fn the_plain_form_of_a_name_has_no_capitals_accents_quotes_or_extra_spaces() {
    for (name, wanted) in EXAMPLES {
        assert_eq!(plain(name), wanted, "{name:?}");
        assert_eq!(
            plain(wanted),
            wanted,
            "the plain form of {wanted:?} is not itself"
        );
    }
}

// two names that differ only in capitals, accents, quotes or spaces have the same plain form, and two that differ in a
// letter do not.
#[test]
fn names_that_differ_only_in_capitals_accents_quotes_or_spaces_are_the_same_name() {
    let same = [
        ("Front Gate", "  front   GATE "),
        ("Cr\u{e8}me", "creme"),
        ("Cr\u{e8}me", "Cre\u{300}me"),
        ("\u{ab}Orion\u{bb} SL", "orion sl"),
        ("\"Orion\" SL", "\u{201c}ORION\u{201d} sl"),
        ("Orion\tSL", "Orion SL"),
    ];
    for (one, other) in same {
        assert_eq!(plain(one), plain(other), "{one:?} and {other:?}");
    }
    let different = [
        ("Orion", "Orions"),
        ("Orion SL", "OrionSL"),
        ("Cr\u{e8}me", "Cr\u{e9}pe"),
    ];
    for (one, other) in different {
        assert_ne!(plain(one), plain(other), "{one:?} and {other:?}");
    }
}

// the limit of the plain form is the limit of the name: a name of 200 letters has a plain form of 200 and a name of 201
// has one of 201, which the database refuses by the name first; the function does not cut a name.
#[test]
fn a_plain_form_is_not_cut_at_the_limit_of_the_database() {
    assert_eq!(plain(&long(200)).chars().count(), 200);
    assert_eq!(plain(&long(201)).chars().count(), 201);
    assert_eq!(plain(&long(200).to_uppercase()), long(200));
}

/// The text of the check of the plain form of the alias, with its parentheses, as the table of the database has it.
fn check_of_the_plain_form(conn: &Connection) -> Result<String, Box<dyn std::error::Error>> {
    let sql: String = conn.query_row(
        "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = 'thing_alias'",
        [],
        |row| row.get(0),
    )?;
    let marker = "thing_alias_plain_has_a_form CHECK ";
    let from = sql
        .find(marker)
        .ok_or("the check of the plain form of an alias is not in its table")?
        .saturating_add(marker.len());
    let rest = sql.get(from..).ok_or("the text of the table is cut")?;
    let mut depth = 0_usize;
    let mut end = rest.len();
    for (offset, letter) in rest.char_indices() {
        match letter {
            '(' => depth = depth.saturating_add(1),
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end = offset.saturating_add(1);
                    break;
                }
            }
            _ => {}
        }
    }
    Ok(rest.get(..end).ok_or("the check is cut")?.to_owned())
}

/// A table with the check of the plain form of the alias exactly as the database has it, to try forms one by one.
fn probe() -> Result<(house::Temp, Connection), Box<dyn std::error::Error>> {
    let (temp, conn) = world()?;
    let check = check_of_the_plain_form(&conn)?;
    conn.execute_batch(&format!(
        "CREATE TEMP TABLE probe (plain TEXT NOT NULL CHECK {check})"
    ))?;
    Ok((temp, conn))
}

// the plain form of every example that has one is accepted by the check of the database and by the real tables.
#[test]
fn the_plain_form_of_a_name_goes_into_the_tables_of_the_database() -> TestResult {
    let (_temp, conn) = probe()?;
    let mut forms: Vec<String> = EXAMPLES
        .iter()
        .map(|(name, _)| plain(name))
        .filter(|form| !form.is_empty())
        .collect();
    forms.push(plain(&long(200)));
    forms.sort();
    forms.dedup();
    for (number, form) in forms.iter().enumerate() {
        conn.execute("INSERT INTO probe (plain) VALUES (?1)", [form])?;
        conn.execute(
            "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', ?1, ?2, NULL, 'ana')",
            (format!("Name {number}"), form),
        )?;
        conn.execute(
            "INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES (1, ?1, ?2, NULL, 'pat')",
            (format!("Alias {number}"), form),
        )?;
    }
    Ok(())
}

// no letter of the blocks that have a decomposition comes out of the function in a form that the check refuses.
#[test]
fn no_character_of_the_blocks_with_decompositions_comes_out_refused() -> TestResult {
    let (_temp, conn) = probe()?;
    let blocks = [
        0x0..=0x24f_u32,
        0x370..=0x4ff,
        0x1e00..=0x1fff,
        0x2000..=0x2bff,
        0x3000..=0x30ff,
        0xfb00..=0xfb06,
        0xfe30..=0xfe6f,
        0xff00..=0xffef,
        0x1d400..=0x1d7ff,
    ];
    let mut tried = 0_usize;
    let mut refused = Vec::new();
    for code in blocks.into_iter().flatten() {
        let Some(letter) = char::from_u32(code) else {
            continue;
        };
        let form = plain(&format!("a{letter}b"));
        tried = tried.saturating_add(1);
        if conn
            .execute("INSERT INTO probe (plain) VALUES (?1)", [&form])
            .is_err()
        {
            refused.push(format!("U+{code:04X}"));
        }
    }
    assert_eq!(tried, 6167, "the blocks hold 6167 characters");
    assert!(refused.is_empty(), "{}", refused.join(" "));
    Ok(())
}

// the letters that the check lists are all taken off by the function, in both cases.
#[test]
fn every_letter_that_the_check_refuses_is_taken_off() {
    for letter in "\u{c1}\u{c0}\u{c2}\u{c4}\u{c3}\u{c9}\u{c8}\u{ca}\u{cb}\u{cd}\u{cc}\u{ce}\u{cf}\u{d3}\u{d2}\u{d4}\u{d6}\u{d5}\u{da}\u{d9}\u{db}\u{dc}\u{d1}\u{c7}\u{e1}\u{e0}\u{e2}\u{e4}\u{e3}\u{e9}\u{e8}\u{ea}\u{eb}\u{ed}\u{ec}\u{ee}\u{ef}\u{f3}\u{f2}\u{f4}\u{f6}\u{f5}\u{fa}\u{f9}\u{fb}\u{fc}\u{f1}\u{e7}".chars() {
        let form = plain(&letter.to_string());
        assert_eq!(form.len(), 1, "U+{:04X} gives {form:?}", u32::from(letter));
        assert!(form.chars().all(|c| c.is_ascii_lowercase()), "{form:?}");
    }
}

// the marks that go with a letter, U+0300 to U+036F, are taken off from the first to the last; the characters just before and
// just after that range are not marks and stay.
#[test]
fn the_marks_from_u0300_to_u036f_are_taken_off_and_the_characters_next_to_them_stay() {
    for code in 0x300_u32..=0x36f {
        let Some(mark) = char::from_u32(code) else {
            continue;
        };
        assert_eq!(plain(&format!("a{mark}b")), "ab", "U+{code:04X}");
    }
    assert_eq!(plain("a\u{300}"), "a");
    assert_eq!(plain("a\u{36f}"), "a");
    assert_eq!(plain("a\u{2ff}b"), "a\u{2ff}b", "U+02FF is not a mark");
    assert_eq!(plain("a\u{370}b"), "a\u{371}b", "U+0370 is a letter");
}

// a plain form longer than 200 letters, which a name of 200 letters can have when a letter decomposes into several,
// is not cut: the database refuses it with the name of its check.
#[test]
fn a_plain_form_that_grows_over_the_limit_is_refused_by_the_database_and_not_cut() -> TestResult {
    let (_temp, conn) = world()?;
    let name = "\u{2026}".repeat(100);
    let form = plain(&name);
    assert_eq!(form, ".".repeat(300));
    let refused = conn
        .execute(
            "INSERT INTO thing (drawer, name, plain, kind, agent) VALUES ('work', ?1, ?2, NULL, 'ana')",
            (&name, &form),
        )
        .expect_err("a plain form of 300 letters");
    assert!(
        refused.to_string().contains("thing_plain_has_a_form"),
        "{refused}"
    );
    Ok(())
}

// the version of the rule is the one that the migration leaves in meta.
#[test]
fn the_version_of_the_rule_is_the_one_in_meta() -> TestResult {
    let (_temp, conn) = world()?;
    let stored: String = conn.query_row(
        "SELECT value FROM meta WHERE key = 'plain_version'",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(stored, PLAIN_VERSION.to_string());
    Ok(())
}
