//! The body of a memory as `kioku show` paints it: the view of the memory through `memory_card`.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::render::memory_card;
use kioku_core::{DrawerChoice, Kind, NewMemory};

// a backslash followed by a t in a body is a backslash and a letter: it is shown with the backslash escaped and never
// turns into a tab, while a real tab of the body is still shown as a tab.
#[test]
fn a_backslash_and_a_t_stay_letters_and_a_tab_stays_a_tab() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    let saved = store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "Where the files are",
            body: "Path C:\\temp\nA\ttab",
            commit: None,
            origin: None,
            task: None,
            allow_alike: false,
        },
    )?;
    let card = memory_card(&store.view("ana", saved.id)?, "ana");
    assert!(card.contains("> Path C:\\\\temp\n"), "{card:?}");
    assert!(card.contains("> A\ttab\n"), "{card:?}");
    assert_eq!(card.matches('\t').count(), 1, "{card:?}");
    Ok(())
}
