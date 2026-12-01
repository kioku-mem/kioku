//! Who sees which rows of the map: a table with a row of each kind in each place and, for each, the viewers that see it and
//! the viewers that do not. The same function is the one that counts, after the filter.

use kioku_core::{
    AgentInfo, AgentKind, DrawerClass, DrawerPlace, MapRow, MapViewer, map_reach, map_reach_count,
};

const WORK: DrawerPlace = DrawerPlace {
    drawer: "work",
    class: DrawerClass::Repo,
};
const OTHER: DrawerPlace = DrawerPlace {
    drawer: "other",
    class: DrawerClass::Repo,
};
const HOME: DrawerPlace = DrawerPlace {
    drawer: "home",
    class: DrawerClass::Home,
};
const PERSONAL: DrawerPlace = DrawerPlace {
    drawer: "personal",
    class: DrawerClass::Personal,
};
const SYSTEM: DrawerPlace = DrawerPlace {
    drawer: "system",
    class: DrawerClass::System,
};

fn agent(kind: AgentKind, drawers: &[&str]) -> AgentInfo {
    AgentInfo {
        name: "ana".to_owned(),
        kind,
        personal: false,
        drawers: drawers.iter().map(|drawer| (*drawer).to_owned()).collect(),
    }
}

/// The six viewers, in the order of the columns of the table: not tied and not asking for the personal drawer, not tied and
/// asking, tied to work, tied to work and asking, tied to work and personal and asking, tied to home and work.
const VIEWERS: [&str; 6] = [
    "not tied",
    "not tied, asks personal",
    "tied to work",
    "tied to work, asks personal",
    "tied to work and personal, asks personal",
    "tied to home and work",
];

fn viewers_see(row: &MapRow<'_>) -> [bool; 6] {
    let (free, work, work_and_personal, home_and_work) = (
        agent(AgentKind::Agent, &[]),
        agent(AgentKind::Agent, &["work"]),
        agent(AgentKind::Agent, &["work", "personal"]),
        agent(AgentKind::Agent, &["home", "work"]),
    );
    [
        map_reach(&MapViewer::new(&free, false), row),
        map_reach(&MapViewer::new(&free, true), row),
        map_reach(&MapViewer::new(&work, false), row),
        map_reach(&MapViewer::new(&work, true), row),
        map_reach(&MapViewer::new(&work_and_personal, true), row),
        map_reach(&MapViewer::new(&home_and_work, false), row),
    ]
}

const T: bool = true;
const F: bool = false;

fn thing(place: DrawerPlace<'_>) -> MapRow<'_> {
    MapRow::Thing { place }
}

fn alias<'a>(thing: DrawerPlace<'a>, memory: Option<DrawerPlace<'a>>) -> MapRow<'a> {
    MapRow::Alias { thing, memory }
}

fn cable<'a>(
    from: DrawerPlace<'a>,
    to: DrawerPlace<'a>,
    memory: Option<DrawerPlace<'a>>,
) -> MapRow<'a> {
    MapRow::Cable { from, to, memory }
}

fn mention<'a>(memory: DrawerPlace<'a>, thing: DrawerPlace<'a>) -> MapRow<'a> {
    MapRow::Mention { memory, thing }
}

fn table() -> Vec<(&'static str, MapRow<'static>, [bool; 6])> {
    vec![
        ("thing in a repo", thing(WORK), [T, T, T, T, T, T]),
        ("thing in another repo", thing(OTHER), [T, T, F, F, F, F]),
        ("thing in home", thing(HOME), [T, T, F, F, F, T]),
        ("personal thing", thing(PERSONAL), [F, T, F, F, T, F]),
        ("thing in the internal drawer", thing(SYSTEM), [F; 6]),
        (
            "alias from a memory of its drawer",
            alias(WORK, Some(WORK)),
            [T; 6],
        ),
        ("alias with no memory", alias(WORK, None), [T; 6]),
        (
            "alias in another repo",
            alias(OTHER, Some(OTHER)),
            [T, T, F, F, F, F],
        ),
        (
            "alias of a personal memory on a thing that is not personal",
            alias(WORK, Some(PERSONAL)),
            [F; 6],
        ),
        (
            "alias of a personal memory on a personal thing",
            alias(PERSONAL, Some(PERSONAL)),
            [F, T, F, F, T, F],
        ),
        (
            "alias of a common memory on a personal thing",
            alias(PERSONAL, Some(WORK)),
            [F, T, F, F, T, F],
        ),
        (
            "cable between two things of a repo",
            cable(WORK, WORK, Some(WORK)),
            [T; 6],
        ),
        ("cable of a paper", cable(WORK, WORK, None), [T; 6]),
        (
            "cable of a paper to a thing of another repo",
            cable(WORK, OTHER, None),
            [T, T, F, F, F, F],
        ),
        (
            "cable to a thing of another repo",
            cable(WORK, OTHER, Some(WORK)),
            [T, T, F, F, F, F],
        ),
        (
            "cable to a thing of home",
            cable(WORK, HOME, Some(WORK)),
            [T, T, F, F, F, T],
        ),
        (
            "cable of a personal memory between two things that are not personal",
            cable(WORK, WORK, Some(PERSONAL)),
            [F, T, F, F, T, F],
        ),
        (
            "cable of a personal memory from a personal thing",
            cable(PERSONAL, WORK, Some(PERSONAL)),
            [F, T, F, F, T, F],
        ),
        (
            "mention of a thing in a memory of a repo",
            mention(WORK, WORK),
            [T; 6],
        ),
        (
            "mention of a thing of another repo",
            mention(WORK, OTHER),
            [T, T, F, F, F, F],
        ),
        (
            "mention in a memory of home",
            mention(HOME, WORK),
            [T, T, F, F, F, T],
        ),
        (
            "mention in a personal memory of a personal thing",
            mention(PERSONAL, PERSONAL),
            [F, T, F, F, T, F],
        ),
        (
            "mention in a personal memory of a thing that is not personal",
            mention(PERSONAL, WORK),
            [F, T, F, F, T, F],
        ),
    ]
}

// every row of the table is seen by the viewers that the table says and by nobody else.
#[test]
fn each_row_is_seen_by_who_the_table_says_and_by_nobody_else() {
    let mut complaints = Vec::new();
    for (what, row, wanted) in table() {
        let seen = viewers_see(&row);
        for ((viewer, want), got) in VIEWERS.iter().zip(wanted).zip(seen) {
            if want != got {
                complaints.push(format!("{what}: {viewer}: wanted {want}, got {got}"));
            }
        }
    }
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
}

// a worker reads the map as an agent does, and so does the owner: the kind of the agent changes nothing.
#[test]
fn a_worker_and_the_owner_see_what_an_agent_sees() {
    for (what, row, _) in table() {
        for drawers in [&[][..], &["work"][..], &["work", "personal"][..]] {
            for asked in [false, true] {
                let agent_sees = map_reach(
                    &MapViewer::new(&agent(AgentKind::Agent, drawers), asked),
                    &row,
                );
                for kind in [AgentKind::Worker, AgentKind::Owner] {
                    let other = agent(kind, drawers);
                    assert_eq!(
                        map_reach(&MapViewer::new(&other, asked), &row),
                        agent_sees,
                        "{what}"
                    );
                }
            }
        }
    }
}

// what is counted is counted after the filter: the number is the one of the rows that the viewer sees, and the rows that it
// does not see add nothing to it.
#[test]
fn the_count_is_made_on_what_the_viewer_sees() {
    let rows: Vec<MapRow<'_>> = table().into_iter().map(|(_, row, _)| row).collect();
    let (free, work) = (
        agent(AgentKind::Agent, &[]),
        agent(AgentKind::Agent, &["work"]),
    );
    for (viewer, column) in [
        (MapViewer::new(&free, false), 0),
        (MapViewer::new(&free, true), 1),
        (MapViewer::new(&work, false), 2),
    ] {
        let wanted = table()
            .iter()
            .filter(|(_, _, seen)| seen.get(column).copied().unwrap_or(false))
            .count();
        assert_eq!(
            map_reach_count(&viewer, &rows),
            wanted,
            "{}",
            VIEWERS.get(column).copied().unwrap_or("")
        );
    }
    assert_eq!(map_reach_count(&MapViewer::new(&free, false), &[]), 0);
}

// the classes are the words that the column `class` of the table `drawer` holds, and no other word is a class.
#[test]
fn the_classes_are_the_words_of_the_column_class() {
    for (word, class) in [
        ("home", DrawerClass::Home),
        ("repo", DrawerClass::Repo),
        ("personal", DrawerClass::Personal),
        ("system", DrawerClass::System),
    ] {
        assert_eq!(DrawerClass::from_stored(word), Some(class));
    }
    for word in ["", "Home", "common", "personal "] {
        assert_eq!(DrawerClass::from_stored(word), None, "{word}");
    }
}
