//! `kioku review` and the pinned memories: the paper where each rule lives is read from the folder of the house,
//! exactly as it is written, and a memory whose paper does not cite it, is not there or is out of reach is listed.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use looks::{memory, read, section};
use std::os::unix::fs::{PermissionsExt, symlink};
use tasks::{ready, said};

fn pin(sandbox: &Sandbox, agent: &str, number: i64, paper: &str) -> TestResult {
    said(sandbox, agent, 0, &["pin", &number.to_string(), paper])?;
    Ok(())
}

fn write(sandbox: &Sandbox, name: &str, text: &str) -> TestResult {
    std::fs::write(sandbox.house().join(name), text)?;
    Ok(())
}

struct Rules {
    rest: i64,
    voice: i64,
    gone: i64,
    old: i64,
    loose: i64,
    prefix: i64,
    archived: i64,
    absolute: i64,
    dotted: i64,
    locked: i64,
    linked: i64,
    new: i64,
}

fn rule(sandbox: &Sandbox, title: &str) -> Result<i64, Box<dyn std::error::Error>> {
    memory(sandbox, "ana", "", title, "A rule worth keeping")
}

/// The papers of the rules: the house folder holds some, the folder outside holds the others.
fn papers(sandbox: &Sandbox, r: &Rules) -> TestResult {
    write(sandbox, "CLAUDE.md", "- Never rest (#9999).\n")?;
    write(
        sandbox,
        "METODO.md",
        &format!("- Speak plainly (#{}).\n", r.voice),
    )?;
    write(
        sandbox,
        "notes.md",
        &format!("- A longer number (#{}9).\n", r.prefix),
    )?;
    let outside = format!("- Outside (#{}) and (#{}).\n", r.absolute, r.dotted);
    std::fs::write(sandbox.outside().join("secret.md"), outside)?;
    write(
        sandbox,
        "locked.md",
        &format!("- Locked (#{}).\n", r.locked),
    )?;
    let locked = sandbox.house().join("locked.md");
    std::fs::set_permissions(locked, std::fs::Permissions::from_mode(0o000))?;
    std::fs::write(
        sandbox.outside().join("dotfile.md"),
        format!("- Linked (#{}).\n", r.linked),
    )?;
    symlink(
        sandbox.outside().join("dotfile.md"),
        sandbox.house().join("linked.md"),
    )?;
    Ok(())
}

/// Eleven rules pinned in the ways the review tells apart, and a twelfth that takes the place of the fourth.
fn rules(sandbox: &Sandbox) -> Result<Rules, Box<dyn std::error::Error>> {
    let mut r = Rules {
        rest: rule(sandbox, "Rest rule")?,
        voice: rule(sandbox, "Voice rule")?,
        gone: rule(sandbox, "Gone rule")?,
        old: rule(sandbox, "Old rule")?,
        loose: rule(sandbox, "Loose rule")?,
        prefix: rule(sandbox, "Prefix rule")?,
        archived: rule(sandbox, "Archived rule")?,
        absolute: rule(sandbox, "Absolute rule")?,
        dotted: rule(sandbox, "Dotted rule")?,
        locked: rule(sandbox, "Locked rule")?,
        linked: rule(sandbox, "Linked rule")?,
        new: 0,
    };
    papers(sandbox, &r)?;
    let outside = sandbox
        .outside()
        .join("secret.md")
        .to_string_lossy()
        .into_owned();
    for (number, paper) in [
        (r.rest, "METODO.md"),
        (r.rest, "CLAUDE.md"),
        (r.voice, "docs/old.md"),
        (r.voice, "METODO.md"),
        (r.gone, "docs/gone.md"),
        (r.old, "METODO.md"),
        (r.loose, "the person"),
        (r.prefix, "notes.md"),
        (r.archived, "CLAUDE.md"),
        (r.absolute, outside.as_str()),
        (r.dotted, "../outside/secret.md"),
        (r.locked, "locked.md"),
        (r.linked, "linked.md"),
    ] {
        pin(sandbox, "ana", number, paper)?;
    }
    let replaced = said(
        sandbox,
        "ana",
        0,
        &[
            "supersede",
            &r.old.to_string(),
            "--reason",
            "Newer",
            "--",
            "New rule",
            "Written again",
        ],
    )?;
    r.new = replaced
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or("no number")?;
    sandbox.raw()?.execute_batch(&format!(
        "DROP TRIGGER memory_keep; UPDATE memory SET state = 'archived' WHERE id = {}",
        r.archived
    ))?;
    Ok(r)
}

fn not_cited(number: i64, paper: &str) -> String {
    format!(
        "#{number} lives in {paper}, but the paper does not cite #{number} | fix: put #{number} on the line of the rule in the paper"
    )
}

fn outside(number: i64, paper: &str) -> String {
    format!(
        "#{number} lives in {paper}, which is outside the house | fix: kioku pin {number} <path inside the house>"
    )
}

// each pinned memory is checked in the order of the cases: replaced ones are not listed, archived ones are told
// apart and not sent to be pinned again, a paper that is not a path, outside the house, missing, unreadable or that
// does not cite the number. The paper of a memory pinned twice is the newest. A link inside the house is inside.
#[test]
fn a_pinned_memory_is_listed_when_its_paper_does_not_hold_it() -> TestResult {
    let (sandbox, _) = ready()?;
    let r = rules(&sandbox)?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    let secret = sandbox
        .outside()
        .join("secret.md")
        .to_string_lossy()
        .into_owned();
    assert!(out.stdout.contains("\npinned (9):\n"), "{out:?}");
    assert_eq!(
        section(&out, "pinned"),
        [
            not_cited(r.rest, "CLAUDE.md"),
            format!(
                "#{} lives in docs/gone.md, which is not in the house | fix: kioku pin {} <new path>, or write the rule in its paper",
                r.gone, r.gone
            ),
            format!(
                "#{} lives in the person, which is not a path | fix: kioku pin {} <path from the house>",
                r.loose, r.loose
            ),
            not_cited(r.prefix, "notes.md"),
            format!(
                "#{} is archived and lives in CLAUDE.md | fix: confirm it with its owner; an archived memory is not pinned again",
                r.archived
            ),
            outside(r.absolute, &secret),
            outside(r.dotted, "../outside/secret.md"),
            format!(
                "#{} lives in locked.md, which cannot be read | fix: check its permissions",
                r.locked
            ),
            not_cited(r.new, "METODO.md"),
        ]
    );
    Ok(())
}

// a paper that is mended stops being listed; the limit cuts the list and says how many more there are; the personal
// drawer is looked at only when it is asked for, and its papers are read from the house like any other.
#[test]
fn a_mended_paper_leaves_the_list_and_the_limit_and_the_personal_drawer_work_as_everywhere()
-> TestResult {
    let (sandbox, _) = ready()?;
    let r = rules(&sandbox)?;
    write(
        &sandbox,
        "METODO.md",
        &format!(
            "- Speak plainly (#{}).\n- New rule (#{}).\n",
            r.voice, r.new
        ),
    )?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    assert!(out.stdout.contains("\npinned (8):\n"), "{out:?}");
    assert!(
        !out.stdout.contains(&format!("#{} lives", r.new)),
        "{out:?}"
    );
    let cut = read(&sandbox, "ana", 0, &["review", "--limit", "2"])?;
    assert_eq!(section(&cut, "pinned").len(), 3, "{cut:?}");
    assert!(
        cut.stdout
            .lines()
            .any(|l| l == "  and 6 more: kioku review --limit 8"),
        "{cut:?}"
    );
    let mine = memory(
        &sandbox,
        "kai",
        "personal",
        "Private rule",
        "Lives in a private paper",
    )?;
    pin(&sandbox, "kai", mine, "docs/mine.md")?;
    let all = read(&sandbox, "ana", 0, &["review", "--all"])?;
    assert!(all.stdout.contains("\npinned (8):\n"), "{all:?}");
    assert!(
        section(&all, "pinned")
            .iter()
            .all(|l| l.ends_with(" | drawer home")),
        "{all:?}"
    );
    assert!(!all.stdout.contains("docs/mine.md"), "{all:?}");
    let denied = read(&sandbox, "bo", 1, &["review", "--drawer", "personal"])?;
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let personal = read(&sandbox, "kai", 0, &["review", "--drawer", "personal"])?;
    assert_eq!(
        section(&personal, "pinned"),
        [format!(
            "#{mine} lives in docs/mine.md, which is not in the house | fix: kioku pin {mine} <new path>, or write the rule in its paper"
        )]
    );
    Ok(())
}

// a paper that is outside the house is never opened, even when it could not be read if it were; a symbolic link inside
// the house to a file outside is read as it is written and is inside.
#[test]
fn a_path_that_leaves_the_house_is_not_opened_and_a_link_inside_it_is() -> TestResult {
    let (sandbox, _) = ready()?;
    let r = rules(&sandbox)?;
    let secret = sandbox.outside().join("secret.md");
    std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000))?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    let lines = section(&out, "pinned");
    assert!(
        lines.contains(&outside(r.absolute, &secret.to_string_lossy())),
        "{lines:?}"
    );
    assert!(
        lines.contains(&outside(r.dotted, "../outside/secret.md")),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .all(|l| !l.starts_with(&format!("#{} ", r.linked))),
        "{lines:?}"
    );
    let dotfile = sandbox.outside().join("dotfile.md");
    std::fs::set_permissions(dotfile, std::fs::Permissions::from_mode(0o000))?;
    let unreadable = read(&sandbox, "ana", 0, &["review"])?;
    assert!(
        section(&unreadable, "pinned").contains(&format!(
            "#{} lives in linked.md, which cannot be read | fix: check its permissions",
            r.linked
        )),
        "{unreadable:?}"
    );
    Ok(())
}
