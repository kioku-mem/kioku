//! `kioku list` and the ideas: no list of work shows an idea or the parent of the ideas, and `kioku list --ideas`
//! shows only ideas, with the filters of any list.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/ideas.rs"]
mod ideas;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Sandbox, TestResult};
use ideas::{first_line, idea, listed, sorted};
use std::path::PathBuf;
use tasks::{open, ready, said, take};

struct World {
    sandbox: Sandbox,
    app: PathBuf,
    open: String,
    active: String,
    parked: String,
    closed: String,
    ana_idea: String,
    bo_idea: String,
    closed_idea: String,
    app_idea: String,
}

fn world() -> Result<World, Box<dyn std::error::Error>> {
    let (sandbox, app) = ready()?;
    let open_one = open(&sandbox, "ana", "Open lantern")?;
    let active = open(&sandbox, "ana", "Active kettle")?;
    let parked = open(&sandbox, "ana", "Parked anchor")?;
    let closed = open(&sandbox, "ana", "Closed basket")?;
    take(&sandbox, "ana", &active)?;
    take(&sandbox, "ana", &parked)?;
    said(
        &sandbox,
        "ana",
        0,
        &["park", &parked, "--note", "Waiting for rope"],
    )?;
    take(&sandbox, "ana", &closed)?;
    said(
        &sandbox,
        "ana",
        0,
        &["close", &closed, "--abandoned", "--reason", "Not needed"],
    )?;
    take(&sandbox, "ana", &active)?;
    let ana_idea = idea(&sandbox, "ana", "Quiet fan for the loft")?;
    let bo_idea = idea(&sandbox, "bo", "Pear tree by the wall")?;
    let closed_idea = idea(&sandbox, "ana", "Bees on the roof")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &closed_idea,
            "--abandoned",
            "--reason",
            "The neighbours object",
        ],
    )?;
    let made = sandbox
        .kioku(&["open", "--idea", "Cache the build"])
        .agent("ana")
        .dir(&app)
        .run()?;
    let app_idea = tasks::opened_id(&made);
    Ok(World {
        sandbox,
        app,
        open: open_one,
        active,
        parked,
        closed,
        ana_idea,
        bo_idea,
        closed_idea,
        app_idea,
    })
}

fn sorted_of(ids: &[&String]) -> Vec<String> {
    let mut found: Vec<String> = ids.iter().map(|id| (*id).clone()).collect();
    found.sort();
    found
}

// the list of work, with no filter and with each one, with every drawer and with one drawer, shows no idea and no
// parent of the ideas.
#[test]
fn no_list_of_work_shows_an_idea_or_its_parent() -> TestResult {
    let w = world()?;
    let s = &w.sandbox;
    let plain = said(s, "ana", 0, &["list"])?;
    assert_eq!(
        sorted(&plain),
        sorted_of(&[&w.open, &w.active, &w.parked]),
        "{plain:?}"
    );
    for (args, want) in [
        (vec!["list", "--open"], vec![&w.open]),
        (vec!["list", "--active"], vec![&w.active]),
        (vec!["list", "--parked"], vec![&w.parked]),
        (vec!["list", "--closed"], vec![&w.closed]),
        (vec!["list", "--by", "ana"], vec![&w.active, &w.parked]),
        (vec!["list", "--all"], vec![&w.open, &w.active, &w.parked]),
    ] {
        let out = said(s, "ana", 0, &args)?;
        assert_eq!(sorted(&out), sorted_of(&want), "{args:?}: {out:?}");
        assert!(!out.stdout.contains("Ideas of"), "{args:?}: {out:?}");
    }
    let none = said(s, "ana", 0, &["list", "--by", "bo"])?;
    assert!(
        listed(&none).is_empty() && none.stdout.contains("none"),
        "{none:?}"
    );
    let app = said(s, "ana", 0, &["list", "--drawer", "app"])?;
    assert!(
        listed(&app).is_empty() && !app.stdout.contains("Ideas of"),
        "{app:?}"
    );
    // the parent is a task of the base, and the lists leave it out whatever its state
    assert_eq!(
        tasks::count(
            s,
            "SELECT count(*) FROM task WHERE title LIKE 'Ideas of %' AND idea = 2"
        )?,
        2
    );
    Ok(())
}

// `list --ideas` shows the ideas alone, with the line of a task, held and with its note, and the filters of any
// list, and never the parent.
#[test]
fn list_ideas_shows_only_the_ideas_with_the_filters_of_any_list() -> TestResult {
    let w = world()?;
    let s = &w.sandbox;
    let out = said(s, "ana", 0, &["list", "--ideas"])?;
    assert_eq!(
        sorted(&out),
        sorted_of(&[&w.ana_idea, &w.bo_idea]),
        "{out:?}"
    );
    assert!(
        out.stdout.lines().any(|line| line
            == format!(
                "{} | parked | Quiet fan for the loft | held by ana | note: idea",
                w.ana_idea
            )),
        "{out:?}"
    );
    assert!(!out.stdout.contains("Ideas of"), "{out:?}");
    let head = first_line(&out);
    assert!(head.starts_with("drawer home:"), "{head}");
    assert!(
        !head.contains("--ideas") && head.contains("--today") && head.contains("--closed"),
        "{head}"
    );
    for (args, want) in [
        (vec!["list", "--ideas", "--by", "bo"], vec![&w.bo_idea]),
        (
            vec!["list", "--ideas", "--parked"],
            vec![&w.ana_idea, &w.bo_idea],
        ),
        (vec!["list", "--ideas", "--closed"], vec![&w.closed_idea]),
        (
            vec!["list", "--ideas", "--all"],
            vec![&w.ana_idea, &w.bo_idea, &w.app_idea],
        ),
        (
            vec!["list", "--ideas", "--drawer", "app"],
            vec![&w.app_idea],
        ),
    ] {
        let found = said(s, "ana", 0, &args)?;
        assert_eq!(sorted(&found), sorted_of(&want), "{args:?}: {found:?}");
    }
    for args in [
        ["list", "--ideas", "--active"],
        ["list", "--ideas", "--open"],
    ] {
        let none = said(s, "ana", 0, &args)?;
        assert!(
            none.stdout.contains("none") && listed(&none).is_empty(),
            "{none:?}"
        );
    }
    let all = said(s, "ana", 0, &["list", "--ideas", "--all"])?;
    assert!(
        all.stdout
            .lines()
            .any(|line| line.starts_with(&w.app_idea) && line.contains("drawer app")),
        "{all:?}"
    );
    assert!(first_line(&all).starts_with("every drawer:"), "{all:?}");
    // work and tasks stay out of it
    for id in [&w.open, &w.active, &w.parked, &w.closed] {
        assert!(!out.stdout.contains(id.as_str()), "{id}: {out:?}");
    }
    Ok(())
}

// the limit, the empty list and the combination of two states work as in any list, and the empty one says how to
// write an idea.
#[test]
fn list_ideas_has_its_limit_its_none_and_its_refusals() -> TestResult {
    let w = world()?;
    let s = &w.sandbox;
    let out = said(s, "ana", 0, &["list", "--ideas", "--limit", "1"])?;
    assert_eq!(listed(&out).len(), 1, "{out:?}");
    assert!(
        out.stdout.contains("1 more") && out.stdout.contains("--limit"),
        "{out:?}"
    );
    s.add_drawer("old", "projects/old")?;
    let empty = said(s, "ana", 0, &["list", "--ideas", "--drawer", "old"])?;
    assert!(
        empty.stdout.contains("none") && empty.stdout.contains("open --idea"),
        "{empty:?}"
    );
    said(s, "ana", 2, &["list", "--ideas", "--open", "--closed"])?;
    said(
        s,
        "ana",
        2,
        &["list", "--ideas", "--all", "--drawer", "app"],
    )?;
    let unknown = said(s, "ana", 1, &["list", "--ideas", "--by", "nobody"])?;
    assert!(unknown.stderr.contains("nobody"), "{unknown:?}");
    let outside = s
        .kioku(&["list", "--ideas"])
        .agent("ana")
        .dir(&s.outside())
        .run()?;
    assert_eq!(outside.code, 1, "{outside:?}");
    assert!(outside.stderr.contains("--drawer"), "{outside:?}");
    Ok(())
}

// the personal drawer is not in the list of every drawer, ideas included; the one who may write there sees its
// ideas; a worker reads, and an agent tied to other drawers is refused.
#[test]
fn list_ideas_leaves_the_personal_drawer_out_and_reads_for_a_worker() -> TestResult {
    let w = world()?;
    let s = &w.sandbox;
    let private = said(
        s,
        "kai",
        0,
        &[
            "open",
            "--drawer",
            "personal",
            "--idea",
            "A private thought",
        ],
    )?;
    let id = tasks::opened_id(&private);
    let all = said(s, "ana", 0, &["list", "--ideas", "--all"])?;
    assert!(
        !all.stdout.contains(&id) && !all.stdout.contains("private"),
        "{all:?}"
    );
    let own = said(s, "kai", 0, &["list", "--ideas", "--drawer", "personal"])?;
    assert_eq!(listed(&own), std::slice::from_ref(&id), "{own:?}");
    let plain = said(s, "kai", 0, &["list", "--drawer", "personal"])?;
    assert!(
        listed(&plain).is_empty() && !plain.stdout.contains("Ideas of"),
        "{plain:?}"
    );
    let by_worker = said(s, "wil", 0, &["list", "--ideas"])?;
    assert!(by_worker.stdout.contains(&w.ana_idea), "{by_worker:?}");
    let tied = s
        .kioku(&["admin", "agent", "add", "tia", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let refused = said(s, "tia", 1, &["list", "--ideas"])?;
    assert!(refused.stderr.contains("tied"), "{refused:?}");
    let in_app = s
        .kioku(&["list", "--ideas"])
        .agent("tia")
        .dir(&w.app)
        .run()?;
    assert_eq!(
        listed(&in_app),
        std::slice::from_ref(&w.app_idea),
        "{in_app:?}"
    );
    Ok(())
}

// what a person writes comes in and out as data: a line break in the text of an idea shows escaped and does not
// pretend to be another line.
#[test]
fn the_text_of_an_idea_is_data() -> TestResult {
    let (sandbox, _) = ready()?;
    let id = idea(&sandbox, "ana", "Odd\nfake | ana | opened")?;
    let list = said(&sandbox, "ana", 0, &["list", "--ideas"])?;
    assert!(
        list.stdout.lines().all(|line| !line.starts_with("fake")),
        "{list:?}"
    );
    assert!(list.stdout.contains("Odd\\nfake"), "{list:?}");
    let card = said(&sandbox, "ana", 0, &["show", &id])?;
    assert!(
        card.stdout.lines().all(|line| !line.starts_with("fake")),
        "{card:?}"
    );
    Ok(())
}

// a closed idea leaves the list of ideas and is found with --closed; a reopened one is open and in the list of
// ideas, and neither of them is ever in the list of work.
#[test]
fn an_idea_closed_or_reopened_stays_with_the_ideas() -> TestResult {
    let (sandbox, _) = ready()?;
    let parrot = idea(&sandbox, "ana", "Teach the parrot to whistle")?;
    said(
        &sandbox,
        "ana",
        0,
        &[
            "close",
            &parrot,
            "--abandoned",
            "--reason",
            "The parrot refuses",
        ],
    )?;
    let none = said(&sandbox, "ana", 0, &["list", "--ideas"])?;
    assert!(
        none.stdout.contains("none") && listed(&none).is_empty(),
        "{none:?}"
    );
    let shut = said(&sandbox, "ana", 0, &["list", "--ideas", "--closed"])?;
    assert_eq!(listed(&shut), std::slice::from_ref(&parrot), "{shut:?}");
    let work = said(&sandbox, "ana", 0, &["list", "--closed"])?;
    assert!(listed(&work).is_empty(), "{work:?}");
    said(
        &sandbox,
        "ana",
        0,
        &["reopen", &parrot, "--reason", "The parrot relented"],
    )?;
    assert!(listed(&said(&sandbox, "ana", 0, &["list"])?).is_empty());
    let ideas = said(&sandbox, "ana", 0, &["list", "--ideas"])?;
    assert!(
        ideas.stdout.contains(&format!("{parrot} | open | ")),
        "{ideas:?}"
    );
    Ok(())
}
