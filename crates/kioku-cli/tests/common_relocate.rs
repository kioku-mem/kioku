//! What a common area does when a relocation meets it: a task that was relocated and still hangs from an area of
//! another drawer changes neither the drawers the area is common to nor what the area says it holds, and a relocation
//! or its return writes nothing in the marks.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, World, area, child, go, is_common, lesson, owner, owner_refused, seen, world};

/// An area of the drawer `shop`, common to every drawer under `clients`, with a task under it that has a task below
/// and a lesson each, and one lesson of the area itself. Nothing else lives in `shop`, so the task has no way out of
/// the area and a relocation takes it with its mother.
struct Setup {
    area: String,
    task: String,
    below: String,
}

fn setup(w: &World) -> Res<Setup> {
    let s = &w.sandbox;
    let roofs = area(s, Some(&w.shop), "What every roof needs", "Roofs")?;
    let task = child(s, &roofs, "Mend the tiles")?;
    let below = child(s, &task, "Buy the tiles")?;
    lesson(s, &roofs, "Slope", "A roof needs a slope.")?;
    lesson(s, &task, "Tiles", "Tiles overlap.")?;
    lesson(s, &below, "Supplier", "Buy from the yard.")?;
    owner(s, &["admin", "common", &roofs, "--folder", "clients"])?;
    Ok(Setup {
        area: roofs,
        task,
        below,
    })
}

/// The marks as the database holds them, and the list of marks as the program tells it.
fn marks(w: &World) -> Res<(String, String)> {
    let raw = w.sandbox.raw()?;
    let rows: String = raw.query_row(
        "SELECT coalesce(group_concat(id || '|' || area || '|' || coalesce(folder, '-') || '|' || coalesce(drawer, '-') || '|' || agent || '|' || at, ';'), '') FROM (SELECT * FROM common_area ORDER BY id)",
        [],
        |row| row.get(0),
    )?;
    let said = owner(&w.sandbox, &["admin", "common"])?.stdout;
    Ok((rows, said))
}

/// The line that `kioku common` gives for the area in a drawer.
fn line(w: &World, drawer: &str, id: &str) -> Res<String> {
    let out = go(
        &w.sandbox,
        Some("ana"),
        None,
        0,
        &["common", "--drawer", drawer],
    )?;
    Ok(out
        .stdout
        .lines()
        .find(|text| text.starts_with(id))
        .unwrap_or_default()
        .to_owned())
}

// the task is relocated to a drawer that is not under the folder of the mark and still hangs from the area: the area
// does not enter that drawer, and it keeps entering the drawers it entered. The same when the task goes to a drawer
// that the area already enters.
#[test]
fn a_relocated_task_that_still_hangs_from_the_area_changes_no_drawer_it_enters() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let x = setup(&w)?;
    is_common(s, "motos", &[&x.area])?;
    is_common(s, "bikes", &[&x.area])?;
    is_common(s, "old", &[])?;
    let before = marks(&w)?;
    let done = owner(s, &["admin", "relocate", &x.task, "--to", "old", "--yes"])?;
    assert!(done.stdout.starts_with("relocated"), "{done:?}");
    assert!(
        done.stdout.contains(&format!("hangs from area {}", x.area)),
        "{done:?}"
    );
    is_common(s, "motos", &[&x.area])?;
    is_common(s, "bikes", &[&x.area])?;
    is_common(s, "old", &[])?;
    is_common(s, "shop", &[])?;
    assert_eq!(marks(&w)?, before, "the marks changed");
    owner(s, &["admin", "relocate", &x.task, "--to", "motos", "--yes"])?;
    is_common(s, "motos", &[&x.area])?;
    is_common(s, "bikes", &[&x.area])?;
    is_common(s, "old", &[])?;
    assert_eq!(marks(&w)?, before, "the marks changed");
    Ok(())
}

// what the area says it holds is what lives in its drawer: a relocated task, what is below it and their lessons go with
// it, so the area does not count them, in what is common or for the one who reads from its own drawer.
#[test]
fn what_was_relocated_is_not_shown_as_the_areas() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let x = setup(&w)?;
    let whole = format!("{} | Roofs | drawer shop | memories 3", x.area);
    assert_eq!(line(&w, "motos", &x.area)?, whole);
    owner(s, &["admin", "relocate", &x.task, "--to", "old", "--yes"])?;
    let alone = format!("{} | Roofs | drawer shop | memories 1", x.area);
    assert_eq!(line(&w, "motos", &x.area)?, alone);
    assert_eq!(line(&w, "bikes", &x.area)?, alone);
    // the task lives in `old` now: the area does not enter `old` for it, and no mark says so
    let (first, ids) = seen(s, "ana", "old")?;
    assert_eq!(first, "drawer old: common areas: none");
    assert!(ids.is_empty(), "{ids:?}");
    // the lists of areas tell the same number
    let list = go(s, Some("ana"), Some(&w.shop), 0, &["list", "--areas"])?;
    assert!(list.stdout.contains("memories 1 |"), "{list:?}");
    // the way back gives the numbers back
    owner(s, &["admin", "relocate", &x.task, "--to", "shop", "--yes"])?;
    assert_eq!(line(&w, "motos", &x.area)?, whole);
    Ok(())
}

// a relocation and its return write nothing in the marks: not a row, not a field, not the list the owner reads; and the
// area itself is not relocated, with its marks as they were.
#[test]
fn a_relocation_and_its_return_touch_no_mark() -> Res<()> {
    let w = world()?;
    let s = &w.sandbox;
    let x = setup(&w)?;
    owner(s, &["admin", "common", &x.area, "--drawer", "old"])?;
    let before = marks(&w)?;
    let done = owner(s, &["admin", "relocate", &x.task, "--to", "old", "--yes"])?;
    assert!(done.stdout.contains("relocation #1"), "{done:?}");
    assert_eq!(marks(&w)?, before, "a relocation changed a mark");
    owner(s, &["admin", "relocate", "--undo", "1", "--yes"])?;
    assert_eq!(
        marks(&w)?,
        before,
        "the return of a relocation changed a mark"
    );
    owner_refused(
        s,
        1,
        &["admin", "relocate", &x.area, "--to", "old", "--yes"],
        &["area"],
    )?;
    assert_eq!(marks(&w)?, before, "a refused relocation changed a mark");
    let raw = s.raw()?;
    let at: String = raw.query_row("SELECT drawer FROM task WHERE id = ?1", [&x.below], |row| {
        row.get(0)
    })?;
    assert_eq!(at, "shop");
    Ok(())
}
