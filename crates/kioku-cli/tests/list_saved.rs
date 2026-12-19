//! `kioku list --saved`: the current memories of a place, the newest first by the day they were saved and, on the same
//! day, by number; from a day on with `--since`; the place and who sees what as in `kioku search`.

#[path = "support/common.rs"]
mod common;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use common::{Res, World, go, open_in, world};
use harness::{Out, numbers};

/// A house with five memories in `motos` (one of them in a task), one in `bikes`, one in `shop` and one in the
/// personal drawer, each saved on a day of its own.
struct Saved {
    world: World,
    /// The memories of `motos`, oldest first.
    motos: Vec<i64>,
    task: String,
    bikes: i64,
    shop: i64,
    personal: i64,
}

fn save(w: &World, who: &str, dir: Option<&std::path::Path>, args: &[&str]) -> Res<i64> {
    let mut full = vec!["save", "--kind", "lesson"];
    full.extend_from_slice(args);
    let out = go(&w.sandbox, Some(who), dir, 0, &full)?;
    let digits = out
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .ok_or("the answer of save has no number")?;
    Ok(digits.parse()?)
}

/// Dates a memory at `stamp`, whatever the rules of the program say about it.
fn date(w: &World, number: i64, stamp: &str) -> Res<()> {
    let raw = w.sandbox.raw()?;
    raw.execute_batch("DROP TRIGGER IF EXISTS memory_keep")?;
    raw.execute(
        "UPDATE memory SET created_at = ?1 WHERE id = ?2",
        (stamp, number),
    )?;
    Ok(())
}

fn saved() -> Res<Saved> {
    let w = world()?;
    let added = w
        .sandbox
        .kioku(&["admin", "agent", "add", "kai", "--personal"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let task = open_in(&w.sandbox, &w.motos, "Planning of the yard")?;
    let motos = Some(w.motos.as_path());
    let mut numbers = Vec::new();
    for (title, stamp) in [
        ("First note", "2031-02-05T10:00:00.000Z"),
        ("Second note", "2031-02-06T23:59:59.999Z"),
        ("Third note", "2031-02-07T00:00:00.000Z"),
        ("Fourth note", "2031-02-07T00:00:00.000Z"),
        ("Fifth note", "2031-02-07T23:59:59.999Z"),
    ] {
        let number = save(&w, "ana", motos, &["--", title, "A body."])?;
        date(&w, number, stamp)?;
        numbers.push(number);
    }
    let planned = save(
        &w,
        "ana",
        motos,
        &["--task", &task, "--", "Planned note", "A planned body."],
    )?;
    date(&w, planned, "2031-02-04T08:00:00.000Z")?;
    numbers.push(planned);
    let bikes = save(&w, "ana", Some(&w.bikes), &["--", "Bike note", "Body."])?;
    date(&w, bikes, "2031-02-06T12:00:00.000Z")?;
    let shop = save(&w, "ana", Some(&w.shop), &["--", "Shop note", "Body."])?;
    date(&w, shop, "2031-02-07T12:00:00.000Z")?;
    let personal = save(
        &w,
        "kai",
        None,
        &["--drawer", "personal", "--", "Private note", "Body."],
    )?;
    date(&w, personal, "2031-02-07T13:00:00.000Z")?;
    Ok(Saved {
        world: w,
        motos: numbers,
        task,
        bikes,
        shop,
        personal,
    })
}

impl Saved {
    fn list(&self, who: &str, dir: Option<&std::path::Path>, args: &[&str]) -> Res<Out> {
        let mut full = vec!["list", "--saved"];
        full.extend_from_slice(args);
        go(&self.world.sandbox, Some(who), dir, 0, &full)
    }

    fn refused(&self, who: &str, code: i32, args: &[&str]) -> Res<Out> {
        go(&self.world.sandbox, Some(who), None, code, args)
    }
}

fn first_line(out: &Out) -> &str {
    out.stdout.lines().next().unwrap_or_default()
}

fn last_line(out: &Out) -> &str {
    out.stdout.lines().last().unwrap_or_default()
}

// without options it lists the drawer of the folder, the newest first by the day of saving and, on the same day, the
// greater number first.
#[test]
fn it_lists_the_drawer_of_the_folder_newest_first_and_by_number_on_the_same_day() -> Res<()> {
    let s = saved()?;
    let out = s.list("bo", Some(&s.world.motos), &[])?;
    let [first, second, third, fourth, fifth, planned] = s.motos[..] else {
        return Err("the house has six memories in motos".into());
    };
    assert_eq!(
        numbers(&out),
        [fifth, fourth, third, second, first, planned]
    );
    assert_eq!(
        first_line(&out),
        "drawer motos: current memories, newest first"
    );
    assert!(!out.stdout.contains("Bike note"), "{out:?}");
    assert!(!out.stdout.contains("Private note"), "{out:?}");
    Ok(())
}

// each memory is one line with the form of the line of `kioku search`: number, type, whose it is, day, drawer, task
// and title, and nothing of its body.
#[test]
fn each_memory_is_one_line_in_the_form_of_a_line_of_search() -> Res<()> {
    let s = saved()?;
    let [first, .., planned] = s.motos[..] else {
        return Err("the house has memories in motos".into());
    };
    let theirs = s.list("bo", Some(&s.world.motos), &[])?;
    assert!(
        theirs.stdout.lines().any(|line| line
            == format!("#{first} | lesson | ana | 2031-02-05 | drawer motos | First note")),
        "{theirs:?}"
    );
    let mine = s.list("ana", Some(&s.world.motos), &[])?;
    assert!(
        mine.stdout.lines().any(|line| line
            == format!(
                "#{planned} | lesson | yours | 2031-02-04 | drawer motos | task {} | Planned note",
                s.task
            )),
        "{mine:?}"
    );
    assert!(!mine.stdout.contains("A body"), "{mine:?}");
    assert_eq!(mine.stdout.lines().count(), 7, "{mine:?}");
    Ok(())
}

// what a person wrote is escaped as in `kioku search`: a title with a control character is one line.
#[test]
fn the_title_is_escaped_as_in_search() -> Res<()> {
    let s = saved()?;
    let esc = save(
        &s.world,
        "ana",
        Some(&s.world.motos),
        &["--", "Red \u{1b}[31m and\ttabbed", "Body."],
    )?;
    date(&s.world, esc, "2031-03-01T00:00:00.000Z")?;
    let out = s.list("bo", Some(&s.world.motos), &[])?;
    let line = out
        .stdout
        .lines()
        .find(|line| line.starts_with(&format!("#{esc} | ")))
        .ok_or("the memory is not listed")?;
    assert!(line.ends_with("| Red \\u{1b}[31m and\\ttabbed"), "{line}");
    assert!(!out.stdout.contains('\u{1b}'), "{out:?}");
    Ok(())
}

// `--drawer` lists that drawer from anywhere and `--all` every drawer but the personal one and the internal one.
#[test]
fn drawer_and_all_say_where_to_look() -> Res<()> {
    let s = saved()?;
    let one = s.list("bo", None, &["--drawer", "bikes"])?;
    assert_eq!(numbers(&one), [s.bikes]);
    assert_eq!(
        first_line(&one),
        "drawer bikes: current memories, newest first"
    );
    let all = s.list("bo", None, &["--all"])?;
    let mut found = numbers(&all);
    found.sort_unstable();
    let mut wanted = s.motos.clone();
    wanted.extend([s.bikes, s.shop]);
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{all:?}");
    assert_eq!(
        first_line(&all),
        "every drawer except personal and system: current memories, newest first"
    );
    assert_eq!(numbers(&all).first(), Some(&s.motos[4]), "{all:?}");
    let raw = s.world.sandbox.raw()?;
    let internal: String =
        raw.query_row("SELECT id FROM drawer WHERE class = 'system'", [], |row| {
            row.get(0)
        })?;
    raw.execute(
        "INSERT INTO memory (drawer, kind, title, body, owner) VALUES (?1, 'lesson', 'Internal note', 'Body.', 'ana')",
        [&internal],
    )?;
    let again = s.list("bo", None, &["--all"])?;
    assert!(!again.stdout.contains("Internal note"), "{again:?}");
    Ok(())
}

// the personal drawer comes out only with `--drawer personal`, and for whoever may read it.
#[test]
fn the_personal_drawer_comes_out_only_when_asked_for() -> Res<()> {
    let s = saved()?;
    let own = s.list("kai", None, &["--drawer", "personal"])?;
    assert_eq!(numbers(&own), [s.personal]);
    let all = s.list("kai", None, &["--all"])?;
    assert!(!numbers(&all).contains(&s.personal), "{all:?}");
    let worker = s.refused("wil", 1, &["list", "--saved", "--drawer", "personal"])?;
    assert!(
        worker.stderr.contains("personal") && !worker.all().contains("Private note"),
        "{worker:?}"
    );
    let plain = s.refused("bo", 1, &["list", "--saved", "--drawer", "personal"])?;
    assert!(
        plain.stderr.contains("personal") && !plain.all().contains("Private note"),
        "{plain:?}"
    );
    let tied = s.refused("tim", 1, &["list", "--saved", "--drawer", "personal"])?;
    assert!(!tied.all().contains("Private note"), "{tied:?}");
    Ok(())
}

// who is tied to some drawers does not see the others: they are not listed and not counted.
#[test]
fn a_memory_the_caller_cannot_see_is_neither_listed_nor_counted() -> Res<()> {
    let s = saved()?;
    let all = s.list("tim", None, &["--all", "--limit", "2"])?;
    assert_eq!(numbers(&all).len(), 2, "{all:?}");
    assert_eq!(
        last_line(&all),
        "4 more; show more with: kioku list --saved --all --limit 6"
    );
    let aside = s.refused("tim", 1, &["list", "--saved", "--drawer", "bikes"])?;
    assert!(!aside.all().contains("Bike note"), "{aside:?}");
    let here = s.refused("tim", 1, &["list", "--saved", "--drawer", "shop"])?;
    assert!(!here.all().contains("Shop note"), "{here:?}");
    Ok(())
}

// a replaced memory is not current, so it is not listed; the one that replaced it is.
#[test]
fn a_replaced_memory_is_not_listed() -> Res<()> {
    let s = saved()?;
    let first = *s.motos.first().ok_or("no memory")?;
    let out = go(
        &s.world.sandbox,
        Some("ana"),
        Some(&s.world.motos),
        0,
        &[
            "supersede",
            &first.to_string(),
            "--reason",
            "Newer",
            "--",
            "Replacing note",
            "A new body.",
        ],
    )?;
    let new: i64 = out
        .stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|digits| digits.parse().ok())
        .ok_or("no number of the new memory")?;
    let listed = s.list("bo", Some(&s.world.motos), &[])?;
    let found = numbers(&listed);
    assert!(!found.contains(&first), "{listed:?}");
    assert!(found.contains(&new), "{listed:?}");
    Ok(())
}

// `--since` keeps the memories saved that day or later: the first and the last moment of the day are in, the last moment
// of the day before is out; the day is the one of the clock in UTC.
#[test]
fn since_keeps_from_the_start_of_the_day() -> Res<()> {
    let s = saved()?;
    let dir = Some(s.world.motos.as_path());
    let [first, second, third, fourth, fifth, _planned] = s.motos[..] else {
        return Err("the house has six memories in motos".into());
    };
    let seventh = s.list("bo", dir, &["--since", "2031-02-07"])?;
    assert_eq!(numbers(&seventh), [fifth, fourth, third]);
    assert_eq!(
        first_line(&seventh),
        "drawer motos: current memories saved since 2031-02-07, newest first"
    );
    let sixth = s.list("bo", dir, &["--since", "2031-02-06"])?;
    assert_eq!(numbers(&sixth), [fifth, fourth, third, second]);
    let fifth_day = s.list("bo", dir, &["--since", "2031-02-05"])?;
    assert_eq!(numbers(&fifth_day), [fifth, fourth, third, second, first]);
    let eighth = s.list("bo", dir, &["--since", "2031-02-08"])?;
    assert!(numbers(&eighth).is_empty(), "{eighth:?}");
    assert_eq!(eighth.stdout.lines().count(), 2, "{eighth:?}");
    assert!(last_line(&eighth).starts_with("none"), "{eighth:?}");
    let future = s.list("bo", dir, &["--since", "2999-12-31"])?;
    assert!(numbers(&future).is_empty(), "{future:?}");
    assert!(last_line(&future).starts_with("none"), "{future:?}");
    Ok(())
}

// a day that is not written as YYYY-MM-DD, or is not a day of the calendar, exits with 2 and gives an example.
#[test]
fn a_day_badly_written_exits_with_2_and_gives_an_example() -> Res<()> {
    let s = saved()?;
    for bad in [
        "2031-2-7",
        "2031-02-30",
        "2031-04-31",
        "2031-02-29",
        "2031-13-01",
        "2031-00-10",
        "2031-02-00",
        "31-02-07",
        "2031/02/07",
        "20310207",
        "yesterday",
        "",
        "2031-02-07x",
        " 2031-02-07",
        "2031-02-07 ",
        "-2031-02-07",
        "2031-02-07-01",
    ] {
        let out = s.refused("bo", 2, &["list", "--saved", "--since", bad])?;
        assert!(
            out.stderr.contains("kioku list --saved --since 2031-02-07"),
            "{bad:?}: {out:?}"
        );
        assert!(out.stdout.is_empty(), "{bad:?}: {out:?}");
    }
    s.list("bo", Some(&s.world.motos), &["--since", "2032-02-29"])?;
    s.list("bo", Some(&s.world.motos), &["--since", "2000-02-29"])?;
    s.refused("bo", 2, &["list", "--saved", "--since", "2100-02-29"])?;
    Ok(())
}

// `--limit` as in the other lists; when there are more, the last line says how many and gives the command that shows
// them, with the options it was asked with, and run as it stands it shows them.
#[test]
fn limit_and_the_line_of_the_ones_that_are_left() -> Res<()> {
    let s = saved()?;
    let dir = Some(s.world.motos.as_path());
    let out = s.list("bo", dir, &["--limit", "2"])?;
    assert_eq!(numbers(&out).len(), 2, "{out:?}");
    assert_eq!(
        last_line(&out),
        "4 more; show more with: kioku list --saved --drawer motos --limit 6"
    );
    let asked = s.list("bo", dir, &["--since", "2031-02-06", "--limit", "1"])?;
    assert_eq!(
        last_line(&asked),
        "3 more; show more with: kioku list --saved --drawer motos --since 2031-02-06 --limit 4"
    );
    let all = s.list(
        "bo",
        None,
        &["--all", "--since", "2031-02-07", "--limit", "1"],
    )?;
    assert_eq!(
        last_line(&all),
        "3 more; show more with: kioku list --saved --all --since 2031-02-07 --limit 4"
    );
    for answer in [&out, &asked, &all] {
        let line = last_line(answer);
        let command = line.split_once(": kioku ").map_or("", |(_, rest)| rest);
        let args: Vec<&str> = command.split(' ').collect();
        let again = go(&s.world.sandbox, Some("bo"), Some(&s.world.motos), 0, &args)?;
        assert!(!last_line(&again).contains("more;"), "{line}: {again:?}");
        let shown = numbers(answer).len();
        let counted: usize = line
            .split(' ')
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or("no count")?;
        assert_eq!(numbers(&again).len(), shown + counted, "{line}");
    }
    let one = s.list("bo", dir, &["--limit", "5"])?;
    assert_eq!(
        last_line(&one),
        "1 more; show more with: kioku list --saved --drawer motos --limit 6"
    );
    let exact = s.list("bo", dir, &["--limit", "6"])?;
    assert!(!last_line(&exact).contains("more;"), "{exact:?}");
    for bad in ["0", "-1", "x", "1001"] {
        s.refused("bo", 2, &["list", "--saved", "--limit", bad])?;
    }
    // the limit that the line gives never goes over the greatest one the command takes
    s.world.sandbox.raw()?.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1100) \
         INSERT INTO memory (drawer, kind, title, body, owner) \
         SELECT 'motos', 'lesson', 'Bulk ' || i, 'Body.', 'ana' FROM n",
    )?;
    let huge = s.list("bo", dir, &["--limit", "2"])?;
    assert_eq!(
        last_line(&huge),
        "1104 more; show more with: kioku list --saved --drawer motos --limit 1000"
    );
    Ok(())
}

// the default number is the one of `kioku list`: thirty.
#[test]
fn the_default_is_thirty_like_the_other_lists() -> Res<()> {
    let w = world()?;
    for n in 0..32 {
        let title = format!("Note number {n}");
        save(&w, "ana", Some(&w.bikes), &["--", &title, "Body."])?;
    }
    let out = go(
        &w.sandbox,
        Some("bo"),
        Some(&w.bikes),
        0,
        &["list", "--saved"],
    )?;
    assert_eq!(numbers(&out).len(), 30, "{out:?}");
    assert_eq!(
        last_line(&out),
        "2 more; show more with: kioku list --saved --drawer bikes --limit 32"
    );
    Ok(())
}

// when there is none, it says so in one line, after the head.
#[test]
fn an_empty_place_says_so_in_one_line() -> Res<()> {
    let s = saved()?;
    let old = s.world.sandbox.house().join("clients-old").join("yard");
    let none = s.list("bo", Some(&old), &[])?;
    assert_eq!(none.stdout.lines().count(), 2, "{none:?}");
    assert_eq!(
        first_line(&none),
        "drawer old: current memories, newest first"
    );
    assert_eq!(last_line(&none), "none; look in every drawer with --all");
    let none_all = s.list("bo", None, &["--all", "--since", "2999-01-01"])?;
    assert_eq!(last_line(&none_all), "none");
    Ok(())
}

// outside a drawer and with no option it exits with 1 and names `--drawer` and `--all`.
#[test]
fn outside_a_drawer_it_asks_for_a_place() -> Res<()> {
    let s = saved()?;
    let outside = s.world.sandbox.outside();
    let out = go(
        &s.world.sandbox,
        Some("bo"),
        Some(&outside),
        1,
        &["list", "--saved"],
    )?;
    let said = out.all();
    assert!(
        said.contains("--drawer") && said.contains("--all"),
        "{out:?}"
    );
    s.list("bo", Some(&outside), &["--all"])?;
    s.list("bo", Some(&outside), &["--drawer", "motos"])?;
    Ok(())
}

// it goes alone, or with `--since`, `--drawer`, `--all` and `--limit`: any other filter of `kioku list` exits with 2 and
// says so; `--since` without `--saved` exits with 2.
#[test]
fn every_other_mix_exits_with_2() -> Res<()> {
    let s = saved()?;
    let others: [&[&str]; 17] = [
        &["--open"],
        &["--active"],
        &["--parked"],
        &["--closed"],
        &["--ready"],
        &["--by", "ana"],
        &["--ideas"],
        &["--today"],
        &["--old-decision"],
        &["--for-owner"],
        &["--no-live-children"],
        &["--stale-decision"],
        &["--areas"],
        &["--drawers"],
        &["--drawer", "motos", "--all"],
        &["loose"],
        &["--task", "x"],
    ];
    for extra in others {
        let mut args = vec!["list", "--saved"];
        args.extend_from_slice(extra);
        let out = s.refused("bo", 2, &args)?;
        assert!(!out.stderr.is_empty(), "{extra:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{extra:?}: {out:?}");
    }
    let alone = s.refused("bo", 2, &["list", "--since", "2031-02-07"])?;
    assert!(alone.stderr.contains("--saved"), "{alone:?}");
    s.refused(
        "bo",
        2,
        &["list", "--drawer", "motos", "--since", "2031-02-07"],
    )?;
    s.refused("bo", 2, &["search", "--saved", "x"])?;
    s.refused("bo", 2, &["search", "--since", "2031-02-07", "x"])?;
    s.refused("bo", 2, &["brief", "--saved"])?;
    s.refused("bo", 2, &["list", "--saved", "--since"])?;
    s.refused(
        "bo",
        2,
        &[
            "list",
            "--saved",
            "--since",
            "2031-02-07",
            "--since",
            "2031-02-08",
        ],
    )?;
    Ok(())
}

// the foot of the opening names the command next to the ones it already names, in a line within the width of the opening,
// whether the opening is of a drawer, of every drawer or of no drawer.
#[test]
fn the_foot_of_the_opening_names_the_command() -> Res<()> {
    let s = saved()?;
    let outside = s.world.sandbox.outside();
    for (dir, args) in [
        (Some(s.world.motos.clone()), vec!["brief"]),
        (None, vec!["brief", "--all"]),
        (Some(outside), vec!["brief"]),
    ] {
        let out = go(&s.world.sandbox, Some("bo"), dir.as_deref(), 0, &args)?;
        let foot = last_line(&out);
        assert_eq!(
            foot,
            "kioku search <words> | kioku thing <name> | kioku show <number> | kioku list --saved | the rules live in the papers"
        );
        assert!(foot.encode_utf16().count() <= 160, "{foot}");
    }
    Ok(())
}

// a worker may run it, and it writes nothing: after every form, every row of the database is as it was.
#[test]
fn a_worker_may_run_it_and_it_writes_nothing() -> Res<()> {
    let s = saved()?;
    let before = looks::whole_house(&s.world.sandbox)?;
    for args in [
        vec!["list", "--saved", "--drawer", "motos"],
        vec!["list", "--saved", "--all", "--limit", "2"],
        vec![
            "list",
            "--saved",
            "--drawer",
            "motos",
            "--since",
            "2031-02-07",
        ],
    ] {
        let out = go(&s.world.sandbox, Some("wil"), None, 0, &args)?;
        assert!(!numbers(&out).is_empty(), "{args:?}: {out:?}");
    }
    let own = s.list("kai", None, &["--drawer", "personal"])?;
    assert!(!numbers(&own).is_empty(), "{own:?}");
    for who in ["ana", "tim"] {
        s.list(who, Some(&s.world.motos), &[])?;
    }
    let after = looks::whole_house(&s.world.sandbox)?;
    assert_eq!(before, after);
    Ok(())
}
