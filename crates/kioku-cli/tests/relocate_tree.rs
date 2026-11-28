//! Relocating a tree of tasks to another drawer: a dry run by default, with `--yes` the tree goes with its memories and
//! its jots and no id changes, what is not of the tree stays, and the relocation is written down.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/relocation.rs"]
mod relocation;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult, numbers};
use placing::open_in;
use relocation::{as_agent, house, owner, owner_says, photo, text};
use tasks::{open_child, said};

/// The tasks of the scene: `r` is the tree that is relocated.
struct Scene {
    r: String,
    c1: String,
    g: String,
    c2: String,
    c3: String,
    s: String,
    tm: String,
    gp: String,
}

/// A search orders by how well it matches; these tests say which memories come, not in which order.
fn sorted(mut found: Vec<i64>) -> Vec<i64> {
    found.sort_unstable();
    found
}

fn memory(sandbox: &Sandbox, title: &str) -> Result<i64, Box<dyn std::error::Error>> {
    Ok(text(
        sandbox,
        &format!("SELECT id FROM memory WHERE title = '{title}'"),
    )?
    .parse()?)
}

/// The tree r (with c1 > g, a closed c2 and c3), the single task s, tm of another drawer that hangs from r by a move
/// with gp hanging from it, memories in r, g, s and gp, a loose memory linked to r, and jots in c1 and s.
fn scene() -> Result<(Sandbox, Scene), Box<dyn std::error::Error>> {
    let sandbox = house()?;
    let r = open_in(&sandbox, "ana", "app", "Build the shed")?;
    let c1 = open_child(&sandbox, "ana", &r, "Pour the base")?;
    let g = open_child(&sandbox, "ana", &c1, "Mix the cement")?;
    let c2 = open_child(&sandbox, "ana", &r, "Draw the plan")?;
    let c3 = open_child(&sandbox, "ana", &r, "Fit the door")?;
    let s = open_in(&sandbox, "ana", "app", "Sweep the yard")?;
    let tm = open_in(&sandbox, "ana", "tres", "Order the timber")?;
    let gp = open_in(&sandbox, "ana", "app", "Stack the planks")?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &c2, "--abandoned", "--reason", "No plan needed"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &tm,
            "--to",
            &r,
            "--reason",
            "The timber is part of the shed",
        ],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &gp,
            "--to",
            &tm,
            "--reason",
            "Stacking follows the order",
        ],
    )?;
    let scene = Scene {
        r,
        c1,
        g,
        c2,
        c3,
        s,
        tm,
        gp,
    };
    fill(&sandbox, &scene)?;
    Ok((sandbox, scene))
}

/// The memories and the jots of the scene.
fn fill(sandbox: &Sandbox, t: &Scene) -> TestResult {
    let (r, c1, g, s, gp) = (&t.r, &t.c1, &t.g, &t.s, &t.gp);
    saved(sandbox, r, "Shed footing", "footing quartz")?;
    saved(sandbox, g, "Cement mix", "cement quartz")?;
    saved(sandbox, s, "Yard broom", "broom quartz")?;
    saved(sandbox, gp, "Plank stack", "plank quartz")?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "save",
            "--drawer",
            "app",
            "--kind",
            "lesson",
            "--",
            "Loose shed note",
            "Nothing else",
        ],
    )?;
    let (loose, footing) = (
        memory(sandbox, "Loose shed note")?,
        memory(sandbox, "Shed footing")?,
    );
    said(
        sandbox,
        "ana",
        0,
        &["link", &loose.to_string(), &footing.to_string()],
    )?;
    said(sandbox, "ana", 0, &["jot", "--task", c1, "Mind the level"])?;
    said(sandbox, "ana", 0, &["jot", "--task", s, "The broom is old"])?;
    said(
        sandbox,
        "ana",
        0,
        &["jot", "--drawer", "app", "A loose jot"],
    )?;
    Ok(())
}

/// Saves a lesson in a task as `ana`.
fn saved(sandbox: &Sandbox, task: &str, title: &str, body: &str) -> TestResult {
    said(
        sandbox,
        "ana",
        0,
        &[
            "save", "--task", task, "--kind", "lesson", "--", title, body,
        ],
    )?;
    Ok(())
}

fn drawer_of(sandbox: &Sandbox, id: &str) -> Result<String, Box<dyn std::error::Error>> {
    text(
        sandbox,
        &format!("SELECT drawer FROM task WHERE id = '{id}'"),
    )
}

// without --yes the answer says what would happen, names each task of another drawer that hangs from the tree and
// stays, does not name what hangs from that one, and writes nothing.
#[test]
fn a_dry_run_says_what_would_happen_and_writes_nothing() -> TestResult {
    let (sandbox, t) = scene()?;
    let relocated = owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.c3, "--to", "tr", "--yes"],
    )?;
    assert_eq!(
        relocated.stdout,
        format!(
            "relocated {} | from app to tres | tasks 1 | memories 0 | jots 0 | relocation #1\n",
            t.c3
        )
    );
    let before = photo(&sandbox)?;
    let out = owner_says(&sandbox, 0, &["admin", "relocate", &t.r, "--to", "dos"])?;
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some(
            format!(
                "would relocate {} | from app to dos | tasks 4 | memories 2 | jots 1",
                t.r
            )
            .as_str()
        )
    );
    assert!(
        lines.contains(&format!("stays {} | drawer tres", t.c3).as_str()),
        "{out:?}"
    );
    assert!(
        lines.contains(&format!("stays {} | drawer tres", t.tm).as_str()),
        "{out:?}"
    );
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("stays "))
            .count(),
        2,
        "{out:?}"
    );
    assert!(
        !out.stdout.contains(&t.gp),
        "what hangs from a task that stays is not named: {out:?}"
    );
    assert!(out.stdout.contains("--yes"), "{out:?}");
    let alone = owner_says(&sandbox, 0, &["admin", "relocate", &t.s, "--to", "tres"])?;
    assert!(
        alone.stdout.starts_with(&format!(
            "would relocate {} | from app to tres | tasks 1 | memories 1 | jots 1\n",
            t.s
        )),
        "{alone:?}"
    );
    assert_eq!(photo(&sandbox)?, before);
    assert_eq!(drawer_of(&sandbox, &t.r)?, "app");
    Ok(())
}

// with --yes the tree goes with its memories and its jots, no id changes, and what is not of the tree stays.
#[test]
fn with_yes_the_tree_goes_with_its_memories_and_jots_and_no_id_changes() -> TestResult {
    let (sandbox, t) = scene()?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.c3, "--to", "tr", "--yes"],
    )?;
    let ids = text(
        &sandbox,
        "SELECT group_concat(id) FROM (SELECT id FROM task ORDER BY id)",
    )?;
    let out = owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.r, "--to", "dos", "--yes"],
    )?;
    assert_eq!(
        out.stdout,
        format!(
            "relocated {} | from app to dos | tasks 4 | memories 2 | jots 1 | relocation #2\n",
            t.r
        )
    );
    for id in [&t.r, &t.c1, &t.g, &t.c2] {
        assert_eq!(drawer_of(&sandbox, id)?, "dos", "{id}");
    }
    for (id, drawer) in [
        (&t.s, "app"),
        (&t.c3, "tres"),
        (&t.tm, "tres"),
        (&t.gp, "app"),
    ] {
        assert_eq!(drawer_of(&sandbox, id)?, drawer, "{id}");
    }
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(id) FROM (SELECT id FROM task ORDER BY id)"
        )?,
        ids,
        "no id changed"
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{}'", t.tm)
        )?,
        t.r
    );
    assert_eq!(
        text(
            &sandbox,
            &format!("SELECT parent FROM task WHERE id = '{}'", t.gp)
        )?,
        t.tm
    );
    let of_memories = |title: &str| {
        text(
            &sandbox,
            &format!("SELECT drawer FROM memory WHERE title = '{title}'"),
        )
    };
    assert_eq!(of_memories("Shed footing")?, "dos");
    assert_eq!(of_memories("Cement mix")?, "dos");
    for title in ["Yard broom", "Loose shed note", "Plank stack"] {
        assert_eq!(of_memories(title)?, "app", "{title}");
    }
    assert_eq!(
        text(
            &sandbox,
            "SELECT group_concat(drawer) FROM (SELECT drawer FROM jot ORDER BY id)"
        )?,
        "dos,app,app"
    );
    Ok(())
}

// the relocation is written down with a row for each thing that moved and a line in the history of the first task, and
// the card of the task says its new drawer.
#[test]
fn the_relocation_is_written_down_with_its_rows_and_its_history_line() -> TestResult {
    let (sandbox, t) = scene()?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.c3, "--to", "tr", "--yes"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.r, "--to", "dos", "--yes"],
    )?;
    assert_eq!(text(&sandbox, "SELECT count(*) FROM relocation")?, "2");
    assert_eq!(
        text(
            &sandbox,
            "SELECT count(*) FROM relocation_row WHERE relocation = 2"
        )?,
        "7"
    );
    assert_eq!(
        text(
            &sandbox,
            "SELECT count(*) FROM relocation_row WHERE relocation = 1"
        )?,
        "1"
    );
    let history = said(&sandbox, "bo", 0, &["history", &t.r])?;
    assert!(
        history
            .stdout
            .contains("| pat | relocated | from app to dos | relocation #2\n"),
        "{history:?}"
    );
    let card = said(&sandbox, "bo", 0, &["show", &t.r])?;
    assert!(card.stdout.contains("drawer: dos\n"), "{card:?}");
    let quick = text(&sandbox, "SELECT quick_check FROM pragma_quick_check")?;
    assert_eq!(quick, "ok");
    let health = said(&sandbox, "bo", 0, &["health"])?;
    assert!(health.stdout.contains("kioku ok"), "{health:?}");
    Ok(())
}

// what is saved in the tree after the relocation falls in its new drawer, a search from the new drawer finds the
// memories that moved and one from the old drawer does not, and a "see also" to a memory of another drawer says which.
#[test]
fn what_follows_a_relocation_falls_in_the_new_drawer_and_a_search_finds_it_there() -> TestResult {
    let (sandbox, t) = scene()?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.r, "--to", "dos", "--yes"],
    )?;
    saved(&sandbox, &t.r, "Roof battens", "battens nailed")?;
    let child = open_child(&sandbox, "ana", &t.r, "Paint the walls")?;
    assert_eq!(drawer_of(&sandbox, &child)?, "dos");
    assert_eq!(
        text(
            &sandbox,
            "SELECT drawer FROM memory WHERE title = 'Roof battens'"
        )?,
        "dos"
    );
    let mine = [
        memory(&sandbox, "Shed footing")?,
        memory(&sandbox, "Cement mix")?,
    ];
    let found = as_agent(&sandbox, "bo", &["search", "--drawer", "dos", "quartz"])?;
    assert_eq!(sorted(numbers(&found)), sorted(mine.to_vec()), "{found:?}");
    let old = as_agent(&sandbox, "bo", &["search", "--drawer", "app", "quartz"])?;
    let left = [
        memory(&sandbox, "Yard broom")?,
        memory(&sandbox, "Plank stack")?,
    ];
    assert_eq!(sorted(numbers(&old)), sorted(left.to_vec()), "{old:?}");
    // the loose memory stays in app and points to the one that moved: its line says in which drawer that one is
    let loose = as_agent(&sandbox, "bo", &["search", "--drawer", "app", "loose"])?;
    let footing = mine[0];
    let line = loose
        .stdout
        .lines()
        .find(|line| line.contains(&format!("see also #{footing}")))
        .unwrap_or_default();
    assert!(line.contains("(drawer dos)"), "{loose:?}");
    // the one that moved points to the loose one, which is in app, and the other way round for show
    let shown = said(&sandbox, "bo", 0, &["show", &footing.to_string()])?;
    assert!(shown.stdout.contains("see also: #"), "{shown:?}");
    // two memories of the same drawer keep the line as it was
    let same = as_agent(&sandbox, "bo", &["search", "--drawer", "dos", "footing"])?;
    assert!(
        same.stdout.contains(&format!(
            "see also #{}",
            memory(&sandbox, "Loose shed note")?
        )),
        "{same:?}"
    );
    assert!(same.stdout.contains("(drawer app)"), "{same:?}");
    Ok(())
}

// the list of the relocations has a line for each, and says so when there is none.
#[test]
fn the_list_has_a_line_for_each_relocation() -> TestResult {
    let (sandbox, t) = scene()?;
    let none = owner_says(&sandbox, 0, &["admin", "relocate"])?;
    assert_eq!(none.stdout, "no relocations\n");
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.c3, "--to", "tr", "--yes"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.r, "--to", "dos", "--yes"],
    )?;
    let listed = owner_says(&sandbox, 0, &["admin", "relocate"])?;
    assert_eq!(
        listed.stdout,
        format!(
            "relocation #1 | {} | from app to tres | tasks 1\nrelocation #2 | {} | from app to dos | tasks 4\n",
            t.c3, t.r
        )
    );
    Ok(())
}

// after a relocation, an idea opened in the new drawer hangs from the parent of the ideas of that drawer.
#[test]
fn an_idea_in_the_new_drawer_hangs_from_the_parent_of_that_drawer() -> TestResult {
    let (sandbox, t) = scene()?;
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "Paint it green", "--drawer", "app"],
    )?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.r, "--to", "dos", "--yes"],
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "Add a porch", "--drawer", "dos"],
    )?;
    let mothers = text(
        &sandbox,
        "SELECT group_concat(drawer || ':' || id) FROM (SELECT drawer, id FROM task WHERE idea = 2 ORDER BY drawer)",
    )?;
    assert_eq!(mothers.matches(':').count(), 2, "{mothers}");
    let porch = text(
        &sandbox,
        "SELECT parent FROM task WHERE title = 'Add a porch'",
    )?;
    let mother_dos = text(
        &sandbox,
        "SELECT id FROM task WHERE idea = 2 AND drawer = 'dos'",
    )?;
    assert_eq!(porch, mother_dos);
    Ok(())
}

// a relocation leaves nothing that the database would not open: no check is switched off.
#[test]
fn a_relocation_leaves_a_house_that_passes_its_checks() -> TestResult {
    let (sandbox, t) = scene()?;
    owner_says(
        &sandbox,
        0,
        &["admin", "relocate", &t.r, "--to", "dos", "--yes"],
    )?;
    let raw = sandbox.raw()?;
    raw.pragma_update(None, "foreign_keys", true)?;
    let broken: i64 =
        raw.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    assert_eq!(broken, 0);
    let integrity: String = raw.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(integrity, "ok");
    let quick: String = raw.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    assert_eq!(quick, "ok");
    let listed = owner(&sandbox, &["admin", "doctor"])?;
    assert_eq!(listed.code, 0, "{listed:?}");
    Ok(())
}
