//! Describing a drawer, checked by running the executable.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::path::Path;

fn agent(sandbox: &Sandbox, name: &str, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).agent(name).run()
}

/// A house with the drawers `app` and `dos`, the agents `ana` (allowed in the personal drawer), `bo`, `wil` (a
/// worker) and `tia` (tied to `app`).
fn house(sandbox: &Sandbox) -> TestResult {
    sandbox.open_house("pat", &["bo", "wil:worker"])?;
    sandbox.add_drawer("app", "projects/app")?;
    sandbox.add_drawer("dos", "projects/dos")?;
    for args in [
        &["admin", "agent", "add", "ana", "--personal"][..],
        &["admin", "agent", "add", "tia", "--drawer", "app"][..],
        &["admin", "drawer", "alias", "dos", "second"][..],
    ] {
        let done = sandbox.kioku(args).run()?;
        assert_eq!(done.code, 0, "{args:?} {done:?}");
    }
    Ok(())
}

fn drawers(sandbox: &Sandbox) -> Result<String, Box<dyn std::error::Error>> {
    Ok(sandbox.raw()?.query_row(
        "SELECT (SELECT group_concat(id || '~' || name || '~' || class || '~' || coalesce(path, ''), ';') FROM (SELECT * FROM drawer ORDER BY id)) || ' ' || (SELECT group_concat(alias || '~' || drawer, ';') FROM (SELECT * FROM drawer_alias ORDER BY alias))",
        [],
        |row| row.get(0),
    )?)
}

// writing says how many lines were kept; reading says who wrote it and when, and quotes each line.
#[test]
fn a_description_is_written_and_shown_with_who_wrote_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let before = drawers(&sandbox)?;
    let blank = agent(&sandbox, "ana", &["describe", "--drawer", "app"])?;
    assert_eq!(blank.code, 0, "{blank:?}");
    assert!(
        blank.stdout.starts_with("drawer app | not described\n"),
        "{blank:?}"
    );
    assert!(blank.stdout.contains("kioku describe"), "{blank:?}");
    let written = agent(
        &sandbox,
        "ana",
        &[
            "describe",
            "--drawer",
            "app",
            "The app drawer holds the shed plans.\nSecond line.",
        ],
    )?;
    assert_eq!(written.stdout, "described app | lines 2\n");
    let shown = agent(&sandbox, "bo", &["describe", "--drawer", "app"])?;
    let mut lines = shown.stdout.lines();
    let first = lines.next().unwrap_or_default();
    assert!(
        first.starts_with("drawer app | described by ana | "),
        "{shown:?}"
    );
    let day = first.rsplit(" | ").next().unwrap_or_default();
    assert_eq!(day.len(), 10, "{shown:?}");
    assert_eq!(
        lines.collect::<Vec<_>>(),
        ["> The app drawer holds the shed plans.", "> Second line."]
    );
    let again = agent(
        &sandbox,
        "bo",
        &["describe", "--drawer", "app", "Rewritten by another agent."],
    )?;
    assert_eq!(again.stdout, "described app | lines 1\n");
    let shown = agent(&sandbox, "ana", &["describe", "--drawer", "second"])?;
    assert!(
        shown.stdout.starts_with("drawer dos | not described"),
        "{shown:?}"
    );
    let shown = agent(&sandbox, "ana", &["describe", "--drawer", "app"])?;
    assert!(
        shown.stdout.starts_with("drawer app | described by bo | "),
        "{shown:?}"
    );
    assert!(!shown.stdout.contains("shed plans"), "{shown:?}");
    assert_eq!(drawers(&sandbox)?, before);
    Ok(())
}

// three lines at most, and 120 letters at most in a line, counted as letters and not as bytes.
#[test]
fn a_description_has_three_lines_of_120_letters_at_most() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let three = agent(&sandbox, "bo", &["describe", "--drawer", "dos", "a\nb\nc"])?;
    assert_eq!(three.stdout, "described dos | lines 3\n");
    let four = agent(
        &sandbox,
        "bo",
        &["describe", "--drawer", "dos", "a\nb\nc\nd"],
    )?;
    assert_eq!(four.code, 1, "{four:?}");
    assert!(four.stderr.contains('3'), "{four:?}");
    let wide = "\u{f1}".repeat(120);
    let fits = agent(&sandbox, "bo", &["describe", "--drawer", "dos", &wide])?;
    assert_eq!(fits.stdout, "described dos | lines 1\n");
    let shown = agent(&sandbox, "bo", &["describe", "--drawer", "dos"])?;
    assert!(shown.stdout.contains(&format!("\n> {wide}\n")), "{shown:?}");
    for text in [format!("{wide}\u{f1}"), format!("short\n{wide}\u{f1}")] {
        let long = agent(&sandbox, "bo", &["describe", "--drawer", "dos", &text])?;
        assert_eq!(long.code, 1, "{long:?}");
        assert!(long.stderr.contains("120"), "{long:?}");
    }
    let kept: String =
        sandbox
            .raw()?
            .query_row("SELECT description FROM drawer WHERE id = 'dos'", [], |r| {
                r.get(0)
            })?;
    assert_eq!(kept, wide);
    Ok(())
}

// a blank text is badly written; a text of - is read from the input, without its last line break.
#[test]
fn a_blank_text_is_badly_written_and_a_dash_reads_the_input() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    for text in ["", "   ", "\n\n"] {
        let out = agent(&sandbox, "bo", &["describe", "--drawer", "dos", text])?;
        assert_eq!(out.code, 2, "{text:?} {out:?}");
    }
    let two = agent(
        &sandbox,
        "bo",
        &["describe", "--drawer", "dos", "one", "two"],
    )?;
    assert_eq!(two.code, 2, "{two:?}");
    let piped = sandbox
        .kioku(&["describe", "--drawer", "dos", "-"])
        .agent("bo")
        .stdin(b"From the input\nin two lines\n")
        .run()?;
    assert_eq!(piped.stdout, "described dos | lines 2\n");
    let stored: String =
        sandbox
            .raw()?
            .query_row("SELECT description FROM drawer WHERE id = 'dos'", [], |r| {
                r.get(0)
            })?;
    assert_eq!(stored, "From the input\nin two lines");
    let nothing = sandbox
        .kioku(&["describe", "--drawer", "dos", "-"])
        .agent("bo")
        .run()?;
    assert_eq!(nothing.code, 2, "{nothing:?}");
    Ok(())
}

// the personal drawer is described and read only by the owner and the agents allowed in it.
#[test]
fn the_personal_drawer_is_described_by_who_may_write_in_it() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let denied = agent(
        &sandbox,
        "bo",
        &["describe", "--drawer", "personal", "Not mine to write"],
    )?;
    assert_eq!(denied.code, 1, "{denied:?}");
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    let by_ana = agent(
        &sandbox,
        "ana",
        &["describe", "--drawer", "personal", "Errands and the like"],
    )?;
    assert!(
        by_ana.stdout.starts_with("described personal"),
        "{by_ana:?}"
    );
    let by_pat = agent(
        &sandbox,
        "pat",
        &["describe", "--drawer", "personal", "The owner may too"],
    )?;
    assert!(
        by_pat.stdout.starts_with("described personal"),
        "{by_pat:?}"
    );
    for reader in ["pat", "ana"] {
        let shown = agent(&sandbox, reader, &["describe", "--drawer", "personal"])?;
        assert!(
            shown
                .stdout
                .starts_with("drawer personal | described by pat | "),
            "{reader} {shown:?}"
        );
    }
    for reader in ["bo", "wil"] {
        let refused = agent(&sandbox, reader, &["describe", "--drawer", "personal"])?;
        assert_eq!(refused.code, 1, "{reader} {refused:?}");
        assert!(
            refused.stderr.contains("personal") && !refused.all().contains("The owner may too"),
            "{reader} {refused:?}"
        );
    }
    let worker = agent(
        &sandbox,
        "wil",
        &["describe", "--drawer", "personal", "By a worker"],
    )?;
    assert_eq!(worker.code, 1, "{worker:?}");
    Ok(())
}

// a worker reads and never writes; without an agent the command is badly written; outside a drawer it asks for one.
#[test]
fn a_worker_reads_nobody_writes_and_a_drawer_is_always_known() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let written = agent(
        &sandbox,
        "bo",
        &["describe", "--drawer", "app", "Plans of the shed"],
    )?;
    assert_eq!(written.code, 0, "{written:?}");
    let read = agent(&sandbox, "wil", &["describe", "--drawer", "app"])?;
    assert!(
        read.stdout.starts_with("drawer app | described by bo"),
        "{read:?}"
    );
    let worker = agent(
        &sandbox,
        "wil",
        &["describe", "--drawer", "app", "By a worker"],
    )?;
    assert_eq!(worker.code, 1, "{worker:?}");
    assert!(worker.stderr.contains("kioku jot"), "{worker:?}");
    for args in [
        &["describe", "--drawer", "app", "Nobody"][..],
        &["describe", "--drawer", "app"][..],
    ] {
        let nobody = sandbox.kioku(args).run()?;
        assert_eq!(nobody.code, 2, "{args:?} {nobody:?}");
        assert!(nobody.stderr.contains("KIOKU_AGENT"), "{args:?} {nobody:?}");
    }
    let lost = sandbox
        .kioku(&["describe"])
        .agent("bo")
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(lost.code, 1, "{lost:?}");
    assert!(lost.stderr.contains("--drawer"), "{lost:?}");
    let missing = agent(&sandbox, "bo", &["describe", "--drawer", "nowhere"])?;
    assert_eq!(missing.code, 1, "{missing:?}");
    assert!(missing.stderr.contains("nowhere"), "{missing:?}");
    Ok(())
}

// an agent tied to a drawer describes and reads what is its own, and nothing else.
#[test]
fn a_tied_agent_describes_and_reads_only_its_own_drawer() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let own = agent(
        &sandbox,
        "tia",
        &["describe", "--drawer", "app", "By the tied agent"],
    )?;
    assert!(own.stdout.starts_with("described app"), "{own:?}");
    let before = drawers(&sandbox)?;
    for args in [
        &["describe", "--drawer", "dos", "Out of reach"][..],
        &["describe", "--drawer", "dos"][..],
        &["describe", "--drawer", "second"][..],
    ] {
        let out = agent(&sandbox, "tia", args)?;
        assert_eq!(out.code, 1, "{args:?} {out:?}");
        assert!(
            out.stderr.contains("dos") || out.stderr.contains("second"),
            "{args:?} {out:?}"
        );
    }
    let personal = agent(&sandbox, "tia", &["describe", "--drawer", "personal"])?;
    assert_eq!(personal.code, 1, "{personal:?}");
    assert_eq!(drawers(&sandbox)?, before);
    let none: Option<String> =
        sandbox
            .raw()?
            .query_row("SELECT description FROM drawer WHERE id = 'dos'", [], |r| {
                r.get(0)
            })?;
    assert_eq!(none, None);
    Ok(())
}

// what a person wrote is data: a line break does not pretend to be another line and a control character is escaped.
#[test]
fn what_is_written_comes_out_as_data() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let text = "plain\nfake | task | open\nesc \u{1b}[31mred";
    let written = agent(&sandbox, "bo", &["describe", "--drawer", "dos", text])?;
    assert_eq!(written.stdout, "described dos | lines 3\n");
    let shown = agent(&sandbox, "bo", &["describe", "--drawer", "dos"])?;
    let lines: Vec<&str> = shown.stdout.lines().collect();
    assert_eq!(lines.len(), 4, "{shown:?}");
    assert_eq!(lines.get(2), Some(&"> fake | task | open"));
    assert_eq!(lines.get(3), Some(&"> esc \\u{1b}[31mred"));
    assert!(!shown.stdout.contains('\u{1b}'), "{shown:?}");
    Ok(())
}

// the drawer comes from the folder as everywhere else: the root of a drawer, an extra folder, and nothing else.
#[test]
fn the_drawer_comes_from_the_folder() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let extra = sandbox.house().join("projects/extra");
    std::fs::create_dir_all(&extra)?;
    let added = sandbox
        .kioku(&["admin", "drawer", "folder", "add", "dos", "projects/extra"])
        .run()?;
    assert_eq!(added.code, 0, "{added:?}");
    let from = |dir: &Path, args: &[&str]| sandbox.kioku(args).agent("bo").dir(dir).run();
    let root = sandbox.house().join("projects/app");
    std::fs::create_dir_all(root.join("src"))?;
    let written = from(&root, &["describe", "From the root"])?;
    assert_eq!(written.stdout, "described app | lines 1\n");
    let written = from(&extra, &["describe", "From the extra folder"])?;
    assert_eq!(written.stdout, "described dos | lines 1\n");
    let shown = from(&extra, &["describe"])?;
    assert!(
        shown.stdout.starts_with("drawer dos | described by bo | "),
        "{shown:?}"
    );
    let inside = from(&root.join("src"), &["describe"])?;
    assert!(
        inside.stdout.starts_with("drawer app | described by bo | "),
        "{inside:?}"
    );
    let loose = sandbox.house().join("projects/loose");
    std::fs::create_dir_all(&loose)?;
    let nobody = from(&loose, &["describe"])?;
    assert_eq!(nobody.code, 1, "{nobody:?}");
    assert!(nobody.stderr.contains("--drawer"), "{nobody:?}");
    Ok(())
}

// only the description changes: not the name, the path, the aliases or the class.
#[test]
fn describing_changes_nothing_but_the_description() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let named = sandbox
        .kioku(&[
            "admin",
            "drawer",
            "name",
            "app",
            "The Application",
            "--alias",
            "ap",
        ])
        .run()?;
    assert_eq!(named.code, 0, "{named:?}");
    let before = drawers(&sandbox)?;
    for who in ["ana", "bo", "tia"] {
        let out = agent(
            &sandbox,
            who,
            &["describe", "--drawer", "ap", "Written by an agent"],
        )?;
        assert_eq!(out.code, 0, "{who} {out:?}");
    }
    assert_eq!(drawers(&sandbox)?, before);
    Ok(())
}
