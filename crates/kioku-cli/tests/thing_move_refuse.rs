//! `kioku admin thing move` refuses, and writes nothing, a drawer that cannot be named, what is personal, the same drawer, a thing that
//! is not in the drawer it leaves, what was merged, a destination where the name and the kind are taken or where a kind and no kind
//! would meet, and a name that several things answer to; each with its code and its cause.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::{Out, TestResult};
use joining::{at, listed};
use seeing::{Res, Seeing, words_of};

/// The drawers that can be named, in the order that a refusal lists them.
fn list_of(house: &Seeing) -> String {
    format!("the drawers you see: {}, app, lab, yard\n", house.home)
}

fn refuse(house: &Seeing, args: &[&str], piece: &str) -> Res<Out> {
    house.refused_with(args, 1, piece)
}

// a drawer that does not exist or is `system` is the refusal of every command of the map, for `--from` first and then for `--to`; both
// are looked at before what is personal; the list of drawers has the ones of work and never personal or system.
#[test]
fn a_drawer_that_cannot_be_named_is_refused_before_what_is_personal() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Brake Pedal", "brake pedal", "machine", "bo")?;
    house.thing("personal", "Budget", "budget", "data", "ana")?;
    let cases: [(&str, &str, &str, &str); 8] = [
        ("Brake Pedal", "app", "nowhere", "nowhere"),
        ("Brake Pedal", "nowhere", "app", "nowhere"),
        ("Brake Pedal", "app", "system", "system"),
        ("Brake Pedal", "system", "app", "system"),
        ("Budget", "personal", "nowhere", "nowhere"),
        ("Budget", "nowhere", "personal", "nowhere"),
        ("Budget", "personal", "system", "system"),
        ("Brake Pedal", "nowhere", "elsewhere", "nowhere"),
    ];
    for (name, from, to, typed) in cases {
        let out = refuse(
            &house,
            &["move", name, "--from", from, "--to", to],
            &format!("unknown drawer '{typed}': there is no drawer with that name or alias;"),
        )?;
        assert!(out.stderr.ends_with(&list_of(&house)), "{out:?}");
    }
    Ok(())
}

// what is personal never crosses, from or to; the same drawer, even by an id and an alias, has nothing to move.
#[test]
fn what_is_personal_and_the_same_drawer_are_refused() -> TestResult {
    let house = Seeing::new()?;
    house.drawer_alias("app", "workshop")?;
    house.thing("app", "Brake Pedal", "brake pedal", "machine", "bo")?;
    house.thing("personal", "Budget", "budget", "data", "ana")?;
    let text = "kioku: what is personal does not cross: drawer personal is the personal drawer and its things are never moved to or from another drawer\n";
    for (name, from, to) in [
        ("Budget", "personal", "app"),
        ("Brake Pedal", "app", "personal"),
        ("Budget", "personal", "personal"),
    ] {
        let out = house.refused(&["move", name, "--from", from, "--to", to], 1)?;
        assert_eq!(out.stderr, text);
    }
    for to in ["app", "workshop"] {
        let out = house.refused(&["move", "Brake Pedal", "--from", "app", "--to", to], 1)?;
        assert_eq!(
            out.stderr,
            "kioku: --from and --to are the same drawer (app): there is nothing to move\n"
        );
    }
    Ok(())
}

// a thing that is not in the drawer that it leaves is not found, though it is in another one, and neither is what is personal, what is of
// another kind or what is written with a drawer inside its name; the text says the drawer where it looked.
#[test]
fn a_thing_that_is_not_in_the_drawer_it_leaves_is_not_found() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Brake Pedal", "brake pedal", "machine", "bo")?;
    house.thing("yard", "Keeper", "keeper", "machine", "bo")?;
    house.thing("personal", "Budget", "budget", "data", "ana")?;
    house.thing("app", "bot", "bot", "data", "bo")?;
    let (brake_at, bot_at) = (at("Brake Pedal", "app"), at("bot", "app"));
    let said = |name: &str| (name.to_owned(), format!("no thing '{name}' in drawer app"));
    for (name, piece) in [
        "Ghost",
        "Keeper",
        "Brake Pedal:site",
        "Budget",
        brake_at.as_str(),
        bot_at.as_str(),
    ]
    .map(said)
    {
        let out = refuse(
            &house,
            &["move", &name, "--from", "app", "--to", "lab"],
            &piece,
        )?;
        assert_eq!(out.stderr, format!("kioku: {piece}\n"));
    }
    house.drawer_alias("app", "workshop")?;
    let out = refuse(
        &house,
        &["move", "Ghost", "--from", "workshop", "--to", "lab"],
        "no thing 'Ghost' in drawer app",
    )?;
    assert_eq!(
        out.stderr, "kioku: no thing 'Ghost' in drawer app\n",
        "the drawer is said by its id, not as it was written"
    );
    Ok(())
}

// what was merged is not moved, whatever its name and wherever it is: the text says which one stayed (the last of the chain), the
// merged thing of the lowest number rules when several are called the same, and the kind chooses.
#[test]
fn what_was_merged_is_not_moved_and_the_text_says_which_one_stayed() -> TestResult {
    let house = Seeing::new()?;
    let (knob, retired) = (
        house.thing("app", "Knob", "knob", "data", "bo")?,
        house.thing("app", "Retired Knob", "retired knob", "data", "bo")?,
    );
    house.merge(&retired, &knob)?;
    house.alias(&knob, "Retired Knob", "retired knob", None)?;
    let keeper = house.thing("yard", "Keeper", "keeper", "machine", "bo")?;
    let old = house.thing("yard", "Old Pedal", "old pedal", "machine", "bo")?;
    house.merge(&old, &keeper)?;
    let (x, y, z) = (
        house.thing("app", "Chain X", "chain x", "data", "bo")?,
        house.thing("app", "Chain Y", "chain y", "data", "bo")?,
        house.thing("app", "Chain Z", "chain z", "data", "bo")?,
    );
    house.merge(&x, &y)?;
    house.merge(&y, &z)?;
    let (sd, ss, wall, ceiling) = (
        house.thing("app", "Sconce", "sconce", "data", "bo")?,
        house.thing("app", "Sconce", "sconce", "site", "bo")?,
        house.thing("app", "Wall Light", "wall light", "data", "bo")?,
        house.thing("app", "Ceiling Light", "ceiling light", "site", "bo")?,
    );
    house.merge(&sd, &wall)?;
    house.merge(&ss, &ceiling)?;
    for (name, from, piece) in [
        (
            "Retired Knob",
            "app",
            "thing 'Retired Knob' was merged into 'Knob' (drawer app): it is not moved",
        ),
        (
            "Old Pedal",
            "yard",
            "thing 'Old Pedal' was merged into 'Keeper' (drawer yard): it is not moved",
        ),
        (
            "Chain X",
            "app",
            "thing 'Chain X' was merged into 'Chain Z' (drawer app): it is not moved",
        ),
        (
            "Sconce",
            "app",
            "thing 'Sconce' was merged into 'Wall Light' (drawer app): it is not moved",
        ),
        (
            "Sconce:site",
            "app",
            "thing 'Sconce' was merged into 'Ceiling Light' (drawer app): it is not moved",
        ),
    ] {
        let out = refuse(
            &house,
            &["move", name, "--from", from, "--to", "lab"],
            piece,
        )?;
        assert_eq!(out.stderr, format!("kioku: {piece}\n"));
    }
    Ok(())
}

// the destination holds the same name and kind: refused, also when it is found by an alias, and the text says to merge; when the one in
// the way was merged, the text says so and says to merge into the one that stays.
#[test]
fn a_destination_that_has_the_name_and_the_kind_is_refused() -> TestResult {
    let house = Seeing::new()?;
    house.drawer_alias("app", "workshop")?;
    house.drawer_alias("yard", "docks")?;
    let pedal = house.thing("app", "Brake Pedal", "brake pedal", "machine", "bo")?;
    house.thing("yard", "Brake Pedal", "brake pedal", "machine", "bo")?;
    let memory = house.save("bo", "app", "Pedal note")?;
    house.alias(&pedal, "Pedal", "pedal", Some(memory))?;
    house.thing("app", "Old Pedal", "old pedal", "machine", "bo")?;
    let gone = house.thing("yard", "Old Pedal", "old pedal", "machine", "bo")?;
    let keeper = house.thing("yard", "Keeper", "keeper", "machine", "bo")?;
    house.merge(&gone, &keeper)?;
    house.thing("app", "Rag", "rag", "", "bo")?;
    let rag = house.thing("yard", "Rag", "rag", "", "bo")?;
    let cloth = house.thing("yard", "Cloth", "cloth", "data", "bo")?;
    house.merge(&rag, &cloth)?;

    let text = "kioku: drawer yard already has a thing named 'Brake Pedal' with the same kind (machine): merge the two with `kioku admin thing merge`\n";
    for (name, from, to) in [
        ("Brake Pedal", "app", "yard"),
        ("Pedal", "workshop", "docks"),
        ("Brake Pedal:machine", "app", "yard"),
    ] {
        let out = house.refused(&["move", name, "--from", from, "--to", to], 1)?;
        assert_eq!(out.stderr, text);
    }
    let out = house.refused(&["move", "Old Pedal", "--from", "app", "--to", "yard"], 1)?;
    assert_eq!(
        out.stderr,
        "kioku: drawer yard already has a merged thing named 'Old Pedal' with the same kind (machine): it keeps that name; merge into the one that stays instead\n"
    );
    let out = house.refused(&["move", "Rag", "--from", "app", "--to", "yard"], 1)?;
    assert_eq!(
        out.stderr,
        "kioku: drawer yard already has a merged thing named 'Rag' with the same kind (no kind): it keeps that name; merge into the one that stays instead\n"
    );
    Ok(())
}

// a thing with a kind does not go where a live thing with no kind has its name, and one with no kind does not go where one with a kind
// has it; two things with a kind do not get in each other's way.
#[test]
fn a_kind_and_no_kind_do_not_meet_in_a_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Bolt", "bolt", "data", "bo")?;
    house.thing("yard", "Bolt", "bolt", "", "bo")?;
    house.thing("app", "Nut", "nut", "", "bo")?;
    house.thing("yard", "Nut", "nut", "site", "bo")?;
    house.thing("app", "Cog", "cog", "data", "bo")?;
    house.thing("yard", "Cog", "cog", "site", "bo")?;

    let out = refuse(
        &house,
        &["move", "Bolt", "--from", "app", "--to", "yard"],
        "without a kind",
    )?;
    assert_eq!(
        out.stderr,
        "kioku: drawer yard has a thing named 'Bolt' without a kind: one with a kind and one without cannot be told apart in a drawer; merge the two with `kioku admin thing merge`\n"
    );
    let out = refuse(
        &house,
        &["move", "Nut:site", "--from", "yard", "--to", "app"],
        "without a kind",
    )?;
    assert!(
        out.stderr
            .contains("drawer app has a thing named 'Nut' without a kind"),
        "{out:?}"
    );
    let out = refuse(
        &house,
        &["move", "Nut", "--from", "app", "--to", "yard"],
        "with a kind",
    )?;
    assert_eq!(
        out.stderr,
        "kioku: drawer yard has a thing named 'Nut' with a kind: one with a kind and one without cannot be told apart in a drawer; merge the two with `kioku admin thing merge`\n"
    );
    house.done(&["move", "Cog", "--from", "app", "--to", "yard"])?;
    Ok(())
}

// two things with one name in the drawer it leaves: the refusal says how many and in which drawer, lists each as `<name>:<kind>` (with no
// drawer: it goes in `--from`), the one with no kind beside one with a kind gets the line of the thing page and never its bare name; each
// line typed back moves that thing and only that one.
#[test]
fn a_name_that_several_things_answer_to_is_listed_with_lines_that_can_be_typed() -> TestResult {
    let house = Seeing::new()?;
    let (data, site) = (
        house.thing("app", "Desk Lamp", "desk lamp", "data", "bo")?,
        house.thing("app", "Desk Lamp", "desk lamp", "site", "bo")?,
    );
    house.thing("app", "Hex", "hex", "", "bo")?;
    house.thing("app", "Hex", "hex", "data", "bo")?;

    let out = house.refused(&["move", "desk lamp", "--from", "app", "--to", "lab"], 1)?;
    assert!(
        out.stderr.starts_with(
            "kioku: 'desk lamp' names 2 things in drawer app; say which one you mean:\n"
        ),
        "{out:?}"
    );
    assert_eq!(listed(&out), ["'Desk Lamp':data", "'Desk Lamp':site"]);
    assert!(
        !out.stderr.contains('@'),
        "the drawer goes in --from, not in the line: {out:?}"
    );

    let out = house.refused(&["move", "Hex", "--from", "app", "--to", "lab"], 1)?;
    assert!(
        out.stderr.contains("'Hex' names 2 things in drawer app"),
        "{out:?}"
    );
    assert_eq!(
        listed(&out),
        [
            "Hex (no kind, drawer app): cannot be asked for by its name while another thing of that name has a kind in this drawer",
            "Hex:data",
        ]
    );

    for (line, thing) in [("'Desk Lamp':data", &data), ("'Desk Lamp':site", &site)] {
        let words = words_of(line);
        let typed: Vec<&str> = words.iter().map(String::as_str).collect();
        assert_eq!(typed.len(), 1, "{line}");
        let mut args = vec!["move"];
        args.extend_from_slice(&typed);
        args.extend_from_slice(&["--from", "app", "--to", "lab"]);
        house.done(&args)?;
        assert_eq!(house.drawer_of(thing)?, "lab", "{line}");
    }
    assert_eq!(house.cell("SELECT count(*) FROM thing_move")?, "2");
    Ok(())
}

// what is badly written is code 2, and the name is read before any drawer is looked at; 201 letters and a control character are the
// refusals of the reader of names.
#[test]
fn the_name_is_read_before_the_drawers_are_looked_at() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Brake Pedal", "brake pedal", "machine", "bo")?;
    let long = "a".repeat(201);
    for (name, from, to, piece) in [
        (
            "Brake Pedal:wrong",
            "nowhere",
            "app",
            "'wrong' is not a kind of thing; the kinds are: ",
        ),
        ("Desk Lamp:wrong", "app", "lab", "is not a kind of thing"),
        ("Desk Lamp:", "app", "lab", "a kind is missing after ':'"),
        ("", "app", "lab", "needs a name"),
        (long.as_str(), "app", "lab", "has at most 200 letters"),
        ("Brake\nPedal", "nowhere", "system", "Brake\\nPedal"),
        (
            "\"\"",
            "nowhere",
            "app",
            "needs something besides quotes and spaces",
        ),
    ] {
        house.refused_with(&["move", name, "--from", from, "--to", to], 2, piece)?;
    }
    Ok(())
}
