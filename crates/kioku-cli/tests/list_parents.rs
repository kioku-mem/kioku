//! `kioku list --parents`: every line of a list of tasks that has a parent says `child of <id>` right after its state,
//! in every form of the list, and without the option the lists are what they were.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/placing.rs"]
mod placing;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use looks::{task, tied};
use placing::open_in;
use std::error::Error;
use tasks::{opened_id, ready, said, take};

const STATES: [&str; 4] = ["open", "active", "parked", "closed"];

fn fields(line: &str) -> Vec<&str> {
    line.split(" | ").collect()
}

/// The id of a line that is a task: its second field is a state.
fn task_id(line: &str) -> Option<&str> {
    let all = fields(line);
    let first = all.first().filter(|first| !first.contains(' '))?;
    all.get(1).filter(|state| STATES.contains(state))?;
    Some(first)
}

/// The id after `child of ` in the third field of a task line.
fn child_of(line: &str) -> Option<String> {
    fields(line)
        .get(2)
        .and_then(|field| field.strip_prefix("child of "))
        .map(str::to_owned)
}

fn parent_in_database(
    sandbox: &Sandbox,
    id: &str,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    Ok(sandbox
        .raw()?
        .query_row("SELECT parent FROM task WHERE id = ?1", [id], |row| {
            row.get(0)
        })?)
}

/// What a list says with `--parents` taken out: the field of each line and the option of the line that counts the rest.
fn without_parents(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = if task_id(line).is_some() && child_of(line).is_some() {
            let mut all = fields(line);
            all.remove(2);
            all.join(" | ")
        } else {
            line.replace("show more with --parents --limit", "show more with --limit")
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Lists in one form with and without the option as `agent`, and checks every line against the database and the
/// text against the plain list; returns how many task lines have a parent and how many do not.
fn check(
    world: &World,
    agent: &str,
    form: &[&str],
) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let plain = listing(world, agent, form)?;
    let mut with = form.to_vec();
    with.push("--parents");
    let parented = listing(world, agent, &with)?;
    assert_eq!(
        without_parents(&parented.stdout),
        plain.stdout,
        "{form:?} as {agent}"
    );
    let (mut yes, mut no) = (0_usize, 0_usize);
    for line in parented.stdout.lines() {
        let Some(id) = task_id(line) else { continue };
        let want = parent_in_database(&world.sandbox, id)?;
        assert_eq!(child_of(line), want, "{form:?} as {agent}: {line}");
        if want.is_some() {
            yes = yes.saturating_add(1);
        } else {
            no = no.saturating_add(1);
        }
    }
    Ok((yes, no))
}

// P1, P2: in every form that lists tasks, a line says its parent right after its state when it has one and says
// nothing when it has none, and the form lists both kinds; the rest of the text is the plain list.
#[test]
fn every_form_of_the_list_says_the_parent_of_the_tasks_that_have_one() -> TestResult {
    let world = world()?;
    for form in forms() {
        let (yes, no) = check(&world, "ana", &form)?;
        assert!(yes > 0, "{form:?} lists no task with a parent");
        if !form.contains(&"--ideas") {
            assert!(no > 0, "{form:?} lists no task without a parent");
        }
    }
    Ok(())
}

// P1: the parent is the direct one, whatever its state, its kind or its drawer, and the field comes after the state.
#[test]
fn the_parent_is_the_direct_one_whatever_its_state_kind_or_drawer() -> TestResult {
    let w = world()?;
    let out = listing(&w, "ana", &["list", "--all", "--limit", "100", "--parents"])?;
    let has = |line: String| out.stdout.lines().any(|found| found.starts_with(&line));
    assert!(has(format!(
        "{} | open | child of {} | Kid open",
        w.kid_open, w.top
    )));
    assert!(has(format!(
        "{} | active | child of {} | Bo kid",
        w.bo_kid, w.top
    )));
    assert!(has(format!(
        "{} | parked | child of {} | Kid parked",
        w.kid_parked, w.top
    )));
    assert!(has(format!(
        "{} | open | child of {} | Heir of the old",
        w.heir, w.old
    )));
    assert!(has(format!(
        "{} | open | child of {} | Under the area",
        w.under_area, w.area
    )));
    assert!(has(format!(
        "{} | open | child of {} | Release",
        w.release, w.top
    )));
    assert!(has(format!("{} | open | Solo open", w.solo_open)));
    assert!(has(format!("{} | open | App solo", w.app_solo)));
    let closed = listing(&w, "ana", &["list", "--closed", "--parents"])?;
    assert!(
        closed.stdout.lines().any(|line| line.starts_with(&format!(
            "{} | closed | child of {} | Kid closed",
            w.kid_closed, w.top
        ))),
        "{closed:?}"
    );
    let ideas = listing(&w, "ana", &["list", "--ideas", "--parents"])?;
    let line = ideas.stdout.lines().find(|l| l.starts_with(&w.idea));
    let root = parent_in_database(&w.sandbox, &w.idea)?;
    assert_eq!(line.and_then(child_of), root, "{ideas:?}");
    Ok(())
}

// P1: every task of the house says the parent it was opened or moved under, and no other.
#[test]
fn every_task_says_the_parent_it_hangs_from() -> TestResult {
    let w = world()?;
    let mut lines = Vec::new();
    for form in [&["--all"][..], &["--closed", "--all"]] {
        let mut args = vec!["list", "--limit", "100", "--parents"];
        args.extend(form);
        lines.extend(listing(&w, "ana", &args)?.stdout.lines().map(str::to_owned));
    }
    let top = Some(w.top.as_str());
    let old = Some(w.old.as_str());
    let area = Some(w.area.as_str());
    for (id, want) in [
        (&w.top, None),
        (&w.solo_open, None),
        (&w.solo_active, None),
        (&w.solo_parked, None),
        (&w.solo_closed, None),
        (&w.kid_open, top),
        (&w.kid_parked, top),
        (&w.kid_closed, top),
        (&w.bo_solo, None),
        (&w.bo_kid, top),
        (&w.old, None),
        (&w.heir, old),
        (&w.under_area, area),
        (&w.release, top),
        (&w.app_solo, None),
        (&w.owner_solo, None),
        (&w.owner_kid, top),
        (&w.stale_solo, None),
        (&w.stale_kid, top),
    ] {
        let line = lines.iter().find(|line| task_id(line) == Some(id));
        let got = line.and_then(|line| child_of(line));
        assert_eq!(got.as_deref(), want, "{id}: {line:?}");
        assert!(line.is_some(), "{id} is in no list");
    }
    Ok(())
}

// P3: the option can come before or after the others, and a repeated one is the same as one.
#[test]
fn the_option_goes_anywhere_among_the_others() -> TestResult {
    let w = world()?;
    let first = listing(&w, "ana", &["list", "--parents", "--parked", "--all"])?;
    let second = listing(&w, "ana", &["list", "--parked", "--all", "--parents"])?;
    let third = listing(
        &w,
        "ana",
        &["list", "--parents", "--all", "--parked", "--parents"],
    )?;
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.stdout, third.stdout);
    assert!(first.stdout.contains(" | child of "), "{first:?}");
    Ok(())
}

// P4: the parent of a line is the one that `kioku show` tells to the same agent, for every task of the list, and an
// agent tied to a drawer lists only its tasks.
#[test]
fn the_parent_is_the_one_that_show_tells_to_whoever_asks() -> TestResult {
    let w = world()?;
    for agent in ["ana", "bo", "wil", "tia"] {
        let out = listing(&w, agent, &["list", "--all", "--limit", "100", "--parents"])?;
        let mut seen = 0;
        for line in out.stdout.lines() {
            let Some(id) = task_id(line) else { continue };
            let card = listing(&w, agent, &["show", id])?;
            let shown = card
                .stdout
                .lines()
                .find_map(|l| l.strip_prefix("parent: "))
                .and_then(|rest| rest.split(' ').next())
                .map(str::to_owned);
            assert_eq!(child_of(line), shown, "{agent}: {line}");
            seen += 1;
        }
        assert!(seen > 0, "{agent} listed nothing");
        if agent == "tia" {
            let tied = out.stdout.lines().filter_map(task_id).count();
            assert_eq!(tied, 2, "{out:?}");
            assert!(!out.stdout.contains(&w.solo_open), "{out:?}");
            assert!(
                out.stdout
                    .contains(&format!("{} | open | child of {}", w.release, w.top)),
                "{out:?}"
            );
        }
    }
    Ok(())
}

// P5: the line of the tasks that did not fit repeats the option in the command it gives, in every form that has it.
#[test]
fn the_line_of_what_is_missing_repeats_the_option() -> TestResult {
    let w = world()?;
    for form in [
        &["list", "--limit", "2"][..],
        &["list", "--ready", "--limit", "2"],
        &["list", "--all", "--limit", "3"],
        &["list", "--closed", "--limit", "1"],
    ] {
        let plain = listing(&w, "ana", form)?;
        let mut with = form.to_vec();
        with.push("--parents");
        let parented = listing(&w, "ana", &with)?;
        let wanted = |text: &str| {
            text.lines()
                .find(|line| line.contains("more; show more with"))
                .map(str::to_owned)
        };
        let before = wanted(&plain.stdout).unwrap_or_default();
        assert!(
            before.ends_with("show more with --limit <n>"),
            "{form:?}: {before}"
        );
        let after = wanted(&parented.stdout).unwrap_or_default();
        assert!(
            after.ends_with("show more with --parents --limit <n>"),
            "{form:?}: {after}"
        );
    }
    Ok(())
}

// P2: with --saved and with --areas it is refused with 2 and the line names the option; with --drawers, which goes
// alone, it is refused with 2 and the line says so. Nothing is written.
#[test]
fn the_forms_that_do_not_list_tasks_refuse_the_option_with_two() -> TestResult {
    let w = world()?;
    for (form, said) in [
        (&["list", "--saved", "--parents"][..], "--parents"),
        (
            &["list", "--saved", "--since", "2031-02-07", "--parents"],
            "--parents",
        ),
        (&["list", "--areas", "--parents"], "--parents"),
        (&["list", "--drawers", "--parents"], "goes alone"),
    ] {
        let out = looks::read(&w.sandbox, "ana", 2, form)?;
        assert!(out.stdout.is_empty(), "{form:?}: {out:?}");
        assert!(out.stderr.contains(said), "{form:?}: {out:?}");
    }
    Ok(())
}

// P2: no other command takes the option: it exits with 2 (1 for `kioku hook`, which a platform may stop on a 2), writes
// nothing and changes nothing, as an option that a command does not have always did.
#[test]
fn no_other_command_takes_the_option() -> TestResult {
    let w = world()?;
    for command in [
        &["show", "1"][..],
        &["search", "crane"],
        &["brief"],
        &["history", "1"],
        &["health"],
        &["idle"],
        &["duplicates"],
        &["review"],
        &["ladder"],
        &["session", "show"],
        &["take", &w.top],
        &["open", "--why", "x", "Another"],
        &["note", &w.top, "x"],
        &["admin", "doctor"],
        &["hook", "claude-code", "session-start"],
    ] {
        let mut words = command.to_vec();
        words.push("--parents");
        let code = if words.first() == Some(&"hook") { 1 } else { 2 };
        let out = looks::read(&w.sandbox, "ana", code, &words)?;
        assert!(out.stdout.is_empty(), "{words:?}: {out:?}");
        assert!(out.stderr.starts_with("kioku: "), "{words:?}: {out:?}");
    }
    Ok(())
}

// P6: listing with the option writes nothing, and a worker runs it and sees what an agent sees.
#[test]
fn listing_with_the_option_writes_nothing_and_a_worker_can_run_it() -> TestResult {
    let w = world()?;
    for form in forms() {
        let mut with = form.clone();
        with.push("--parents");
        let by_ana = looks::read(&w.sandbox, "ana", 0, &with)?;
        let by_worker = looks::read(&w.sandbox, "wil", 0, &with)?;
        assert_eq!(by_ana.stdout, by_worker.stdout, "{with:?}");
    }
    Ok(())
}

// ---- the house that the tests read ----

/// The ids of the world, by what each task is.
struct World {
    sandbox: Sandbox,
    top: String,
    solo_open: String,
    solo_active: String,
    solo_parked: String,
    solo_closed: String,
    kid_open: String,
    kid_parked: String,
    kid_closed: String,
    bo_solo: String,
    bo_kid: String,
    old: String,
    heir: String,
    area: String,
    under_area: String,
    release: String,
    app_solo: String,
    owner_solo: String,
    owner_kid: String,
    stale_solo: String,
    stale_kid: String,
    idea: String,
}

fn close(sandbox: &Sandbox, agent: &str, id: &str) -> Result<(), Box<dyn Error>> {
    take(sandbox, agent, id)?;
    said(
        sandbox,
        agent,
        0,
        &["close", id, "--abandoned", "--reason", "Not needed"],
    )?;
    Ok(())
}

fn park(sandbox: &Sandbox, agent: &str, id: &str) -> Result<(), Box<dyn Error>> {
    take(sandbox, agent, id)?;
    said(sandbox, agent, 0, &["park", id, "--note", "Waiting"])?;
    Ok(())
}

/// A task of the owner, under `parent` when it is not empty.
fn for_owner(sandbox: &Sandbox, parent: &str, title: &str) -> Result<String, Box<dyn Error>> {
    let mut args = vec!["open", "--for", "owner", "--why", "x"];
    if !parent.is_empty() {
        args.extend(["--parent", parent]);
    }
    args.extend(["--", title]);
    Ok(opened_id(&said(sandbox, "ana", 0, &args)?))
}

/// Two tasks that come from a decision that was replaced, the second under `parent`.
fn stale(sandbox: &Sandbox, parent: &str) -> Result<(String, String), Box<dyn Error>> {
    let saved = said(
        sandbox,
        "ana",
        0,
        &[
            "save",
            "--kind",
            "decision",
            "--",
            "Use the old crane",
            "A body",
        ],
    )?;
    let number = saved
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .ok_or("no number")?
        .to_owned();
    let from = |title: &str, parent: &str| -> Result<String, Box<dyn Error>> {
        let mut args = vec!["open", "--new", "--decision", &number, "--why", "x"];
        if !parent.is_empty() {
            args.extend(["--parent", parent]);
        }
        args.extend(["--", title]);
        Ok(opened_id(&said(sandbox, "ana", 0, &args)?))
    };
    let solo = from("Stale root", "")?;
    let kid = from("Stale kid", parent)?;
    said(
        sandbox,
        "ana",
        0,
        &[
            "supersede",
            &number,
            "--reason",
            "It changed",
            "--",
            "Use the new crane",
            "A new body",
        ],
    )?;
    Ok((solo, kid))
}

/// A house with `ana`, `bo`, the worker `wil`, the drawer `app` and an agent `tia` tied to it.
fn world() -> Result<World, Box<dyn Error>> {
    let (sandbox, _app) = ready()?;
    tied(&sandbox, "tia", &["app"])?;
    let new = |parent: &str, title: &str| task(&sandbox, "ana", "", parent, title);
    let top = new("", "Top work")?;
    let solo_open = new("", "Solo open")?;
    let solo_active = new("", "Solo active")?;
    let solo_parked = new("", "Solo parked")?;
    let solo_closed = new("", "Solo closed")?;
    let kid_open = new(&top, "Kid open")?;
    let kid_parked = new(&top, "Kid parked")?;
    let kid_closed = new(&top, "Kid closed")?;
    let bo_solo = task(&sandbox, "bo", "", "", "Bo solo")?;
    let bo_kid = task(&sandbox, "bo", "", &top, "Bo kid")?;
    park(&sandbox, "ana", &solo_parked)?;
    park(&sandbox, "ana", &kid_parked)?;
    close(&sandbox, "ana", &solo_closed)?;
    close(&sandbox, "ana", &kid_closed)?;
    park(&sandbox, "bo", &bo_solo)?;
    let old = new("", "Old parent")?;
    close(&sandbox, "ana", &old)?;
    let heir = new(&old, "Heir of the old")?;
    let area = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &["open", "--area", "Rent", "--name", "rent", "--why", "x"],
    )?);
    let under_area = new(&area, "Under the area")?;
    let release = open_in(&sandbox, "ana", "app", "Release")?;
    let app_solo = open_in(&sandbox, "ana", "app", "App solo")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "move",
            &release,
            "--to",
            &top,
            "--reason",
            "Part of the work",
        ],
    )?;
    let owner_solo = for_owner(&sandbox, "", "Pay the dock fee")?;
    let owner_kid = for_owner(&sandbox, &top, "Sign the lease")?;
    let (stale_solo, stale_kid) = stale(&sandbox, &top)?;
    for (parent, title) in [("", "Done root"), (top.as_str(), "Done mid")] {
        let mother = new(parent, title)?;
        let child = new(&mother, &format!("{title} step"))?;
        close(&sandbox, "ana", &child)?;
    }
    let idea = opened_id(&said(
        &sandbox,
        "ana",
        0,
        &["open", "--idea", "Paint the boat"],
    )?);
    take(&sandbox, "ana", &solo_active)?;
    take(&sandbox, "bo", &bo_kid)?;
    Ok(World {
        sandbox,
        top,
        solo_open,
        solo_active,
        solo_parked,
        solo_closed,
        kid_open,
        kid_parked,
        kid_closed,
        bo_solo,
        bo_kid,
        old,
        heir,
        area,
        under_area,
        release,
        app_solo,
        owner_solo,
        owner_kid,
        stale_solo,
        stale_kid,
        idea,
    })
}

/// The forms of `kioku list` that list tasks, with `--limit` wide enough for the whole world.
fn forms() -> Vec<Vec<&'static str>> {
    let wide = ["--limit", "100"];
    let mut forms: Vec<Vec<&str>> = Vec::new();
    for rest in [
        &[][..],
        &["--active"],
        &["--open"],
        &["--parked"],
        &["--closed"],
        &["--by", "bo"],
        &["--by", "ana", "--parked"],
        &["--ready"],
        &["--ideas"],
        &["--ideas", "--parked"],
        &["--today"],
        &["--for-owner"],
        &["--no-live-children"],
        &["--stale-decision"],
        &["--old-decision"],
        &["--drawer", "app"],
        &["--drawer", "home", "--open"],
        &["--all"],
        &["--all", "--closed"],
        &["--all", "--ready"],
        &["--all", "--ideas"],
        &["--all", "--today"],
    ] {
        let mut form = vec!["list"];
        form.extend(rest);
        form.extend(wide);
        forms.push(form);
    }
    forms
}

/// What an agent that lists with `args` says.
fn listing(world: &World, agent: &str, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    said(&world.sandbox, agent, 0, args)
}
