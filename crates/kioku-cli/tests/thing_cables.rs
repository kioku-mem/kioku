//! The cables of `kioku thing`: they come between the aliases and the memories, one header for each kind and way, one line for each
//! union, state and origin set, in a fixed order, and only the ones that the viewer sees.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Res, Seeing};

const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%fZ', 'now')";

fn cable(
    house: &Seeing,
    (from, kind, to, state): (&str, &str, &str, &str),
    memory: i64,
    agent: &str,
) -> TestResult {
    house.sql(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) VALUES ({from}, '{kind}', {to}, '{state}', {memory}, \
         (SELECT substr(body, 1, 12) FROM memory WHERE id = {memory}), (SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}), '{agent}')"
    ))
}

fn paper_cable(house: &Seeing, (from, kind, to, state): (&str, &str, &str, &str)) -> TestResult {
    house.sql(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({from}, '{kind}', {to}, '{state}', 'plan.md', 'a phrase of the paper', '2026-06-10', 'pat')"
    ))
}

fn day_of(house: &Seeing, memory: i64) -> Res<String> {
    house.cell(&format!(
        "SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}"
    ))
}

fn retire(house: &Seeing, cable: i64) -> TestResult {
    house.sql(&format!(
        "UPDATE cable SET retired_at = {NOW}, retired_by = 'bo' WHERE id = {cable}"
    ))
}

fn deny(house: &Seeing, cable: i64, memory: i64) -> TestResult {
    house.sql(&format!(
        "UPDATE cable SET retired_at = {NOW}, retired_by = 'bo', retired_from = {memory}, \
         retired_phrase = (SELECT substr(body, 1, 12) FROM memory WHERE id = {memory}) WHERE id = {cable}"
    ))
}

fn out_of(house: &Seeing, agent: &str, args: &[&str]) -> Res<String> {
    Ok(house.shows(agent, "app", args)?.stdout)
}

// seven cables of one thing: the lines go under a header for each kind and way, between the aliases and the memories; first the
// flow, the papers, the channels, the people and the agents, in the middle everything else, last the programs and the data.
#[test]
fn a_thing_shows_its_cables_grouped_by_kind_and_way_in_order() -> TestResult {
    let house = Seeing::new()?;
    let memory = house.save("bo", "app", "Line notes")?;
    let day = day_of(&house, memory)?;
    let ids = [
        ("Alpha Unit", "machine"),
        ("Beta Unit", "machine"),
        ("Gamma Data", "data"),
        ("Plan Sheet", "paper"),
        ("Night Shift", "person"),
        ("Dispatch Flow", "flow"),
        ("Loose Rig", ""),
    ]
    .iter()
    .map(|(name, kind)| house.thing("app", name, &name.to_lowercase(), kind, "bo"))
    .collect::<Result<Vec<_>, _>>()?;
    let [a, b, g, plan, shift, flow, rig] = ids.as_slice() else {
        return Err("seven things".into());
    };
    house.alias(a, "The Alpher", "the alpher", None)?;
    cable(&house, (a, "uses", b, "done"), memory, "bo")?;
    cable(&house, (a, "produces", g, "done"), memory, "bo")?;
    cable(&house, (shift, "uses", a, "decided"), memory, "bo")?;
    cable(&house, (flow, "leads_to", a, "trial"), memory, "bo")?;
    paper_cable(&house, (plan, "marks", a, "done"))?;
    cable(&house, (a, "uses", g, "decided"), memory, "bo")?;
    cable(&house, (rig, "works_with", a, "done"), memory, "bo")?;
    house.mention(memory, a)?;
    let out = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    let expected = format!(
        "thing Alpha Unit | machine | drawer app
aliases: The Alpher
cables (7):
  uses Alpha Unit:
    Night Shift (person) | decided | {day} | #{memory}
  leads_to Alpha Unit:
    Dispatch Flow (flow) | trial | {day} | #{memory}
  marks Alpha Unit:
    Plan Sheet (paper) | done | 2026-06-10 | paper plan.md
  Alpha Unit uses:
    Beta Unit (machine) | done | {day} | #{memory}
    Gamma Data (data) | decided | {day} | #{memory}
  works_with Alpha Unit:
    Loose Rig (no kind) | done | {day} | #{memory}
  Alpha Unit produces:
    Gamma Data (data) | done | {day} | #{memory}
memories (1):
  #{memory} | {day} | drawer app | Line notes
"
    );
    assert_eq!(out, expected);
    for agent in ["wil", "pat", "tia"] {
        assert_eq!(
            out_of(&house, agent, &["Alpha Unit", "--drawer", "app"])?,
            expected,
            "{agent}"
        );
    }
    assert_eq!(
        out_of(
            &house,
            "bo",
            &["Alpha Unit", "--drawer", "app", "--all-cables"]
        )?,
        expected
    );
    assert_eq!(
        out_of(
            &house,
            "bo",
            &["--all-cables", "--drawer", "app", "Alpha Unit"]
        )?,
        expected
    );
    let other = out_of(&house, "bo", &["Beta Unit", "--drawer", "app"])?;
    assert!(
        other.contains(&format!(
            "cables (1):\n  uses Beta Unit:\n    Alpha Unit (machine) | done | {day} | #{memory}\n"
        )),
        "{other}"
    );
    let by_alias = out_of(&house, "bo", &["the alpher", "--drawer", "app"])?;
    assert_eq!(by_alias, expected);
    Ok(())
}

// a thing with no cable has the line that says so, with no header.
#[test]
fn a_thing_with_no_cable_says_none() -> TestResult {
    let house = Seeing::new()?;
    house.thing("app", "Lone Unit", "lone unit", "machine", "bo")?;
    let out = out_of(&house, "bo", &["Lone Unit", "--drawer", "app"])?;
    assert_eq!(
        out,
        "thing Lone Unit | machine | drawer app\ncables: none\nmemories: none\n"
    );
    Ok(())
}

// the same union said by several origins is one line with the newest origin and how many more; a state apart is another line;
// an origin that no longer holds is marked; a paper is one more origin; the union the other way round is another union.
#[test]
fn the_same_union_of_several_origins_is_one_line() -> TestResult {
    let house = Seeing::new()?;
    let a = house.thing("app", "Alpha Unit", "alpha unit", "machine", "bo")?;
    let b = house.thing("app", "Beta Unit", "beta unit", "machine", "bo")?;
    let mut memories = Vec::new();
    for title in [
        "Union one",
        "Union two",
        "Union three",
        "Union four",
        "Union five",
    ] {
        memories.push(house.save("bo", "app", title)?);
    }
    let [u1, u2, u3, u4, u5] = memories.as_slice() else {
        return Err("five memories".into());
    };
    let day = day_of(&house, *u1)?;
    cable(&house, (&a, "uses", &b, "done"), *u1, "bo")?;
    cable(&house, (&a, "uses", &b, "done"), *u2, "tia")?;
    cable(&house, (&a, "uses", &b, "done"), *u3, "bo")?;
    cable(&house, (&a, "uses", &b, "trial"), *u1, "bo")?;
    cable(&house, (&a, "uses", &b, "decided"), *u4, "bo")?;
    cable(&house, (&a, "uses", &b, "decided"), *u5, "bo")?;
    let done = house.sandbox.kioku(&[
        "supersede",
        &u5.to_string(),
        "--reason",
        "the union moved on",
        "Union five again",
        "Alpha Unit feeds Beta Unit, now elsewhere",
    ]);
    assert_eq!(done.agent("bo").run()?.code, 0);
    let out = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    for line in [
        "cables (3):".to_owned(),
        "  Alpha Unit uses:".to_owned(),
        format!(
            "    Beta Unit (machine) | decided | {day} | #{u5} (superseded) (and 1 more origin)"
        ),
        format!("    Beta Unit (machine) | done | {day} | #{u3} (and 2 more origins)"),
        format!("    Beta Unit (machine) | trial | {day} | #{u1}"),
    ] {
        assert!(out.lines().any(|found| found == line), "{line}: {out}");
    }
    paper_cable(&house, (&a, "uses", &b, "done"))?;
    paper_cable(&house, (&a, "uses", &b, "decided"))?;
    cable(&house, (&b, "uses", &a, "done"), *u1, "bo")?;
    let out = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    assert!(
        out.lines()
            .any(|line| line.ends_with(&format!("| #{u3} (and 3 more origins)"))),
        "{out}"
    );
    assert!(
        out.lines()
            .any(|line| line.ends_with(&format!("| #{u5} (superseded) (and 2 more origins)"))),
        "{out}"
    );
    assert!(
        out.lines().any(|line| line == "  uses Alpha Unit:"),
        "{out}"
    );
    assert!(out.contains("cables (4):"), "{out}");
    Ok(())
}

/// Writes `count` things of the drawer app named `Spoke 000` and up, each at the end of a cable `uses` from `hub`.
fn spokes(house: &Seeing, hub: &str, memory: i64, count: usize) -> TestResult {
    house.sql(&format!(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i + 1 < {count}) \
         INSERT INTO thing (drawer, name, plain, kind, fixed, agent) \
         SELECT 'app', printf('Spoke %03d', i), printf('spoke %03d', i), 'machine', 0, 'bo' FROM n"
    ))?;
    house.sql(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, memory, phrase, said_on, agent) \
         SELECT {hub}, 'uses', id, 'done', {memory}, (SELECT substr(body, 1, 12) FROM memory WHERE id = {memory}), \
         (SELECT substr(created_at, 1, 10) FROM memory WHERE id = {memory}), 'bo' FROM thing WHERE plain LIKE 'spoke %'"
    ))
}

fn spoke_lines(out: &str) -> usize {
    out.lines()
        .filter(|line| line.starts_with("    Spoke "))
        .count()
}

// F5: every live line shows up to 300, after what is not seen is gone; with more the header and a last line say how many
// are left and how to see them, in an order that can be typed as it is; with --all-cables all show. The block of the thing
// in a search names the things on the other side up to 40 for each kind and way, then how many more.
#[test]
fn f5_a_thing_shows_its_cables_up_to_300_lines_and_a_search_names_40_per_kind() -> TestResult {
    let house = Seeing::new()?;
    let hub = house.thing("app", "Hub Unit", "hub unit", "machine", "bo")?;
    let memory = house.save("bo", "app", "Hub notes")?;
    spokes(&house, &hub, memory, 300)?;
    let whole = out_of(&house, "bo", &["Hub Unit", "--drawer", "app"])?;
    assert!(whole.contains("cables (300):\n"), "{whole}");
    assert!(!whole.contains("more cable"), "{whole}");
    assert_eq!(spoke_lines(&whole), 300);
    let last = house.thing("app", "Spoke 300", "spoke 300", "machine", "bo")?;
    cable(&house, (&hub, "uses", &last, "done"), memory, "bo")?;
    let cut = out_of(&house, "bo", &["Hub Unit", "--drawer", "app"])?;
    assert!(cut.contains("cables (301; first 300 shown):\n"), "{cut}");
    assert_eq!(spoke_lines(&cut), 300);
    let order = cut
        .lines()
        .find_map(|line| line.strip_prefix("  and 1 more cable: "))
        .ok_or("no line with the rest")?;
    assert_eq!(
        order,
        "kioku thing 'Hub Unit:machine' --drawer app --all-cables"
    );
    let words = seeing::words_of(order.strip_prefix("kioku thing ").ok_or("not an order")?);
    let args: Vec<&str> = words.iter().map(String::as_str).collect();
    let all = house.shows("bo", "outside", &args)?;
    assert!(all.stdout.contains("cables (301):\n"), "{all:?}");
    assert_eq!(spoke_lines(&all.stdout), 301);
    assert!(!all.stdout.contains("more cable"), "{all:?}");
    let found = house
        .sandbox
        .kioku(&["search", "--", "hub", "unit"])
        .agent("bo")
        .dir(&house.folder("app"))
        .run()?;
    let names = found
        .stdout
        .lines()
        .find_map(|line| line.strip_prefix("  Hub Unit uses: "))
        .ok_or("no block of the hub")?;
    let shown = names
        .strip_suffix(", and 261 more")
        .ok_or("no count of the rest")?;
    assert_eq!(shown.split(", ").count(), 40, "{names}");
    Ok(())
}

// the retired cables are not shown and are counted, after what is not seen is gone, in a line before the memories; with
// --all-cables all show, the retired ones with who retired them and when, and the memory that denied them; a thing whose cables are
// all retired says none and how many there are.
#[test]
fn the_retired_cables_are_counted_and_shown_with_all_cables() -> TestResult {
    let house = Seeing::new()?;
    let a = house.thing("app", "Alpha Unit", "alpha unit", "machine", "bo")?;
    let b = house.thing("app", "Beta Unit", "beta unit", "machine", "bo")?;
    let c = house.thing("app", "Gamma Unit", "gamma unit", "machine", "bo")?;
    let said = house.save("bo", "app", "Line notes")?;
    let denies = house.save("bo", "app", "Line denied")?;
    let day = day_of(&house, said)?;
    cable(&house, (&a, "uses", &b, "done"), said, "bo")?;
    cable(&house, (&a, "uses", &c, "done"), said, "bo")?;
    cable(&house, (&a, "produces", &c, "done"), said, "bo")?;
    retire(&house, 2)?;
    deny(&house, 3, denies)?;
    let plain = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    assert!(plain.contains("cables (1):\n"), "{plain}");
    assert!(!plain.contains("Gamma Unit"), "{plain}");
    let tip = "kioku thing 'Alpha Unit:machine' --drawer app --all-cables";
    assert!(
        plain.contains(&format!("retired cables: 2; {tip} shows them\nmemories")),
        "{plain}"
    );
    let all = out_of(
        &house,
        "bo",
        &["Alpha Unit", "--drawer", "app", "--all-cables"],
    )?;
    for line in [
        "cables (1 live, 2 retired):".to_owned(),
        format!("    Gamma Unit (machine) | done | {day} | #{said} | retired {day} by bo"),
        format!(
            "    Gamma Unit (machine) | done | {day} | #{said} | retired {day} by bo from #{denies}"
        ),
    ] {
        assert!(all.lines().any(|found| found == line), "{line}: {all}");
    }
    assert!(!all.contains("retired cables:"), "{all}");
    retire(&house, 1)?;
    let none = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    assert!(none.contains("cables: none\nretired cables: 3; "), "{none}");
    let every = out_of(
        &house,
        "bo",
        &["Alpha Unit", "--drawer", "app", "--all-cables"],
    )?;
    assert!(every.contains("cables (0 live, 3 retired):\n"), "{every}");
    Ok(())
}

// what the viewer does not see is not shown or counted: an agent tied to app sees no cable with a thing or a memory of yard, and
// the counts are of what it sees; the memory that denied a cable is looked at like any memory, so one it does not see is not
// named and two retired cables that only differed by such memories are one line.
#[test]
fn a_cable_the_viewer_does_not_see_is_not_shown_or_counted() -> TestResult {
    let house = Seeing::new()?;
    let a = house.thing("app", "Alpha Unit", "alpha unit", "machine", "bo")?;
    let b = house.thing("app", "Beta Unit", "beta unit", "machine", "bo")?;
    let crane = house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let here = house.save("bo", "app", "Line notes")?;
    let far = house.save("bo", "yard", "Yard notes")?;
    let far_two = house.save("bo", "yard", "Yard more notes")?;
    let near = house.save("bo", "app", "Line denied")?;
    cable(&house, (&a, "uses", &b, "done"), here, "bo")?;
    cable(&house, (&a, "uses", &b, "done"), far, "bo")?;
    cable(&house, (&a, "uses", &crane, "done"), here, "bo")?;
    cable(&house, (&a, "uses", &b, "trial"), here, "bo")?;
    cable(&house, (&a, "uses", &b, "trial"), here, "ana")?;
    cable(&house, (&a, "marks", &b, "done"), here, "bo")?;
    deny(&house, 4, far)?;
    deny(&house, 5, far_two)?;
    deny(&house, 6, near)?;
    let bo = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    assert!(bo.contains("cables (2):\n"), "{bo}");
    assert!(bo.contains("Dock Crane (machine)"), "{bo}");
    assert!(bo.contains("(and 1 more origin)"), "{bo}");
    let tied = out_of(&house, "tia", &["Alpha Unit", "--drawer", "app"])?;
    assert!(tied.contains("cables (1):\n"), "{tied}");
    for hidden in ["Dock Crane", "yard", "more origin", &format!("#{far}")] {
        assert!(!tied.contains(hidden), "{hidden}: {tied}");
    }
    assert!(tied.contains("retired cables: 3; "), "{tied}");
    let all = out_of(
        &house,
        "tia",
        &["Alpha Unit", "--drawer", "app", "--all-cables"],
    )?;
    assert!(all.contains("cables (1 live, 3 retired):\n"), "{all}");
    let trial: Vec<&str> = all
        .lines()
        .filter(|line| line.contains("| trial |"))
        .collect();
    assert_eq!(trial.len(), 1, "{all}");
    assert!(!trial.iter().any(|line| line.contains(" from #")), "{all}");
    assert!(!all.contains(&format!("from #{far}")), "{all}");
    assert!(all.contains(&format!("from #{near}")), "{all}");
    Ok(())
}

// the personal drawer is asked for only when the thing found is personal: the cables of a personal memory show on a personal thing
// seen with `--drawer personal`, and the same cable does not show on the thing of home that it joins, whoever looks.
#[test]
fn a_cable_of_a_personal_memory_shows_only_when_the_thing_found_is_personal() -> TestResult {
    let house = Seeing::new()?;
    let vault = house.thing("personal", "Vault Door", "vault door", "machine", "ana")?;
    let shared = house.thing(&house.home, "Shared Unit", "shared unit", "machine", "bo")?;
    let private = house.save("ana", "personal", "Private notes")?;
    cable(&house, (&vault, "uses", &shared, "done"), private, "ana")?;
    let own = house.shows("ana", "app", &["Vault Door", "--drawer", "personal"])?;
    assert!(own.stdout.contains("cables (1):\n"), "{own:?}");
    assert!(
        own.stdout.contains("    Shared Unit (machine) | done | "),
        "{own:?}"
    );
    for agent in ["ana", "bo", "pat"] {
        let out = house.shows(agent, "app", &["Shared Unit", "--drawer", "app"])?;
        assert!(out.stdout.contains("cables: none\n"), "{agent}: {out:?}");
        assert!(!out.stdout.contains("Vault Door"), "{agent}: {out:?}");
    }
    Ok(())
}

fn paper_cable_on(
    house: &Seeing,
    (from, kind, to, state): (&str, &str, &str, &str),
    day: &str,
) -> TestResult {
    house.sql(&format!(
        "INSERT INTO cable (from_thing, kind, to_thing, state, paper, phrase, said_on, agent) VALUES ({from}, '{kind}', {to}, '{state}', 'plan.md', 'a phrase of the paper', '{day}', 'pat')"
    ))
}

// the lines go by the day of their union, the newest first; a retired cable only gives its day to the union when the retired
// cables are shown, so that the order of the live lines does not change with the option.
#[test]
fn a_retired_cable_gives_its_day_to_the_order_only_with_all_cables() -> TestResult {
    let house = Seeing::new()?;
    let a = house.thing("app", "Alpha Unit", "alpha unit", "machine", "bo")?;
    let b = house.thing("app", "Beta Unit", "beta unit", "machine", "bo")?;
    let c = house.thing("app", "Gamma Unit", "gamma unit", "machine", "bo")?;
    paper_cable_on(&house, (&a, "uses", &b, "done"), "2026-01-10")?;
    paper_cable_on(&house, (&a, "uses", &b, "trial"), "2026-03-10")?;
    paper_cable_on(&house, (&a, "uses", &c, "done"), "2026-02-10")?;
    house.sql(&format!(
        "UPDATE cable SET retired_at = {NOW}, retired_by = 'pat' WHERE id = 2"
    ))?;
    let names = |text: &str| -> Vec<String> {
        text.lines()
            .filter_map(|line| line.trim().split(' ').next().map(str::to_owned))
            .filter(|word| word == "Beta" || word == "Gamma")
            .collect()
    };
    let plain = out_of(&house, "bo", &["Alpha Unit", "--drawer", "app"])?;
    assert_eq!(names(&plain), ["Gamma", "Beta"], "{plain}");
    let all = out_of(
        &house,
        "bo",
        &["Alpha Unit", "--drawer", "app", "--all-cables"],
    )?;
    assert_eq!(names(&all), ["Beta", "Beta", "Gamma"], "{all}");
    Ok(())
}

// the same union, state and day: a live line comes before a retired one, and among the retired ones the line with no memory that
// denied it comes first and then the lines by the number of the memory that denied them, the smallest first, whatever the order in
// which the cables were written.
#[test]
fn live_lines_come_before_retired_ones_and_those_by_the_memory_that_denied_them() -> TestResult {
    let house = Seeing::new()?;
    let a = house.thing("app", "Alpha Unit", "alpha unit", "machine", "bo")?;
    let b = house.thing("app", "Beta Unit", "beta unit", "machine", "bo")?;
    let said = house.save("bo", "app", "Line notes")?;
    let first = house.save("bo", "app", "First denial")?;
    let second = house.save("bo", "app", "Second denial")?;
    cable(&house, (&a, "uses", &b, "done"), said, "bo")?;
    deny(&house, 1, second)?;
    cable(&house, (&a, "uses", &b, "done"), said, "bo")?;
    deny(&house, 2, first)?;
    cable(&house, (&a, "uses", &b, "done"), said, "bo")?;
    retire(&house, 3)?;
    cable(&house, (&a, "uses", &b, "done"), said, "bo")?;
    let day = day_of(&house, said)?;
    let all = out_of(
        &house,
        "bo",
        &["Alpha Unit", "--drawer", "app", "--all-cables"],
    )?;
    let lines: Vec<&str> = all
        .lines()
        .filter(|line| line.starts_with("    Beta Unit"))
        .collect();
    let ends = [
        format!("| #{said}"),
        format!("| retired {day} by bo"),
        format!("| retired {day} by bo from #{first}"),
        format!("| retired {day} by bo from #{second}"),
    ];
    assert_eq!(lines.len(), ends.len(), "{all}");
    for (line, end) in lines.iter().zip(&ends) {
        assert!(line.ends_with(end.as_str()), "{end}: {all}");
    }
    Ok(())
}
