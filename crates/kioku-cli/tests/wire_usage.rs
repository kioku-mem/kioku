//! `kioku wire` badly written or with nowhere to write: the number, what is to say, the options that this order does not have
//! and a house that does not answer.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/wiring.rs"]
mod wiring;

use harness::TestResult;
use wiring::Map;

// a number that is missing or is not a number, and an order with nothing to say, are badly written and write nothing.
#[test]
fn the_number_and_the_thing_are_needed() -> TestResult {
    let map = Map::new()?;
    let before = map.fingerprint()?;
    for args in [
        vec!["wire"],
        vec!["wire", "--thing", "Kiln:machine"],
        vec!["wire", "abc", "--thing", "Kiln:machine"],
        vec!["wire", "0", "--thing", "Kiln:machine"],
        vec!["wire", "1", "2", "--thing", "Kiln:machine"],
        vec!["wire", "1"],
        vec!["wire", "1", "--here"],
        vec!["wire", "1", "--thing"],
        vec!["wire", "1", "--alias"],
    ] {
        let out = map.sandbox.kioku(&args).agent("bo").run()?;
        assert_eq!(out.code, 2, "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
    }
    assert_eq!(map.fingerprint()?, before);
    Ok(())
}

// the cables and the retirement are not in this order: they are an option that it does not know, and so is what belongs to
// other orders.
#[test]
fn the_options_of_other_pieces_do_not_exist() -> TestResult {
    let map = Map::new()?;
    let memory = map.save("bo", "app", "Kiln schedule")?;
    for option in ["--cable", "--retire"] {
        let out = map.refused("bo", memory, &["--thing", "Kiln:machine", option, "x"], 2)?;
        assert!(out.stderr.contains("unknown option"), "{option}: {out:?}");
    }
    map.refused("bo", memory, &["--thing", "Kiln:machine", "--new"], 2)?;
    map.refused(
        "bo",
        memory,
        &["--thing", "Kiln:machine", "--drawer", "app"],
        2,
    )?;
    Ok(())
}

// `save` does not have `--here`, and `--thing` is not an option of the orders that do not say things.
#[test]
fn save_has_no_here_and_other_orders_have_no_thing() -> TestResult {
    let map = Map::new()?;
    let out = map
        .sandbox
        .kioku(&[
            "save", "--drawer", "app", "--kind", "lesson", "--here", "--", "T", "B",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(out.code, 2, "{out:?}");
    let jot = map
        .sandbox
        .kioku(&[
            "jot",
            "--drawer",
            "app",
            "--thing",
            "Kiln:machine",
            "--",
            "A note",
        ])
        .agent("bo")
        .run()?;
    assert_eq!(jot.code, 2, "{jot:?}");
    Ok(())
}

// no house is code 3 and nothing is written.
#[test]
fn no_house_is_code_3() -> TestResult {
    let map = Map::new()?;
    let out = map
        .sandbox
        .kioku(&["wire", "1", "--thing", "Kiln:machine"])
        .agent("bo")
        .no_home()
        .dir(&map.sandbox.outside())
        .run()?;
    assert_eq!(out.code, 3, "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    Ok(())
}

// the name is read without the spaces at its edges, whole and by parts, as the other name of an alias is: a space before an `@`
// or a `:`, after a kind or after a drawer, does not change what the name says.
#[test]
fn a_name_is_read_without_the_spaces_at_its_edges() -> TestResult {
    let map = Map::new()?;
    let app = map.save("bo", "app", "Kiln schedule")?;
    let yard = map.save("bo", "yard", "Yard notes")?;
    map.hand_thing("app", "Pottery Kiln", "machine", "bo")?;
    let site = map.wired("bo", app, &["--thing", " @acme:site"])?;
    assert!(
        wiring::has_line(&site, "  thing @acme", &["| new", "site"]),
        "{site:?}"
    );
    let kind = map.wired("bo", app, &["--thing", "Pottery Kiln:machine "])?;
    assert!(
        wiring::has_line(&kind, "  thing Pottery Kiln", &["| used", "machine"]),
        "{kind:?}"
    );
    let drawer = map.wired(
        "bo",
        yard,
        &["--thing", &format!("Pottery Kiln{}app ", '@')],
    )?;
    assert!(
        wiring::has_line(&drawer, "  thing Pottery Kiln", &["| used", "app"]),
        "{drawer:?}"
    );
    let spread = map.wired(
        "bo",
        yard,
        &["--thing", &format!("Pottery Kiln : machine {} app", '@')],
    )?;
    assert!(
        wiring::has_line(
            &spread,
            "  thing Pottery Kiln",
            &["| used", "machine", "app"]
        ),
        "{spread:?}"
    );
    let bare = map.refused("bo", app, &["--thing", " :foo"], 1)?;
    assert!(bare.stderr.contains("needs a kind"), "{bare:?}");
    Ok(())
}
