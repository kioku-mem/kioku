//! `kioku thing` when several things answer to a name: the refusal counts them, says in which drawer they are, and lists a line for
//! each that can be typed as it is, from any folder, and shows that thing. When they differ in kind it asks for the kind; when they
//! have the same kind it does not.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, head, typed_lines, words_of};

// two things of one name and different kinds in a drawer ask for the kind, count themselves, name the drawer and list one line for each,
// and not the thing of `home` that is further away.
#[test]
fn two_kinds_in_one_drawer_ask_for_the_kind() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Oficina", "oficina", "program", "bo")?;
    house.thing("app", "Oficina", "oficina", "site", "bo")?;
    house.thing(&house.home, "Oficina", "oficina", "machine", "pat")?;
    let out = house.refuses("bo", "app", &["oficina"], 1)?;
    assert!(out.stderr.contains("2 things"), "{out:?}");
    assert!(out.stderr.contains("in drawer app"), "{out:?}");
    assert!(out.stderr.contains("with its kind"), "{out:?}");
    assert!(
        out.stderr.contains("Oficina:program") && out.stderr.contains("Oficina:site"),
        "{out:?}"
    );
    assert!(!out.stderr.contains("machine"), "{out:?}");
    assert_eq!(typed_lines(&out).len(), 2, "{out:?}");
    let heads = house.ask_each("bo", "app", &out)?;
    assert_eq!(
        heads,
        vec![
            "thing Oficina | program | drawer app",
            "thing Oficina | site | drawer app"
        ]
    );
    Ok(())
}

// with the kind the thing that is meant is shown; a kind that the drawer does not have goes on to `home`.
#[test]
fn with_the_kind_the_thing_is_shown_and_a_missing_kind_goes_to_home() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Oficina", "oficina", "program", "bo")?;
    house.thing("app", "Oficina", "oficina", "site", "bo")?;
    house.thing(&house.home, "Oficina", "oficina", "machine", "pat")?;
    let site = house.shows("bo", "app", &["oficina:site"])?;
    assert_eq!(head(&site), "thing Oficina | site | drawer app");
    let program = house.shows("bo", "app", &["OFICINA:program"])?;
    assert_eq!(head(&program), "thing Oficina | program | drawer app");
    let machine = house.shows("bo", "app", &["oficina:machine"])?;
    assert_eq!(
        head(&machine),
        format!("thing Oficina | machine | drawer {}", house.home)
    );
    Ok(())
}

// a name with spaces is listed as one word of a terminal, with its kind inside the quotes.
#[test]
fn a_name_with_spaces_is_listed_as_one_word() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Front Desk", "front desk", "machine", "bo")?;
    house.thing("app", "Front Desk", "front desk", "person", "bo")?;
    let out = house.refuses("bo", "app", &["front desk"], 1)?;
    assert!(
        out.stderr.contains("  kioku thing 'Front Desk:machine'\n"),
        "{out:?}"
    );
    assert!(
        out.stderr.contains("  kioku thing 'Front Desk:person'\n"),
        "{out:?}"
    );
    let heads = house.ask_each("bo", "app", &out)?;
    assert_eq!(heads.len(), 2);
    Ok(())
}

// a name with a single quote is quoted so that a terminal reads it as one word.
#[test]
fn a_single_quote_in_the_name_is_quoted() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Ana''s Box", "ana''s box", "machine", "bo")?;
    house.thing("app", "Ana''s Box", "ana''s box", "data", "bo")?;
    let out = house.refuses("bo", "app", &["ana's box"], 1)?;
    assert!(out.stderr.contains("Ana"), "{out:?}");
    assert!(out.stderr.contains("'\\''"), "{out:?}");
    let heads = house.ask_each("bo", "app", &out)?;
    assert_eq!(
        heads,
        vec![
            "thing Ana's Box | machine | drawer app",
            "thing Ana's Box | data | drawer app"
        ]
    );
    Ok(())
}

// a thing without a kind and another with a kind that share the name and the drawer: the kind is asked for and the one that has it is
// listed to type; the one without has no form that can be typed and is listed apart, with the drawer.
#[test]
fn a_thing_without_a_kind_beside_one_with_a_kind_has_no_form_to_type() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Latch", "latch", "", "bo")?;
    house.thing("app", "Latch", "latch", "data", "bo")?;
    let out = house.refuses("bo", "app", &["latch"], 1)?;
    assert!(out.stderr.contains("with its kind"), "{out:?}");
    assert!(out.stderr.contains("Latch:data"), "{out:?}");
    assert!(
        out.stderr
            .lines()
            .any(|l| l.starts_with("  Latch (no kind, drawer app): ")),
        "{out:?}"
    );
    assert_eq!(typed_lines(&out).len(), 1, "{out:?}");
    let heads = house.ask_each("bo", "app", &out)?;
    assert_eq!(heads, vec!["thing Latch | data | drawer app"]);
    let kind = house.shows("bo", "app", &["latch:data"])?;
    assert_eq!(head(&kind), "thing Latch | data | drawer app");
    Ok(())
}

// with `--all` one thing without a kind in a drawer and another with a kind in another are both typed, each with its drawer.
#[test]
fn with_all_each_line_carries_its_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Hasp", "hasp", "", "bo")?;
    house.thing("yard", "Hasp", "hasp", "data", "bo")?;
    let out = house.refuses("bo", "app", &["hasp", "--all"], 1)?;
    assert!(
        out.stderr
            .contains("every drawer except personal and system"),
        "{out:?}"
    );
    assert!(out.stderr.contains("Hasp:data"), "{out:?}");
    assert!(out.stderr.contains("--drawer yard"), "{out:?}");
    assert!(out.stderr.contains("--drawer app"), "{out:?}");
    assert_eq!(typed_lines(&out).len(), 2, "{out:?}");
    let heads = house.ask_each("bo", "outside", &out)?;
    assert_eq!(heads.len(), 2);
    Ok(())
}

// with `--drawer` the lines carry the drawer too, and can be typed from any folder, also for the personal drawer.
#[test]
fn with_drawer_the_lines_carry_the_drawer_and_work_from_any_folder() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Depot", "depot", "program", "bo")?;
    house.thing("yard", "Depot", "depot", "site", "bo")?;
    let out = house.refuses("bo", "app", &["depot", "--drawer", "yard"], 1)?;
    for word in ["Depot:program", "Depot:site", "--drawer yard"] {
        assert!(out.stderr.contains(word), "{out:?}");
    }
    assert_eq!(house.ask_each("bo", "app", &out)?.len(), 2);
    let from_outside = house.refuses("bo", "outside", &["depot", "--drawer", "yard"], 1)?;
    assert_eq!(house.ask_each("bo", "outside", &from_outside)?.len(), 2);
    house.thing("personal", "Folio", "folio", "paper", "ana")?;
    house.thing("personal", "Folio", "folio", "data", "ana")?;
    let personal = house.refuses("ana", "outside", &["folio", "--drawer", "personal"], 1)?;
    for word in ["Folio:paper", "Folio:data", "--drawer personal"] {
        assert!(personal.stderr.contains(word), "{personal:?}");
    }
    assert_eq!(house.ask_each("ana", "outside", &personal)?.len(), 2);
    Ok(())
}

// the same name and the same kind in two drawers is not told apart by the kind: the refusal does not ask for it and lists each with
// its drawer.
#[test]
fn the_same_kind_in_two_drawers_does_not_ask_for_the_kind() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Hoist", "hoist", "machine", "bo")?;
    house.thing("lab", "Hoist", "hoist", "machine", "bo")?;
    let out = house.refuses("bo", "app", &["hoist", "--all"], 1)?;
    assert!(!out.stderr.contains("kind"), "{out:?}");
    assert!(out.stderr.contains("2 things"), "{out:?}");
    assert!(out.stderr.contains("--drawer yard"), "{out:?}");
    assert!(out.stderr.contains("--drawer lab"), "{out:?}");
    let heads = house.ask_each("bo", "app", &out)?;
    assert_eq!(
        heads,
        vec![
            "thing Hoist | machine | drawer lab",
            "thing Hoist | machine | drawer yard"
        ]
    );
    Ok(())
}

// an alias that two things of the same kind have does not ask for the kind: each is listed by its own name.
#[test]
fn an_alias_of_two_things_of_the_same_kind_lists_their_names() -> TestResult {
    let house = Seeing::new()?;
    let press = house.thing("app", "Die Press", "die press", "program", "bo")?;
    let shop = house.thing("app", "Die Shop", "die shop", "program", "bo")?;
    house.alias(&press, "Sigil", "sigil", None)?;
    house.alias(&shop, "Sigil", "sigil", None)?;
    let out = house.refuses("bo", "app", &["sigil"], 1)?;
    assert!(!out.stderr.contains("kind"), "{out:?}");
    assert!(
        out.stderr.contains("Die Press") && out.stderr.contains("Die Shop"),
        "{out:?}"
    );
    assert_eq!(house.ask_each("bo", "app", &out)?.len(), 2);
    Ok(())
}

// an alias of two things of different kinds asks for the kind, with the name of each thing.
#[test]
fn an_alias_of_two_things_of_other_kinds_asks_for_the_kind() -> TestResult {
    let house = Seeing::new()?;
    let press = house.thing("app", "Press", "press", "program", "bo")?;
    let shop = house.thing("app", "Press Shop", "press shop", "site", "bo")?;
    house.alias(&press, "Stamp", "stamp", None)?;
    house.alias(&shop, "Stamp", "stamp", None)?;
    let out = house.refuses("bo", "app", &["stamp"], 1)?;
    assert!(out.stderr.contains("with its kind"), "{out:?}");
    assert!(out.stderr.contains("Press:program"), "{out:?}");
    assert!(out.stderr.contains("Press Shop:site"), "{out:?}");
    assert_eq!(house.ask_each("bo", "app", &out)?.len(), 2);
    let one = house.shows("bo", "app", &["press shop:site"])?;
    assert_eq!(head(&one), "thing Press Shop | site | drawer app");
    Ok(())
}

// two things of `home` ask for the kind from any drawer, and the refusal says the drawer where they are, which is `home`.
#[test]
fn two_things_of_home_say_home_from_any_drawer() -> TestResult {
    let house = Seeing::new()?;
    house.thing(&house.home, "Switch", "switch", "machine", "pat")?;
    house.thing(&house.home, "Switch", "switch", "program", "pat")?;
    let at_home = format!("in drawer {}", house.home);
    let out = house.refuses("bo", "app", &["switch"], 1)?;
    assert!(out.stderr.contains("Switch:machine"), "{out:?}");
    assert!(out.stderr.contains("Switch:program"), "{out:?}");
    assert!(out.stderr.contains(&at_home), "{out:?}");
    assert!(!out.stderr.contains("in drawer app"), "{out:?}");
    assert_eq!(house.ask_each("bo", "app", &out)?.len(), 2);
    let from_yard = house.refuses("bo", "yard", &["switch"], 1)?;
    assert_eq!(house.ask_each("bo", "yard", &from_yard)?.len(), 2);
    let from_house = house.refuses("bo", "house", &["switch"], 1)?;
    assert!(
        from_house.stderr.contains("Switch:program"),
        "{from_house:?}"
    );
    let program = house.shows("bo", "yard", &["switch:program"])?;
    assert_eq!(
        head(&program),
        format!("thing Switch | program | drawer {}", house.home)
    );
    Ok(())
}

// when the asked kind still leaves two (the same name and kind in two drawers), the refusal lists them with their drawers.
#[test]
fn a_kind_that_still_leaves_two_lists_them_with_their_drawers() -> TestResult {
    let house = Seeing::new()?;
    house.thing("yard", "Hoist", "hoist", "machine", "bo")?;
    house.thing("lab", "Hoist", "hoist", "machine", "bo")?;
    house.thing("lab", "Hoist", "hoist", "data", "bo")?;
    let out = house.refuses("bo", "app", &["hoist:machine", "--all"], 1)?;
    assert!(out.stderr.contains("2 things"), "{out:?}");
    assert!(!out.stderr.contains("data"), "{out:?}");
    assert_eq!(house.ask_each("bo", "outside", &out)?.len(), 2);
    Ok(())
}

// a name with a colon inside lists each thing with its kind, so that the colon is not read as the start of a kind, also when the
// kinds are the same and each thing is alone in its drawer; each line shows exactly the thing it was made for.
#[test]
fn a_name_with_a_colon_is_listed_with_its_kind() -> TestResult {
    let house = Seeing::new()?;
    let app = house.save("bo", "app", "App note")?;
    let yard = house.save("bo", "yard", "Yard note")?;
    house.wire("bo", app, &["--thing", "a:b:machine"])?;
    house.wire("bo", yard, &["--thing", "a:b:machine", "--here"])?;
    let out = house.refuses("bo", "app", &["a:b:machine", "--all"], 1)?;
    assert_eq!(typed_lines(&out).len(), 2, "{out:?}");
    let mut heads = house.ask_each("bo", "app", &out)?;
    heads.sort();
    assert_eq!(
        heads,
        vec![
            "thing a:b | machine | drawer app",
            "thing a:b | machine | drawer yard"
        ]
    );
    house.wire("bo", app, &["--thing", "a:site:machine"])?;
    house.wire("bo", yard, &["--thing", "a:site:machine", "--here"])?;
    house.thing("app", "a", "a", "site", "bo")?;
    let site = house.refuses("bo", "app", &["a:site:machine", "--all"], 1)?;
    let mut heads = house.ask_each("bo", "app", &site)?;
    heads.sort();
    assert_eq!(
        heads,
        vec![
            "thing a:site | machine | drawer app",
            "thing a:site | machine | drawer yard"
        ]
    );
    Ok(())
}

// a thing with no kind and a colon inside its name cannot be typed by its name, and the refusal does not give a line for it.
#[test]
fn a_name_with_a_colon_and_no_kind_has_no_line_to_type() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "p:q", "pq", "", "bo")?;
    house.thing("yard", "p:q", "pq", "", "bo")?;
    let out = house.refuses("bo", "app", &["pq", "--all"], 1)?;
    assert!(typed_lines(&out).is_empty(), "{out:?}");
    assert!(
        out.stderr
            .lines()
            .any(|line| line.starts_with("  p:q (no kind, drawer app): ")),
        "{out:?}"
    );
    Ok(())
}

// when the answer fell to `home` from the drawer of the folder, each line carries `--drawer home`: typed from the same folder it
// shows the thing of `home` and not the one of the same name in the drawer of the folder.
#[test]
fn a_fall_to_home_lists_the_drawer_of_each_thing() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Pump", "pump", "data", "bo")?;
    let pump = house.thing(&house.home, "Pump", "pump", "machine", "pat")?;
    let valve = house.thing(&house.home, "Valve", "valve", "machine", "pat")?;
    house.alias(&pump, "FlowUnit", "flowunit", None)?;
    house.alias(&valve, "FlowUnit", "flowunit", None)?;
    let out = house.refuses("bo", "app", &["flowunit"], 1)?;
    assert_eq!(typed_lines(&out).len(), 2, "{out:?}");
    let drawer = format!("--drawer {}", house.home);
    assert!(
        typed_lines(&out).iter().all(|line| line.ends_with(&drawer)),
        "{out:?}"
    );
    let mut heads = house.ask_each("bo", "app", &out)?;
    heads.sort();
    assert_eq!(
        heads,
        vec![
            format!("thing Pump | machine | drawer {}", house.home),
            format!("thing Valve | machine | drawer {}", house.home)
        ]
    );
    Ok(())
}

// a name that starts with a dash is listed after `--`, with the options before it, so that it is not read as an option.
#[test]
fn a_name_that_starts_with_a_dash_is_listed_after_two_dashes() -> TestResult {
    let house = Seeing::new()?;
    let app = house.save("bo", "app", "App note")?;
    house.wire("bo", app, &["--thing", "-flag:machine"])?;
    let number = app.to_string();
    let stopped = house
        .sandbox
        .kioku(&["wire", &number, "--thing", "-flag:program"])
        .agent("bo")
        .run()?;
    assert_eq!(stopped.code, 4, "{stopped:?}");
    house.wire("bo", app, &["--thing", "-flag:program", "--new"])?;
    let out = house.refuses("bo", "app", &["--drawer", "app", "--", "-flag"], 1)?;
    assert_eq!(typed_lines(&out).len(), 2, "{out:?}");
    let mut heads = house.ask_each("bo", "outside", &out)?;
    heads.sort();
    assert_eq!(
        heads,
        vec![
            "thing -flag | machine | drawer app",
            "thing -flag | program | drawer app"
        ]
    );
    let all = house.refuses("bo", "outside", &["--all", "--", "-flag"], 1)?;
    assert_eq!(house.ask_each("bo", "outside", &all)?.len(), 2);
    Ok(())
}

// the example that a name found in another drawer gives is typed as it is: with a name that starts with a dash it has the option
// before `--`, and it shows the thing of that drawer.
#[test]
fn the_example_of_another_drawer_works_for_a_name_with_a_dash() -> TestResult {
    let house = Seeing::new()?;
    let yard = house.save("bo", "yard", "Yard note")?;
    house.wire("bo", yard, &["--thing", "-solo:machine"])?;
    let out = house.refuses("bo", "app", &["--", "-solo"], 1)?;
    let example = out
        .stderr
        .lines()
        .find_map(|line| line.split("for example: kioku thing ").nth(1))
        .ok_or("no example in the refusal")?;
    let words = words_of(example);
    let args: Vec<&str> = words.iter().map(String::as_str).collect();
    let shown = house.shows("bo", "app", &args)?;
    assert_eq!(head(&shown), "thing -solo | machine | drawer yard");
    Ok(())
}
