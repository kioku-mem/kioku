//! Reading what a person writes to name a thing: the lower layer that every command uses, and the upper layer that takes the
//! drawer off for the commands that write.

use kioku_core::{MAX_NAME_LETTERS, THING_KINDS, read_alias, read_name, read_ref, split_drawer};

fn usage(text: &str) -> String {
    read_name(text)
        .err()
        .map_or_else(String::new, |error| error.to_string())
}

// the text behind the last colon that is not the first letter is a kind, and it has to be one of the list.
#[test]
fn the_text_behind_the_last_colon_is_a_kind_of_the_list() {
    for entry in THING_KINDS {
        let read = read_name(&format!("Pottery Kiln:{}", entry.value));
        assert_eq!(read.ok().and_then(|name| name.kind), Some(entry.value));
    }
    let plain_one = read_name("Pottery Kiln");
    assert_eq!(plain_one.ok().and_then(|name| name.kind), None);
    let message = usage("Gadget:machin");
    assert!(message.contains("machin"), "{message}");
    for entry in THING_KINDS {
        assert!(message.contains(entry.value), "{message}");
    }
    assert_eq!(
        read_name("a:b:machine")
            .map(|name| name.name)
            .ok()
            .as_deref(),
        Some("a:b")
    );
    assert!(
        read_name("a:b").is_err(),
        "a name with a colon needs a kind of the list"
    );
    assert!(
        read_name("Machine:Machine").is_err(),
        "a kind is written as the list writes it"
    );
}

// an empty kind is not part of the name: it is badly written.
#[test]
fn an_empty_kind_is_a_usage_error_and_not_a_name_that_ends_in_a_colon() {
    let message = usage("Kiln:");
    assert!(message.contains("kind"), "{message}");
    assert!(read_name("Kiln:").is_err());
    assert!(read_ref("Kiln:@yard").is_err());
    assert_eq!(
        read_name(":machine").map(|name| name.name).ok().as_deref(),
        Some(":machine"),
        "a colon that is the first letter is a letter of the name"
    );
}

// a control character is not part of a name, and the answer shows none.
#[test]
fn a_control_character_is_refused_and_the_answer_holds_none() {
    for text in [
        "Bad\nName:machine",
        "Tab\there",
        "Bell\u{7}",
        "Nul\u{85}x",
        "a\r",
    ] {
        let message = usage(text);
        assert!(!message.is_empty(), "{text:?} was read");
        assert!(
            !message.chars().any(char::is_control),
            "the answer for {text:?} holds a control character: {message:?}"
        );
        assert!(read_ref(text).is_err(), "{text:?}");
        assert!(read_alias(&format!("{text} = Kiln")).is_err(), "{text:?}");
        assert!(
            read_alias(&format!("Kiln Two = {text}")).is_err(),
            "{text:?}"
        );
    }
}

// a name has 1 to 200 letters, and so has its plain form, which cannot be empty.
#[test]
fn a_name_and_its_plain_form_have_one_to_two_hundred_letters() {
    let long = "a".repeat(MAX_NAME_LETTERS);
    let read = read_name(&format!("{long}:machine"));
    assert_eq!(
        read.map(|name| name.name.chars().count()).ok(),
        Some(MAX_NAME_LETTERS)
    );
    let too_long = "a".repeat(MAX_NAME_LETTERS + 1);
    let message = usage(&format!("{too_long}:machine"));
    assert!(message.contains("200"), "{message}");
    assert!(
        !message.contains(&too_long),
        "the answer repeats the whole name: {message}"
    );
    for empty in ["", "   ", "\"\"", "\u{ab}\u{bb}", "\" \""] {
        assert!(read_name(empty).is_err(), "{empty:?} was read");
    }
    let message = usage("\"\":machine");
    assert!(message.contains("quotes"), "{message}");
    let wide = "\u{fb00}".repeat(MAX_NAME_LETTERS);
    let message = usage(&wide);
    assert!(message.contains("plain form"), "{message}");
    assert!(read_name(&"\u{fb00}".repeat(100)).is_ok());
}

// a name keeps its capitals and its accents, and its plain form has none; the edges are trimmed.
#[test]
fn the_name_is_kept_as_written_and_the_plain_form_is_the_one_of_the_first_version() {
    let read = read_name("  Caf\u{e9} Oven :machine");
    let (name, plain, kind) = read.map_or_default(|name| (name.name, name.plain, name.kind));
    assert_eq!(name, "Caf\u{e9} Oven");
    assert_eq!(plain, "cafe oven");
    assert_eq!(kind, Some("machine"));
}

// the upper layer takes the drawer off the end; a name that starts with an at sign is a name.
#[test]
fn the_upper_layer_takes_the_drawer_and_a_name_that_starts_with_an_at_sign_is_a_name() {
    let at = |name: &str, drawer: &str| format!("{name}@{drawer}");
    let one = read_ref(&at("Dock Crane:machine", "yard"));
    assert_eq!(
        one.map(|r| (r.thing.name, r.thing.kind, r.drawer)).ok(),
        Some((
            "Dock Crane".to_owned(),
            Some("machine"),
            Some("yard".to_owned())
        ))
    );
    let shop = read_ref("@acme.shop:site");
    assert_eq!(
        shop.map(|r| (r.thing.name, r.thing.kind, r.drawer)).ok(),
        Some(("@acme.shop".to_owned(), Some("site"), None))
    );
    assert_eq!(split_drawer(&at("x", "yard")), ("x", Some("yard")));
    assert_eq!(split_drawer("@x"), ("@x", None));
    let lower = read_name(&at("Dock Crane", "yard"));
    assert_eq!(
        lower.map(|name| name.name).ok().as_deref(),
        Some(at("Dock Crane", "yard").as_str()),
        "the lower layer does not know the drawer: for it an at sign is a letter"
    );
}

// an alias is `<other name> = <thing>`: both parts are needed and each is read as it should.
#[test]
fn an_alias_has_two_parts_and_each_one_is_read() {
    let read = read_alias("The Big Oven = Pottery Kiln:machine");
    let (alias, plain, target) =
        read.map_or_default(|spec| (spec.alias, spec.plain, spec.target.thing.kind));
    assert_eq!(alias, "The Big Oven");
    assert_eq!(plain, "the big oven");
    assert_eq!(target, Some("machine"));
    for bad in [
        "No Equals Here",
        " = Pottery Kiln",
        "Half Done = ",
        "=",
        "Kiln Two = Kiln:",
        "\"\" = Pottery Kiln",
    ] {
        assert!(read_alias(bad).is_err(), "{bad:?} was read");
    }
    let too_long = "a".repeat(MAX_NAME_LETTERS + 1);
    assert!(read_alias(&format!("{too_long} = Pottery Kiln")).is_err());
    assert!(read_alias(&format!("Long Name = {too_long}:machine")).is_err());
    let at = format!("Port Crane = Dock Crane@{}", "yard");
    assert_eq!(
        read_alias(&at).ok().and_then(|spec| spec.target.drawer),
        Some("yard".to_owned())
    );
}

// the whole text and each of its parts are read without the spaces at their edges, before the text is cut at the colon and at the
// at sign; a control character at an edge is still refused, and the letters are counted on what is left.
#[test]
fn the_text_and_its_parts_are_read_without_the_spaces_at_their_edges() {
    let site = read_name(" @acme:site").map(|name| (name.name, name.kind));
    assert_eq!(site.ok(), Some(("@acme".to_owned(), Some("site"))));
    let kind = read_name("Kiln:machine ").map(|name| (name.name, name.kind));
    assert_eq!(kind.ok(), Some(("Kiln".to_owned(), Some("machine"))));
    let spaced = read_name("Kiln : machine").map(|name| (name.name, name.kind));
    assert_eq!(spaced.ok(), Some(("Kiln".to_owned(), Some("machine"))));
    let first_colon = read_name(" :foo").map(|name| (name.name, name.kind));
    assert_eq!(first_colon.ok(), Some((":foo".to_owned(), None)));
    let with_drawer = format!("Kiln:machine{}app ", '@');
    let read =
        read_ref(&with_drawer).map(|found| (found.thing.name, found.thing.kind, found.drawer));
    assert_eq!(
        read.ok(),
        Some(("Kiln".to_owned(), Some("machine"), Some("app".to_owned())))
    );
    let leading = format!(" {}acme:site", '@');
    let at_start = read_ref(&leading).map(|found| (found.thing.name, found.drawer));
    assert_eq!(at_start.ok(), Some(("@acme".to_owned(), None)));
    let apart = format!(" Kiln : machine {} app ", '@');
    let read = read_ref(&apart).map(|found| (found.thing.name, found.thing.kind, found.drawer));
    assert_eq!(
        read.ok(),
        Some(("Kiln".to_owned(), Some("machine"), Some("app".to_owned())))
    );
    assert!(read_name("\tKiln").is_err());
    assert!(read_name("Kiln:machine\n").is_err());
    assert!(read_ref(" Kiln\t").is_err());
    let edge = format!(" {} ", "a".repeat(MAX_NAME_LETTERS));
    assert!(read_name(&edge).is_ok());
    let over = format!(" {} ", "a".repeat(MAX_NAME_LETTERS + 1));
    assert!(read_name(&over).is_err());
}
