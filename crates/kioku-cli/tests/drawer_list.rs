//! Listing the drawers with their alive work, checked by running the executable.

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};

fn agent(sandbox: &Sandbox, name: &str, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    sandbox.kioku(args).agent(name).run()
}

fn open(
    sandbox: &Sandbox,
    who: &str,
    extra: &[&str],
    title: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut args = vec!["open"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--why", "x", title]);
    let opened = agent(sandbox, who, &args)?;
    assert_eq!(opened.code, 0, "{opened:?}");
    Ok(opened
        .stdout
        .split_whitespace()
        .nth(1)
        .ok_or("no task id")?
        .to_owned())
}

/// The lines of the answer that hang from the header of a drawer.
fn section(out: &Out, drawer: &str) -> Vec<String> {
    let header = format!("drawer {drawer} ");
    let mut inside = false;
    let mut lines = Vec::new();
    for line in out.stdout.lines() {
        if line.starts_with("drawer ") {
            inside = line.starts_with(&header);
        } else if inside {
            lines.push(line.to_owned());
        }
    }
    lines
}

fn headers(out: &Out) -> Vec<String> {
    out.stdout
        .lines()
        .filter(|line| line.starts_with("drawer "))
        .map(str::to_owned)
        .collect()
}

/// A house with the drawers `app`, `dos` (long name, alias) and `odd` (a name with a line break), the agents `ana`
/// (allowed in the personal drawer), `bo`, `wil` (a worker) and `tia` (tied to `app`), and some work.
fn house(sandbox: &Sandbox) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    sandbox.open_house("pat", &["bo", "wil:worker"])?;
    for args in [
        &["admin", "agent", "add", "ana", "--personal"][..],
        &["admin", "drawer", "add", "app", "--path", "projects/app"][..],
        &["admin", "agent", "add", "tia", "--drawer", "app"][..],
        &[
            "admin",
            "drawer",
            "add",
            "dos",
            "--path",
            "projects/dos",
            "--name",
            "Second",
        ][..],
        &["admin", "drawer", "alias", "dos", "sc"][..],
        &["admin", "drawer", "alias", "dos", "second"][..],
        &[
            "admin",
            "drawer",
            "add",
            "odd",
            "--path",
            "projects/odd",
            "--name",
            "Odd\nfake line",
        ][..],
    ] {
        let done = sandbox.kioku(args).run()?;
        assert_eq!(done.code, 0, "{args:?} {done:?}");
    }
    let mend = open(sandbox, "bo", &["--drawer", "app"], "Mend the roof")?;
    let paint = open(sandbox, "bo", &["--drawer", "app"], "Paint the fence")?;
    let clean = open(sandbox, "bo", &["--drawer", "app"], "Clean the gutter")?;
    let door = open(sandbox, "bo", &["--drawer", "app"], "Fix the door")?;
    let tile = open(sandbox, "bo", &["--parent", &mend], "Replace one tile")?;
    for args in [
        vec!["take", &paint],
        vec!["park", &paint, "--note", "Waiting for paint"],
        vec!["take", &clean],
        vec!["close", &door, "--abandoned", "--reason", "No door"],
    ] {
        let done = agent(sandbox, "bo", &args)?;
        assert_eq!(done.code, 0, "{args:?} {done:?}");
    }
    let mut dos = Vec::new();
    for title in [
        "Dig the trench",
        "Haul the gravel",
        "Hang the lamps",
        "Lay the cables",
        "Sand the floors",
        "Mix the plaster",
        "Seal the windows",
    ] {
        dos.push(open(sandbox, "bo", &["--drawer", "dos"], title)?);
    }
    let secret = open(sandbox, "ana", &["--drawer", "personal"], "Secret errand")?;
    let mut ids = vec![mend, paint, clean, door, tile, secret];
    ids.extend(dos);
    Ok(ids)
}

// each drawer comes with its name, its path and its alive work of the first level, in the order of the drawers.
#[test]
fn every_drawer_comes_with_its_name_its_path_and_its_work() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ids = house(&sandbox)?;
    let (mend, paint, clean, door, tile) = (&ids[0], &ids[1], &ids[2], &ids[3], &ids[4]);
    let listed = agent(&sandbox, "bo", &["list", "--drawers"])?;
    assert_eq!(listed.code, 0, "{listed:?}");
    assert_eq!(
        listed.stdout.lines().next(),
        Some("drawers: 5 | alive work of the first level")
    );
    assert_eq!(
        headers(&listed),
        [
            "drawer home | . | Home",
            "drawer app | projects/app | app",
            "drawer dos | projects/dos | Second | aliases sc, second",
            "drawer odd | projects/odd | Odd\\nfake line",
            "drawer personal | - | Personal",
        ]
    );
    let app = section(&listed, "app");
    assert_eq!(app.len(), 3, "{app:?}");
    assert_eq!(
        app.first().map(String::as_str),
        Some(format!("  {clean} | active | Clean the gutter | held by bo").as_str())
    );
    assert!(
        app.iter().any(|l| l.starts_with(&format!(
            "  {paint} | parked | Paint the fence | held by bo"
        ))),
        "{app:?}"
    );
    assert!(
        app.iter()
            .any(|l| *l == format!("  {mend} | open | Mend the roof")),
        "{app:?}"
    );
    assert!(!listed.stdout.contains(tile.as_str()), "{listed:?}");
    assert!(!listed.stdout.contains(door.as_str()), "{listed:?}");
    assert!(section(&listed, "home").is_empty());
    assert!(section(&listed, "odd").is_empty());
    assert!(
        listed.stdout.lines().all(|l| !l.starts_with("fake")),
        "{listed:?}"
    );
    assert!(
        !listed.stdout.contains("system") && !listed.stdout.contains("Internal"),
        "{listed:?}"
    );
    Ok(())
}

// five tasks at most for each drawer, and how many more there are with the way to see them.
#[test]
fn a_drawer_shows_five_tasks_and_says_how_many_more() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let listed = agent(&sandbox, "bo", &["list", "--drawers"])?;
    let dos = section(&listed, "dos");
    assert_eq!(dos.len(), 6, "{dos:?}");
    assert_eq!(
        dos.last().map(String::as_str),
        Some("  and 2 more | kioku list --drawer dos")
    );
    assert!(
        dos.iter().take(5).all(|l| l.starts_with("  dos-")),
        "{dos:?}"
    );
    let app = section(&listed, "app");
    assert!(app.iter().all(|l| !l.contains(" more")), "{app:?}");
    let all = agent(&sandbox, "bo", &["list", "--drawer", "dos"])?;
    assert_eq!(all.code, 0, "{all:?}");
    assert_eq!(
        all.stdout.lines().filter(|l| l.starts_with("dos-")).count(),
        7,
        "{all:?}"
    );
    Ok(())
}

// the personal drawer comes as a drawer with no work; what is in it never comes out.
#[test]
fn the_personal_drawer_comes_without_its_work() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ids = house(&sandbox)?;
    for who in ["ana", "bo", "wil", "pat"] {
        let listed = agent(&sandbox, who, &["list", "--drawers"])?;
        assert_eq!(listed.code, 0, "{who} {listed:?}");
        assert!(
            listed.stdout.contains("drawer personal | - | Personal"),
            "{who} {listed:?}"
        );
        assert!(section(&listed, "personal").is_empty(), "{who} {listed:?}");
        assert!(!listed.stdout.contains("Secret errand"), "{who} {listed:?}");
        assert!(!listed.stdout.contains(ids[5].as_str()), "{who} {listed:?}");
    }
    Ok(())
}

// an agent tied to some drawers sees only those; the personal drawer is its own only when it is on its list.
#[test]
fn a_tied_agent_sees_only_its_drawers() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let listed = agent(&sandbox, "tia", &["list", "--drawers"])?;
    assert_eq!(listed.code, 0, "{listed:?}");
    assert_eq!(
        listed.stdout.lines().next(),
        Some("drawers: 1 | alive work of the first level")
    );
    assert_eq!(headers(&listed), ["drawer app | projects/app | app"]);
    for hidden in ["drawer dos", "personal", "drawer home", "Second", "dos-"] {
        assert!(!listed.stdout.contains(hidden), "{hidden} {listed:?}");
    }
    let wide = sandbox
        .kioku(&[
            "admin", "agent", "add", "kai", "--drawer", "dos", "--drawer", "personal",
        ])
        .run()?;
    assert_eq!(wide.code, 0, "{wide:?}");
    let own = agent(&sandbox, "kai", &["list", "--drawers"])?;
    assert_eq!(
        headers(&own),
        [
            "drawer dos | projects/dos | Second | aliases sc, second",
            "drawer personal | - | Personal"
        ]
    );
    Ok(())
}

// without an agent, or with another way of choosing the drawers, the command is badly written.
#[test]
fn listing_the_drawers_needs_an_agent_and_no_other_choice() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let nobody = sandbox.kioku(&["list", "--drawers"]).run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    for extra in [
        &["--drawer", "app"][..],
        &["--all"][..],
        &["--open"][..],
        &["--by", "bo"][..],
        &["--limit", "3"][..],
    ] {
        let mut args = vec!["list", "--drawers"];
        args.extend_from_slice(extra);
        let out = agent(&sandbox, "bo", &args)?;
        assert_eq!(out.code, 2, "{args:?} {out:?}");
        assert!(out.stderr.contains("--drawers"), "{args:?} {out:?}");
    }
    Ok(())
}

// the plain list is the one it always was.
#[test]
fn the_list_without_the_option_does_not_change() -> TestResult {
    let sandbox = Sandbox::new()?;
    house(&sandbox)?;
    let listed = agent(&sandbox, "bo", &["list", "--drawer", "app"])?;
    assert!(
        listed.stdout.starts_with("drawer app: alive tasks"),
        "{listed:?}"
    );
    assert!(!listed.stdout.contains("drawers:"), "{listed:?}");
    Ok(())
}
