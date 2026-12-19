//! The start of a long word is the same in every place a search looks (memories, common areas, tasks, jots and the
//! count of the personal drawer) and with both splitters.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;

use common::{Res, World, area, child, go, lesson, loose, open_in, owner, world};
use harness::Out;

const CHINESE_BODY: &str = "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}\u{6765}\u{4fdd}\u{5b58}\u{8bb0}\u{5fc6}";
const CHINESE_NINE: &str =
    "\u{51b3}\u{5b9a}\u{4f7f}\u{7528}\u{6570}\u{636e}\u{5e93}\u{6765}\u{4fdd}";

struct Places {
    world: World,
    /// The memory in the drawer `motos`.
    memory: String,
    /// The memory of a task of a common area.
    common: String,
    /// The task in the drawer `motos`.
    task: String,
    /// The task of the area, where the common memory lives.
    area_task: String,
}

fn number_of(out: &Out) -> String {
    out.stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned()
}

/// A memory, a task and a jot in `motos` that say other forms of "relocating", a memory of a common area that reaches
/// `motos`, and two things in the personal drawer.
fn places() -> Res<Places> {
    let w = world()?;
    let s = &w.sandbox;
    let added = s
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let a = area(
        s,
        Some(&w.shop),
        "Everything the next client needs",
        "Clients",
    )?;
    let area_task = child(s, &a, "How a client is handled")?;
    let common = lesson(
        s,
        &area_task,
        "Client relocations log",
        "Every client relocations entry is kept by the area.",
    )?;
    owner(s, &["admin", "common", &a, "--folder", "clients"])?;
    let saved = go(
        s,
        Some("ana"),
        Some(&w.motos),
        0,
        &[
            "save",
            "--kind",
            "lesson",
            "--",
            "Relocated bikes",
            "The bikes were relocated to the yard.",
        ],
    )?;
    let memory = number_of(&saved);
    let task = open_in(s, &w.motos, "Relocation of the yard")?;
    let jot = go(
        s,
        Some("wil"),
        Some(&w.motos),
        0,
        &["jot", "The van relocates at dawn"],
    )?;
    assert!(jot.stdout.starts_with("jotted #"), "{jot:?}");
    go(
        s,
        Some("kai"),
        None,
        0,
        &[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "--",
            "Private move",
            "Relocated privately.",
        ],
    )?;
    go(
        s,
        Some("kai"),
        None,
        0,
        &["jot", "--drawer", "personal", "relocates quietly"],
    )?;
    Ok(Places {
        world: w,
        memory,
        common,
        task,
        area_task,
    })
}

fn has_line(out: &Out, start: &str) -> bool {
    out.stdout.lines().any(|line| line.starts_with(start))
}

// one word finds, at the same time, a memory, a memory of a common area, a task and a jot of the drawer.
#[test]
fn a_long_word_finds_a_memory_a_common_memory_a_task_and_a_jot() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    let out = go(
        s,
        Some("bo"),
        Some(&p.world.motos),
        0,
        &["search", "relocating"],
    )?;
    assert!(has_line(&out, &format!("#{} | ", p.memory)), "{out:?}");
    assert!(has_line(&out, &format!("#{} | ", p.common)), "{out:?}");
    assert_eq!(
        out.stdout
            .lines()
            .filter(|line| line.starts_with(&format!("#{} | ", p.common)))
            .count(),
        1,
        "{out:?}"
    );
    assert!(has_line(&out, &format!("{} | ", p.task)), "{out:?}");
    assert!(has_line(&out, "jot #"), "{out:?}");
    assert!(!out.stdout.contains("nothing found"), "{out:?}");
    assert_eq!(
        out.stdout.lines().next().unwrap_or_default(),
        "search for \"relocating\" in the whole house, drawer motos weighted"
    );
    Ok(())
}

#[test]
fn a_long_word_finds_the_same_with_all_and_with_a_drawer() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    let both: [&[&str]; 2] = [
        &["search", "--all", "relocating"],
        &["search", "--drawer", "motos", "relocating"],
    ];
    for args in both {
        let out = go(s, Some("bo"), None, 0, args)?;
        assert!(has_line(&out, &format!("#{} | ", p.memory)), "{out:?}");
        assert!(has_line(&out, &format!("{} | ", p.task)), "{out:?}");
        assert!(has_line(&out, "jot #"), "{out:?}");
    }
    Ok(())
}

// inside a task the search finds the memories of that task and nothing else.
#[test]
fn a_long_word_finds_the_memory_of_a_task_inside_that_task() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    let out = go(
        s,
        Some("bo"),
        Some(&p.world.motos),
        0,
        &["search", "--task", &p.area_task, "relocating"],
    )?;
    assert!(has_line(&out, &format!("#{} | ", p.common)), "{out:?}");
    assert!(!has_line(&out, &format!("#{} | ", p.memory)), "{out:?}");
    Ok(())
}

// when nothing else is found, the personal drawer is counted with the same expression and shown only when asked for.
#[test]
fn the_count_of_the_personal_drawer_and_its_search_use_the_same_start() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    let old = p.world.sandbox.house().join("clients-old").join("yard");
    let silent = go(
        s,
        Some("bo"),
        Some(&old),
        0,
        &["search", "--drawer", "old", "relocating"],
    )?;
    assert!(!silent.stdout.contains("personal drawer"), "{silent:?}");
    let out = go(
        s,
        Some("kai"),
        Some(&old),
        0,
        &["search", "--drawer", "old", "relocating"],
    )?;
    assert!(out.stdout.contains("2 in the personal drawer: "), "{out:?}");
    assert!(!out.stdout.contains("Private move"), "{out:?}");
    let own = go(
        s,
        Some("kai"),
        None,
        0,
        &["search", "--drawer", "personal", "relocating"],
    )?;
    assert!(own.stdout.contains("Private move"), "{own:?}");
    Ok(())
}

// with the splitter that cuts text into pieces of three letters, a long word is still looked for by its first seven
// letters, in the memories, the tasks and the jots; a loose piece still finds, and under three letters nothing does.
#[test]
fn a_long_word_is_cut_with_both_splitters_and_the_old_ways_of_the_trigram_stay() -> Res<()> {
    let p = places()?;
    let s = &p.world.sandbox;
    loose(s, &p.world.motos, "Database choice", CHINESE_BODY)?;
    owner(s, &["admin", "search", "tokenizer", "trigram"])?;
    let ask = |words: &[&str]| -> Res<Out> {
        let mut args = vec!["search", "--"];
        args.extend_from_slice(words);
        go(s, Some("bo"), Some(&p.world.motos), 0, &args)
    };
    let out = ask(&["relocating"])?;
    assert!(has_line(&out, &format!("#{} | ", p.memory)), "{out:?}");
    assert!(has_line(&out, &format!("{} | ", p.task)), "{out:?}");
    assert!(has_line(&out, "jot #"), "{out:?}");
    let ending = ask(&["relocatqqqq"])?;
    assert!(
        has_line(&ending, &format!("#{} | ", p.memory)),
        "{ending:?}"
    );
    let piece = ask(&["ocat"])?;
    assert!(has_line(&piece, &format!("#{} | ", p.memory)), "{piece:?}");
    let chinese = ask(&[CHINESE_NINE])?;
    assert!(has_line(&chinese, "#"), "{chinese:?}");
    let short = ask(&["ca"])?;
    assert!(short.stdout.contains("nothing found"), "{short:?}");
    owner(s, &["admin", "search", "tokenizer", "unicode61"])?;
    let back = ask(&["relocating"])?;
    assert!(has_line(&back, &format!("#{} | ", p.memory)), "{back:?}");
    let loose_piece = ask(&["ocat"])?;
    assert!(
        loose_piece.stdout.contains("nothing found"),
        "{loose_piece:?}"
    );
    Ok(())
}
