//! The finder of things: one call looks in a set of drawers, sees only live things, counts an alias only when the viewer may
//! know it, lets the name rule over the alias and says by which alias a thing was found.

#[path = "support/house.rs"]
mod house;
#[path = "support/map.rs"]
mod map;

use kioku_core::{FoundThing, MapViewer, Store, find_things};
use map::{TestResult, world};

const SQL: &str = "\
INSERT INTO thing_alias (thing, alias, plain, memory, agent) VALUES
    (1, 'Primary', 'primary', 1, 'ana'),
    (1, 'Outside Name', 'outside name', 4, 'ana'),
    (2, 'Shared Name', 'shared name', 1, 'ana'),
    (6, 'Shared Name', 'shared name', NULL, 'pat'),
    (1, 'Beta', 'beta', NULL, 'pat'),
    (8, 'Hush', 'hush', 2, 'kai');
UPDATE thing SET merged_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), merged_by = 'pat', merged_into = 4 WHERE id = 11;
INSERT INTO thing (id, drawer, name, plain, kind, agent) VALUES (20, 'work', 'Gate', 'gate', NULL, 'ana');
INSERT INTO thing (id, drawer, name, plain, kind, agent) VALUES (21, 'other', 'Gate', 'gate', 'machine', 'ana');
";

struct Scene {
    _temp: house::Temp,
    store: Store,
}

fn scene() -> Result<Scene, Box<dyn std::error::Error>> {
    let (temp, conn) = world()?;
    conn.execute_batch(SQL)?;
    drop(conn);
    let store = Store::open(temp.path())?;
    Ok(Scene { _temp: temp, store })
}

fn look(
    scene: &Scene,
    agent: &str,
    personal: bool,
    drawers: &[&str],
    (plain, kind): (&str, Option<&str>),
) -> Result<Vec<FoundThing>, Box<dyn std::error::Error>> {
    let info = scene.store.agent(agent)?;
    let viewer = MapViewer::new(&info, personal);
    Ok(find_things(
        scene.store.connection(),
        &viewer,
        drawers,
        plain,
        kind,
    )?)
}

fn ids(found: &[FoundThing]) -> Vec<i64> {
    found.iter().map(|thing| thing.id).collect()
}

// the finder looks in a set of drawers at once and gives what is in any of them, with the kind when one is given.
#[test]
fn a_set_of_two_drawers_is_looked_at_together_and_the_kind_narrows() -> TestResult {
    let scene = scene()?;
    let both = look(&scene, "ana", false, &["work", "other"], ("gate", None))?;
    assert_eq!(ids(&both), vec![20, 21]);
    let machine = look(
        &scene,
        "ana",
        false,
        &["work", "other"],
        ("gate", Some("machine")),
    )?;
    assert_eq!(ids(&machine), vec![21]);
    let only_work = look(&scene, "ana", false, &["work"], ("gate", None))?;
    assert_eq!(ids(&only_work), vec![20]);
    let twice = look(&scene, "ana", false, &["work", "work"], ("gate", None))?;
    assert_eq!(
        ids(&twice),
        vec![20],
        "a drawer that is given twice is looked at once"
    );
    assert!(look(&scene, "ana", false, &["home"], ("gate", None))?.is_empty());
    assert!(look(&scene, "ana", false, &["nowhere"], ("gate", None))?.is_empty());
    let found = both.first().ok_or("nothing found")?;
    assert_eq!(
        (
            found.name.as_str(),
            found.drawer.as_str(),
            found.kind.as_deref()
        ),
        ("Gate", "work", None)
    );
    Ok(())
}

// a drawer that the viewer does not see holds nothing for it; the personal one is seen only when it was asked for.
#[test]
fn a_drawer_that_the_viewer_does_not_see_holds_nothing() -> TestResult {
    let scene = scene()?;
    assert!(look(&scene, "tia", false, &["other"], ("delta", None))?.is_empty());
    assert_eq!(
        ids(&look(&scene, "ana", false, &["other"], ("delta", None))?),
        vec![6]
    );
    assert!(look(&scene, "ana", false, &["personal"], ("secret", None))?.is_empty());
    assert_eq!(
        ids(&look(&scene, "kai", true, &["personal"], ("secret", None))?),
        vec![8]
    );
    assert!(look(&scene, "tia", false, &["home"], ("nimbus", None))?.is_empty());
    Ok(())
}

// only live things count: a thing that was merged into another is not found, by its name or by an alias.
#[test]
fn a_thing_that_was_merged_is_not_found() -> TestResult {
    let scene = scene()?;
    assert!(look(&scene, "ana", false, &["work"], ("orion old", None))?.is_empty());
    assert_eq!(
        look(&scene, "ana", false, &["work"], ("orion", None))?.len(),
        2
    );
    Ok(())
}

// a thing found by an alias says which alias; one found by its name says none.
#[test]
fn a_thing_found_by_an_alias_says_which() -> TestResult {
    let scene = scene()?;
    let by_alias = look(&scene, "ana", false, &["work"], ("primary", None))?;
    assert_eq!(ids(&by_alias), vec![1]);
    assert_eq!(
        by_alias.first().and_then(|t| t.via.as_deref()),
        Some("Primary")
    );
    let by_name = look(&scene, "ana", false, &["work"], ("alpha", None))?;
    assert_eq!(by_name.first().and_then(|t| t.via.clone()), None);
    let kind = look(
        &scene,
        "ana",
        false,
        &["work"],
        ("primary", Some("company")),
    )?;
    assert!(kind.is_empty(), "the kind narrows what an alias finds too");
    Ok(())
}

// an alias that a memory of a drawer gave is known only to who sees that drawer: it does not find the thing and is not shown.
#[test]
fn an_alias_of_a_memory_in_a_drawer_that_the_viewer_does_not_see_does_not_serve() -> TestResult {
    let scene = scene()?;
    assert_eq!(
        ids(&look(
            &scene,
            "ana",
            false,
            &["work"],
            ("outside name", None)
        )?),
        vec![1]
    );
    assert!(
        look(&scene, "tia", false, &["work"], ("outside name", None))?.is_empty(),
        "the memory that gave it is in a drawer that tia does not see"
    );
    assert_eq!(
        ids(&look(&scene, "tia", false, &["work"], ("primary", None))?),
        vec![1]
    );
    Ok(())
}

// the alias that a personal memory gave to a personal thing serves for who asked for the personal drawer, and for nobody else.
#[test]
fn the_alias_of_a_personal_memory_serves_only_when_the_personal_drawer_was_asked() -> TestResult {
    let scene = scene()?;
    let asked = look(&scene, "kai", true, &["personal"], ("hush", None))?;
    assert_eq!(ids(&asked), vec![8]);
    assert!(look(&scene, "kai", false, &["personal"], ("hush", None))?.is_empty());
    assert!(look(&scene, "ana", false, &["personal"], ("hush", None))?.is_empty());
    Ok(())
}

// the name rules over the alias in the whole set: when a thing is called so, the things that only have it as an alias do not
// count, wherever they are in the set; the alias counts when no thing is called so.
#[test]
fn the_name_rules_over_the_alias_in_the_whole_set() -> TestResult {
    let scene = scene()?;
    let beta = look(&scene, "ana", false, &["work"], ("beta", None))?;
    assert_eq!(
        ids(&beta),
        vec![2],
        "Alpha has Beta as an alias and Beta is called Beta"
    );
    let two = look(
        &scene,
        "ana",
        false,
        &["work", "other"],
        ("shared name", None),
    )?;
    assert_eq!(
        ids(&two),
        vec![2, 6],
        "no thing is called so: both aliases count"
    );
    assert!(
        two.iter()
            .all(|thing| thing.via.as_deref() == Some("Shared Name"))
    );
    let named_elsewhere = look(&scene, "ana", false, &["work", "other"], ("delta", None))?;
    assert_eq!(ids(&named_elsewhere), vec![6]);
    Ok(())
}
