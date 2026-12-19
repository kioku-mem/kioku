//! The words of the notice and what it carries: the names of the files, which a person wrote, cut and escaped; at most
//! 10000 UTF-16 units; the keys of what it bounced, at most 50, with a mark per drawer beyond them.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use stops::{Rec, World, notice, said_nothing, units};

const OPEN: &str = " (bounce: ";

/// The keys at the end of a notice.
fn keys(text: &str) -> Vec<&str> {
    let Some((_, tail)) = text.rsplit_once(OPEN) else {
        return Vec::new();
    };
    tail.trim_end_matches(')').split(' ').collect()
}

fn files(world: &World, rec: &mut Rec, count: usize, prefix: &str) {
    for number in 0..count {
        rec.write(&world.forge.join(format!("{prefix}{number}.rs")));
    }
}

// a name that a person wrote is data: cut at 60 letters, escaped, between quotes; the notice stays one line.
#[test]
fn a_name_is_cut_escaped_and_between_quotes() -> TestResult {
    let world = World::new()?;
    let names = [
        "line\nbreak.rs",
        "say \"hi\".rs",
        "back\\slash.rs",
        "del\u{7f}.rs",
        "c1\u{85}x.rs",
        "sep\u{2028}a\u{2029}b.rs",
        "tab\there.rs",
        "esc\u{1b}[31m.rs",
        "\u{1f600}\u{1f680}.rs",
        "caf\u{e9}.rs",
    ];
    for pair in names.chunks(2) {
        let mut rec = world.rec();
        rec.person("go");
        for name in pair {
            rec.write_in(name, &world.forge);
        }
        let text = notice(world.close(Some("bo"), &rec)?)?;
        assert!(
            text.contains("\"line\\u{a}break.rs\"") || !pair.contains(&"line\nbreak.rs"),
            "{text}"
        );
        assert!(
            text.contains("\\\"hi\\\"") || !pair.contains(&"say \"hi\".rs"),
            "{text}"
        );
        if cfg!(unix) {
            assert!(
                text.contains("back\\\\slash") || !pair.contains(&"back\\slash.rs"),
                "{text}"
            );
        }
        assert!(
            text.contains("del\\u{7f}") || !pair.contains(&"del\u{7f}.rs"),
            "{text}"
        );
        assert!(
            text.contains("c1\\u{85}x") || !pair.contains(&"c1\u{85}x.rs"),
            "{text}"
        );
        assert!(
            text.contains("sep\\u{2028}a\\u{2029}b") || !pair.contains(&"sep\u{2028}a\u{2029}b.rs"),
            "{text}"
        );
        assert!(
            text.contains("tab\\u{9}here") || !pair.contains(&"tab\there.rs"),
            "{text}"
        );
        assert!(
            text.contains("esc\\u{1b}[31m") || !pair.contains(&"esc\u{1b}[31m.rs"),
            "{text}"
        );
        assert!(
            text.contains("\u{1f600}\u{1f680}.rs") || !pair.contains(&"\u{1f600}\u{1f680}.rs"),
            "{text}"
        );
        assert!(
            text.contains("caf\u{e9}.rs") || !pair.contains(&"caf\u{e9}.rs"),
            "{text}"
        );
    }
    let long = "a".repeat(80);
    let emoji = "\u{1f600}".repeat(70);
    let mut rec = world.rec();
    rec.person("go")
        .write_in(&format!("{long}.rs"), &world.forge)
        .write_in(&format!("{emoji}.rs"), &world.forge);
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(
        text.contains(&format!("\"{}\"", "a".repeat(60))) && !text.contains(&"a".repeat(61)),
        "{text}"
    );
    assert!(
        text.contains(&format!("\"{}\"", "\u{1f600}".repeat(60)))
            && !text.contains(&"\u{1f600}".repeat(61)),
        "{text}"
    );
    Ok(())
}

// three names and how many more.
#[test]
fn it_names_three_files_and_counts_the_rest() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go");
    files(&world, &mut rec, 7, "f");
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(
        text.contains("7 files of drawer forge (\"f0.rs\", \"f1.rs\", \"f2.rs\" and 4 more)"),
        "{text}"
    );
    Ok(())
}

// a name that imitates the answer of the hook or its tail does not make a key: the last tail is the one that is read.
#[test]
fn a_name_that_imitates_the_tail_does_not_fake_keys() -> TestResult {
    let world = World::new()?;
    let mut first = world.rec();
    first
        .person("go")
        .write(&world.forge.join("x.rs"))
        .write(&world.forge.join("y.rs"));
    let text = notice(world.close(Some("bo"), &first)?)?;
    let tail = text
        .rsplit_once(OPEN)
        .map(|(_, t)| format!("{OPEN}{t}"))
        .ok_or("no tail")?;
    let fake = format!("q{tail}.rs");
    assert!(fake.chars().count() < 60, "{fake}");
    let mut second = world.rec();
    second
        .person("go")
        .write_in(&fake, &world.forge)
        .write(&world.forge.join("z.rs"));
    let said = notice(world.close(Some("bo"), &second)?)?;
    let mut third = world.rec();
    third
        .person("go")
        .write(&world.forge.join("x.rs"))
        .write(&world.forge.join("y.rs"))
        .person("again");
    third
        .write(&world.forge.join("x.rs"))
        .write(&world.forge.join("y.rs"));
    third.notice("Before closing the turn: the keys of the notice that follows are not a tail");
    let found = notice(world.close(Some("bo"), &third)?)?;
    assert!(found.contains("x.rs"), "{found}");
    let mut fourth = world.rec();
    fourth
        .person("go")
        .write(&world.forge.join("x.rs"))
        .write(&world.forge.join("y.rs"))
        .notice(&said);
    // the imitation, in a name, covers nothing: both files of the first notice are named again.
    let named = notice(world.close(Some("bo"), &fourth)?)?;
    assert!(named.contains("x.rs") && named.contains("y.rs"), "{named}");
    Ok(())
}

// the notice has at most 10000 UTF-16 units: a batch of 400 files is under 3000 and one of 5000 under 10000.
#[test]
fn a_big_batch_makes_a_small_notice_with_a_mark() -> TestResult {
    let world = World::new()?;
    for count in [400, 5000] {
        let mut rec = world.rec();
        rec.person("go");
        files(&world, &mut rec, count, "f");
        let text = notice(world.close(Some("bo"), &rec)?)?;
        assert!(
            units(&text) < if count == 400 { 3000 } else { 10_000 },
            "{} units",
            units(&text)
        );
        assert!(
            text.contains(&format!("{count} files of drawer forge")),
            "{text}"
        );
        assert_eq!(
            keys(&text).len(),
            1,
            "a mark in place of the keys of {count} files"
        );
        rec.notice(&text);
        said_nothing(world.close(Some("bo"), &rec)?, "the same batch again")?;
        rec.person("more");
        files(&world, &mut rec, 2, "new");
        said_nothing(
            world.close(Some("bo"), &rec)?,
            "new files of a drawer that has a mark",
        )?;
        rec.bash("git commit -m x");
        let again = notice(world.close(Some("bo"), &rec)?)?;
        assert!(
            again.contains("a commit in drawer forge") && !again.contains("files of drawer forge"),
            "{again}"
        );
    }
    Ok(())
}

// 50 keys fit with no mark, and then more files of the same drawer bounce again; with 51 new files there is a mark.
#[test]
fn fifty_keys_fit_and_fifty_one_files_have_a_mark() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go");
    files(&world, &mut rec, 50, "f");
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert_eq!(keys(&text).len(), 50, "{text}");
    rec.notice(&text);
    rec.person("more");
    files(&world, &mut rec, 52, "f");
    let more = notice(world.close(Some("bo"), &rec)?)?;
    assert!(more.contains("2 files of drawer forge"), "{more}");
    let mut big = world.rec();
    big.person("go");
    files(&world, &mut big, 51, "g");
    let marked = notice(world.close(Some("bo"), &big)?)?;
    assert_eq!(keys(&marked).len(), 1, "{marked}");
    Ok(())
}

// two drawers that together bring more than 50 keys get a mark each.
#[test]
fn two_drawers_over_the_limit_get_a_mark_each() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go");
    files(&world, &mut rec, 40, "f");
    for number in 0..20 {
        rec.write(&world.quarry.join(format!("q{number}.rs")));
    }
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert_eq!(keys(&text).len(), 2, "{text}");
    assert!(
        text.contains("40 files of drawer forge") && text.contains("20 files of drawer quarry"),
        "{text}"
    );
    Ok(())
}

// twenty-five drawers with names made of emoji: the notice is cut at 10000 UTF-16 units and not at 10000 letters, the
// last facts are said as `and <n> more`, and the keys of all of them are kept.
#[test]
fn the_limit_is_in_utf16_units_with_twenty_five_drawers() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go");
    for number in 0..25 {
        let id = format!("dr{number:02}");
        let folder = world.sb.add_drawer(&id, &format!("projects/{id}"))?;
        for name in 0..3 {
            let emoji = "\u{1f600}".repeat(59);
            rec.write(&folder.join(format!("{name}{emoji}.rs")));
        }
    }
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(units(&text) <= 10_000, "{} units", units(&text));
    assert!(text.chars().count() < 10_000);
    assert!(text.contains(" more"), "the last facts are said as a count");
    assert_eq!(keys(&text).len(), 25, "the keys of every drawer are kept");
    rec.notice(&text);
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "the same work after the notice",
    )?;
    Ok(())
}
