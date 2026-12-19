//! `kioku thing` and the personal drawer: from outside of it nothing personal comes out, neither the thing, nor its alias, nor its
//! kind, nor a personal memory on a thing that is not personal, not even for who has the personal drawer and asks for it, and no
//! refusal offers it or lists it; with `--drawer personal` whoever sees it is shown what is its own.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, after_day, head, memory_line, memory_numbers};

struct Ids {
    kiln: String,
    printer: String,
    app_note: i64,
    home_note: i64,
    ledger_note: i64,
    vault_note: i64,
}

fn world() -> Result<(Seeing, Ids), Box<dyn std::error::Error>> {
    let house = Seeing::new()?;
    house.agent(
        "pia",
        &["--personal", "--drawer", "app", "--drawer", "personal"],
    )?;
    house.agent("zen", &["--personal", "--drawer", "personal"])?;
    let app_note = house.save("bo", "app", "Kiln schedule")?;
    let home_note = house.save("bo", &house.home, "House gear")?;
    let ledger_note = house.save("ana", "personal", "Private ledger")?;
    let vault_note = house.save("ana", "personal", "Vault codes")?;
    let kiln = house.thing("app", "Kiln", "kiln", "machine", "bo")?;
    let printer = house.thing(
        &house.home,
        "Shared Printer",
        "shared printer",
        "machine",
        "bo",
    )?;
    let vault = house.thing("personal", "Vault", "vault", "paper", "ana")?;
    let ledger = house.thing("personal", "Ledger", "ledger", "paper", "ana")?;
    house.thing("yard", "Ledger", "ledger", "paper", "bo")?;
    let ghost = house.thing("app", "Only Ghost", "only ghost", "machine", "bo")?;
    house.alias(&kiln, "Warm Oven", "warm oven", Some(app_note))?;
    house.alias(&printer, "Box Printer", "box printer", Some(home_note))?;
    house.alias(&vault, "Vault Alias", "vault alias", Some(vault_note))?;
    house.mention(app_note, &kiln)?;
    house.mention(ledger_note, &kiln)?;
    house.mention(home_note, &printer)?;
    house.mention(ledger_note, &printer)?;
    house.mention(vault_note, &vault)?;
    house.mention(ledger_note, &ghost)?;
    house.mention(ledger_note, &ledger)?;
    let ids = Ids {
        kiln,
        printer,
        app_note,
        home_note,
        ledger_note,
        vault_note,
    };
    Ok((house, ids))
}

// from outside of the personal drawer a thing shows its alias and its memories of outside and nothing that came from a personal memory;
// who has the personal drawer sees the same when it does not ask for it.
#[test]
fn a_personal_memory_does_not_show_on_a_thing_of_outside() -> TestResult {
    let (house, ids) = world()?;
    let bo = house.shows("bo", "app", &["Kiln"])?;
    assert_eq!(head(&bo), "thing Kiln | machine | drawer app");
    assert!(
        bo.stdout.lines().any(|l| l == "aliases: Warm Oven"),
        "{bo:?}"
    );
    assert!(bo.stdout.lines().any(|l| l == "memories (1):"), "{bo:?}");
    assert_eq!(memory_numbers(&bo), vec![ids.app_note]);
    assert!(!bo.stdout.contains("Private ledger"), "{bo:?}");
    let ana = house.shows("ana", "app", &["Kiln"])?;
    assert_eq!(ana.stdout, bo.stdout);
    let all = house.shows("bo", "app", &["Kiln", "--all"])?;
    assert_eq!(all.stdout, bo.stdout);
    Ok(())
}

// the same on a thing of `home`, with and without asking for the personal drawer, for the owner of it, an allowed
// agent, a plain agent and a worker: the personal memory neither shows nor counts, and who has no personal permission
// is refused when asking for the personal drawer.
#[test]
fn asking_for_the_personal_drawer_does_not_bring_it_to_a_thing_of_home() -> TestResult {
    let (house, ids) = world()?;
    for (who, sets) in [
        (
            "ana",
            vec![
                vec![],
                vec!["--all"],
                vec!["--drawer", "personal"],
                vec!["--drawer", "app"],
            ],
        ),
        (
            "pat",
            vec![
                vec![],
                vec!["--all"],
                vec!["--drawer", "personal"],
                vec!["--drawer", "app"],
            ],
        ),
        ("bo", vec![vec![], vec!["--all"], vec!["--drawer", "app"]]),
        ("wil", vec![vec![], vec!["--all"], vec!["--drawer", "app"]]),
    ] {
        for options in sets {
            let mut args = vec!["Shared Printer"];
            args.extend(options.iter().copied());
            let out = house.shows(who, "app", &args)?;
            assert_eq!(
                head(&out),
                format!("thing Shared Printer | machine | drawer {}", house.home),
                "{who} {options:?}"
            );
            assert!(
                out.stdout.lines().any(|l| l == "aliases: Box Printer"),
                "{who} {options:?}: {out:?}"
            );
            assert!(
                out.stdout.lines().any(|l| l == "memories (1):"),
                "{who} {options:?}: {out:?}"
            );
            let line = memory_line(&out, ids.home_note).ok_or("no line")?;
            assert_eq!(
                after_day(line).map(str::to_owned),
                Some(format!(" | drawer {} | House gear", house.home))
            );
            assert!(!out.stdout.contains("Private ledger"), "{who} {options:?}");
        }
    }
    for who in ["bo", "wil"] {
        let denied = house.refuses(who, "app", &["Shared Printer", "--drawer", "personal"], 1)?;
        assert!(
            denied.stderr.contains("personal") && !denied.all().contains("Private ledger"),
            "{who}: {denied:?}"
        );
    }
    Ok(())
}

// a personal thing is not found from outside, by its name or by its alias, and the refusal says nothing of it: not the drawer, not the
// kind; neither with `--all`, for anyone, the owner included.
#[test]
fn a_personal_thing_is_not_found_from_outside() -> TestResult {
    let (house, _) = world()?;
    for typed in ["Vault", "Vault Alias"] {
        for who in ["bo", "ana", "wil"] {
            for folder in ["app", "yard", "house"] {
                let out = house.refuses(who, folder, &[typed], 1)?;
                assert!(
                    !out.stderr.contains("personal") && !out.stderr.contains("paper"),
                    "{who} {folder} {typed}: {out:?}"
                );
            }
        }
        for who in ["bo", "ana", "pat"] {
            let out = house.refuses(who, "app", &[typed, "--all"], 1)?;
            for word in ["paper", "Vault codes", "drawer personal"] {
                assert!(!out.stderr.contains(word), "{who} {typed}: {out:?}");
            }
        }
    }
    Ok(())
}

// a name that is in the personal drawer and in another drawer: the refusal names the other and says nothing of the personal one;
// with `--all` the other is shown.
#[test]
fn the_refusal_names_the_drawer_of_outside_and_not_the_personal_one() -> TestResult {
    let (house, _) = world()?;
    for who in ["bo", "ana"] {
        let out = house.refuses(who, "app", &["Ledger"], 1)?;
        assert!(out.stderr.contains("drawer yard"), "{who}: {out:?}");
        assert!(out.stderr.contains("--drawer yard"), "{who}: {out:?}");
        assert!(!out.stderr.contains("personal"), "{who}: {out:?}");
    }
    for who in ["bo", "ana", "pat"] {
        let out = house.shows(who, "app", &["Ledger", "--all"])?;
        assert_eq!(head(&out), "thing Ledger | paper | drawer yard", "{who}");
    }
    Ok(())
}

// a thing of outside whose only mention is of a personal memory says `memories: none`, and never `memories (0):`.
#[test]
fn a_thing_whose_only_mention_is_personal_says_none() -> TestResult {
    let (house, _) = world()?;
    for who in ["bo", "ana", "pat", "wil"] {
        let out = house.shows(who, "app", &["Only Ghost"])?;
        assert!(
            out.stdout.lines().any(|l| l == "memories: none"),
            "{who}: {out:?}"
        );
        assert!(!out.stdout.contains("memories ("), "{who}: {out:?}");
        assert!(!out.stdout.contains("Private ledger"), "{who}: {out:?}");
    }
    Ok(())
}

// an agent tied to a drawer and to the personal drawer sees the personal drawer only when it asks for it, and its list of drawers
// does not carry it.
#[test]
fn an_agent_tied_to_a_drawer_and_to_the_personal_one_asks_for_it() -> TestResult {
    let (house, ids) = world()?;
    let asked = house.shows("pia", "app", &["Vault", "--drawer", "personal"])?;
    assert_eq!(head(&asked), "thing Vault | paper | drawer personal");
    for args in [vec!["Vault"], vec!["Vault", "--all"]] {
        let out = house.refuses("pia", "app", &args, 1)?;
        for word in ["personal", "paper"] {
            assert!(!out.stderr.contains(word), "{args:?}: {out:?}");
        }
    }
    let nowhere = house.refuses("pia", "app", &["Kiln", "--drawer", "nowhere"], 1)?;
    assert!(
        nowhere.stderr.ends_with("the drawers you see: app\n"),
        "{nowhere:?}"
    );
    let kiln = house.shows("pia", "app", &["Kiln"])?;
    assert_eq!(memory_numbers(&kiln), vec![ids.app_note]);
    Ok(())
}

// an agent tied only to the personal drawer has no drawer to be offered: the list says `none` without naming the personal one.
#[test]
fn an_agent_tied_only_to_the_personal_drawer_sees_the_list_none() -> TestResult {
    let (house, _) = world()?;
    let out = house.refuses("zen", "app", &["Kiln", "--drawer", "nowhere"], 1)?;
    assert!(out.stderr.contains("unknown drawer 'nowhere'"), "{out:?}");
    assert!(
        out.stderr.ends_with("the drawers you see: none\n"),
        "{out:?}"
    );
    assert!(!out.stderr.contains("personal"), "{out:?}");
    let vault = house.shows("zen", "app", &["Vault", "--drawer", "personal"])?;
    assert_eq!(head(&vault), "thing Vault | paper | drawer personal");
    Ok(())
}

// with `--drawer personal` the owner and agents with the personal permission are shown the thing, its alias and the
// memory of its drawer; a personal memory that does not speak of it does not show; everyone else is refused.
#[test]
fn with_drawer_personal_the_thing_its_alias_and_its_memory_show() -> TestResult {
    let (house, ids) = world()?;
    for who in ["ana", "pat"] {
        let out = house.shows(who, "app", &["Vault", "--drawer", "personal"])?;
        assert_eq!(head(&out), "thing Vault | paper | drawer personal", "{who}");
        assert!(
            out.stdout.lines().any(|l| l == "aliases: Vault Alias"),
            "{who}: {out:?}"
        );
        assert!(
            out.stdout.lines().any(|l| l == "memories (1):"),
            "{who}: {out:?}"
        );
        let line = memory_line(&out, ids.vault_note).ok_or("no line")?;
        assert_eq!(
            after_day(line),
            Some(" | drawer personal | Vault codes"),
            "{who}"
        );
        assert!(!out.stdout.contains("Private ledger"), "{who}: {out:?}");
    }
    for who in ["bo", "wil"] {
        let denied = house.refuses(who, "app", &["Vault", "--drawer", "personal"], 1)?;
        assert!(
            denied.stderr.contains("personal") && !denied.all().contains("Vault codes"),
            "{who}: {denied:?}"
        );
    }
    let by_alias = house.shows("ana", "outside", &["vault alias", "--drawer", "personal"])?;
    assert_eq!(head(&by_alias), "thing Vault | paper | drawer personal");
    let ledger = house.shows("ana", "app", &["Ledger", "--drawer", "personal"])?;
    assert_eq!(head(&ledger), "thing Ledger | paper | drawer personal");
    Ok(())
}

// a thing of outside that is asked from the personal drawer is not found as if it were its own: the refusal says where it is.
#[test]
fn a_thing_of_outside_asked_from_the_personal_drawer_says_where_it_is() -> TestResult {
    let (house, _) = world()?;
    let out = house.refuses("ana", "app", &["Kiln", "--drawer", "personal"], 1)?;
    assert!(out.stderr.contains("drawer app"), "{out:?}");
    assert!(out.stderr.contains("--drawer app"), "{out:?}");
    Ok(())
}

// the list of drawers of an unknown drawer carries neither the personal one nor the internal one, also for who has the personal one.
#[test]
fn the_list_of_drawers_does_not_carry_the_personal_one() -> TestResult {
    let (house, _) = world()?;
    for who in ["bo", "ana"] {
        let out = house.refuses(who, "app", &["Kiln", "--drawer", "nowhere"], 1)?;
        assert!(out.stderr.contains("yard"), "{who}: {out:?}");
        assert!(!out.stderr.contains("personal"), "{who}: {out:?}");
        assert!(!out.stderr.contains("system"), "{who}: {out:?}");
    }
    Ok(())
}

// an agent tied to a drawer that does not hold the personal one is answered, about the personal drawer, as for a drawer that does not
// exist, and does not learn that there is one.
#[test]
fn a_tied_agent_without_the_personal_drawer_is_answered_as_for_one_that_does_not_exist()
-> TestResult {
    let (house, _) = world()?;
    let personal = house.refuses("tia", "app", &["Vault", "--drawer", "personal"], 1)?;
    assert!(
        personal.stderr.contains("unknown drawer 'personal'") && personal.stderr.contains("app"),
        "{personal:?}"
    );
    let nowhere = house.refuses("tia", "app", &["Vault", "--drawer", "nowhere"], 1)?;
    assert_eq!(
        personal.stderr.replace("personal", "X"),
        nowhere.stderr.replace("nowhere", "X")
    );
    let by_name = house.refuses("tia", "app", &["Vault"], 1)?;
    for word in ["personal", "paper"] {
        assert!(!by_name.stderr.contains(word), "{by_name:?}");
    }
    let kiln = house.shows("tia", "app", &["Kiln"])?;
    assert!(
        kiln.stdout.lines().any(|l| l == "aliases: Warm Oven"),
        "{kiln:?}"
    );
    assert!(
        kiln.stdout.lines().any(|l| l == "memories (1):"),
        "{kiln:?}"
    );
    Ok(())
}

// the database does not let a personal memory give an alias to a thing that is not personal (so there is no personal alias to show
// outside); the same row without the defect is let in.
#[test]
fn the_database_refuses_a_personal_alias_on_a_thing_of_outside() -> TestResult {
    let (house, ids) = world()?;
    let attempts = [
        (&ids.kiln, "Hidden Oven", "hidden oven"),
        (&ids.printer, "Secret Name", "secret name"),
    ];
    for (thing, alias, plain) in attempts {
        let refused = house.alias(thing, alias, plain, Some(ids.ledger_note));
        let text = refused.err().map_or_else(String::new, |e| e.to_string());
        assert!(text.contains("personal"), "{alias}: {text}");
    }
    house.alias(&ids.kiln, "Hidden Oven", "hidden oven", Some(ids.app_note))?;
    let out = house.shows("bo", "app", &["hidden oven"])?;
    assert!(
        out.stdout
            .lines()
            .any(|l| l == "aliases: Hidden Oven, Warm Oven"),
        "{out:?}"
    );
    Ok(())
}
