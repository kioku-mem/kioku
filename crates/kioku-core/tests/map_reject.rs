//! What the commands of the map answer when a drawer is not seen and when several things have the same name: a list of drawers
//! that never has the personal one or the internal one, and a list of things that names each as the caller can say it.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use kioku_core::{AgentKind, FoundThing, MapViewer, Store, several_things, unknown_drawer};
use map::{TestResult, world};

fn error_for(
    agent: &str,
    personal: bool,
    typed: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let (temp, conn) = world()?;
    drop(conn);
    let store = Store::open(temp.path())?;
    let info = store.agent(agent)?;
    let viewer = MapViewer::new(&info, personal);
    Ok(unknown_drawer(store.connection(), &viewer, typed)?.to_string())
}

// the list of drawers has the ones that the viewer sees, the house first, and never the personal drawer or the internal one.
#[test]
fn the_list_of_drawers_never_has_the_personal_one_or_the_internal_one() -> TestResult {
    for (agent, personal) in [("ana", false), ("ana", true), ("kai", true), ("pat", true)] {
        let text = error_for(agent, personal, "nowhere")?;
        assert!(text.starts_with("unknown drawer 'nowhere'"), "{text}");
        assert!(
            text.ends_with("the drawers you see: home, other, work"),
            "{text}"
        );
        assert!(
            !text.contains("personal") && !text.contains("system"),
            "{text}"
        );
    }
    Ok(())
}

// a viewer that sees no drawer that can be named is told `none`.
#[test]
fn a_viewer_that_sees_no_drawer_is_told_none() -> TestResult {
    let (temp, conn) = world()?;
    drop(conn);
    let mut store = Store::open(temp.path())?;
    store.add_agent("solo", AgentKind::Agent, true, &["personal".to_owned()])?;
    let info = store.agent("solo")?;
    let viewer = MapViewer::new(&info, true);
    let text = unknown_drawer(store.connection(), &viewer, "nowhere")?.to_string();
    assert!(text.ends_with("the drawers you see: none"), "{text}");
    assert!(!text.contains("personal"), "{text}");
    Ok(())
}

// a tied agent that asks for the alias of a drawer it does not see is told what it wrote, never the real id.
#[test]
fn a_tied_agent_is_told_what_it_wrote_for_the_alias_of_a_drawer_it_does_not_see() -> TestResult {
    let (temp, conn) = world()?;
    drop(conn);
    let mut store = Store::open(temp.path())?;
    store.add_alias("other", "yd")?;
    let info = store.agent("tia")?;
    let viewer = MapViewer::new(&info, false);
    let text = unknown_drawer(store.connection(), &viewer, "yd")?.to_string();
    assert!(text.starts_with("unknown drawer 'yd'"), "{text}");
    assert!(text.ends_with("the drawers you see: work"), "{text}");
    assert!(!text.contains("other"), "{text}");
    let same = unknown_drawer(store.connection(), &viewer, "other")?.to_string();
    let nowhere = unknown_drawer(store.connection(), &viewer, "zz")?.to_string();
    assert_eq!(same.replace("other", "<d>"), nowhere.replace("zz", "<d>"));
    Ok(())
}

fn thing(id: i64, name: &str, kind: Option<&str>, drawer: &str) -> FoundThing {
    FoundThing {
        id,
        drawer: drawer.to_owned(),
        class: kioku_core::DrawerClass::Repo,
        name: name.to_owned(),
        plain: name.to_lowercase(),
        kind: kind.map(str::to_owned),
        via: None,
    }
}

// when the kinds differ the answer asks for the kind and names each as name:kind; the drawer of the memory is not said.
#[test]
fn several_with_different_kinds_ask_for_the_kind() {
    let found = [
        thing(1, "Switch", Some("machine"), "work"),
        thing(2, "Switch", Some("program"), "home"),
    ];
    let text = several_things("switch", &found, None, Some("work")).to_string();
    assert!(text.contains("kind"), "{text}");
    assert!(
        text.contains("Switch:machine") && text.contains("Switch:program"),
        "{text}"
    );
    assert!(text.contains("home") && !text.contains("work"), "{text}");
    let always = several_things("switch", &found, None, None).to_string();
    assert!(
        always.contains("work") && always.contains("home"),
        "{always}"
    );
}

// when they have the same kind, a kind does not tell them apart: the answer does not ask for it and names each by its name.
#[test]
fn several_with_the_same_kind_do_not_ask_for_the_kind() {
    let found = [
        thing(1, "Gear Left", Some("machine"), "work"),
        thing(2, "Gear Right", Some("machine"), "work"),
    ];
    for asked in [None, Some("machine")] {
        let text = several_things("twin gear", &found, asked, Some("work")).to_string();
        assert!(!text.to_lowercase().contains("kind"), "{text}");
        assert!(
            text.contains("Gear Left:machine") && text.contains("Gear Right:machine"),
            "{text}"
        );
    }
    let asked = several_things("Gear Left", &found, Some("machine"), None).to_string();
    assert!(!asked.to_lowercase().contains("kind"), "{asked}");
}

// what the caller typed is shown without a control character.
#[test]
fn what_was_typed_is_shown_without_control_characters() {
    let found = [
        thing(1, "A", Some("machine"), "work"),
        thing(2, "A", Some("data"), "work"),
    ];
    let text = several_things("a\nb", &found, None, Some("work")).to_string();
    assert!(!text.contains('\n'), "{text:?}");
}
