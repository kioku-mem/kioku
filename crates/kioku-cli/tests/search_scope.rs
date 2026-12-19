//! Where a search looks: the drawer where the caller stands, one drawer, or every drawer but the private ones.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult, numbers};
use std::error::Error;

/// A house with the drawers `app` and `personal` (born with the house) and one memory about gamma in each of
/// `home`, `app` and `personal`. Returns the sandbox and the folder of the `app` drawer.
fn ready() -> Result<(Sandbox, std::path::PathBuf), Box<dyn Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana", "bo"])?;
    let app = sandbox.add_drawer("app", "projects/app")?;
    sandbox.save("ana", "lesson", "Gamma in home", "gamma body")?;
    let in_app = sandbox
        .kioku(&["save", "--kind", "lesson", "Gamma in app", "gamma body"])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(in_app.code, 0, "{in_app:?}");
    let personal = sandbox
        .kioku(&[
            "save",
            "--drawer",
            "personal",
            "--kind",
            "lesson",
            "Gamma in personal",
            "gamma body",
        ])
        .agent("pat")
        .run()?;
    assert_eq!(personal.code, 0, "{personal:?}");
    Ok((sandbox, app))
}

// by default a search looks in the whole house, the drawer where the caller stands weighing more, and says so.
#[test]
fn by_default_a_search_looks_in_the_drawer_where_the_caller_stands() -> TestResult {
    let (sandbox, app) = ready()?;
    let home = sandbox.kioku(&["search", "gamma"]).agent("ana").run()?;
    assert_eq!(numbers(&home), [1, 2], "{home:?}");
    let first = home.stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains("drawer home")
            && first.contains("whole house")
            && first.contains("weighted"),
        "{home:?}"
    );
    let inside = sandbox
        .kioku(&["search", "gamma"])
        .agent("ana")
        .dir(&app)
        .run()?;
    assert_eq!(numbers(&inside), [2, 1], "{inside:?}");
    let first = inside.stdout.lines().next().unwrap_or_default();
    assert!(
        first.contains("drawer app") && first.contains("whole house") && first.contains("weighted"),
        "{inside:?}"
    );
    Ok(())
}

// --all crosses every drawer but the personal one and the internal one.
#[test]
fn all_crosses_every_drawer_but_never_brings_the_personal_one() -> TestResult {
    let (sandbox, _app) = ready()?;
    let all = sandbox
        .kioku(&["search", "--all", "gamma"])
        .agent("ana")
        .run()?;
    let mut found = numbers(&all);
    found.sort_unstable();
    assert_eq!(found, [1, 2], "{all:?}");
    assert!(!all.stdout.contains("Gamma in personal"), "{all:?}");
    assert!(
        all.stdout.contains("drawer app") && all.stdout.contains("drawer home"),
        "{all:?}"
    );
    let owner = sandbox
        .kioku(&["search", "--all", "gamma"])
        .agent("pat")
        .run()?;
    assert!(!owner.stdout.contains("Gamma in personal"), "{owner:?}");
    Ok(())
}

// the personal drawer comes out only when asked for by name by a permitted reader; the internal one never.
#[test]
fn the_personal_drawer_comes_out_only_when_asked_for_and_the_internal_one_never() -> TestResult {
    let (sandbox, _app) = ready()?;
    let denied = sandbox
        .kioku(&["search", "--drawer", "personal", "gamma"])
        .agent("ana")
        .run()?;
    assert_eq!(denied.code, 1, "{denied:?}");
    assert!(denied.stderr.contains("personal"), "{denied:?}");
    assert!(numbers(&denied).is_empty(), "{denied:?}");
    let asked = sandbox
        .kioku(&["search", "--drawer", "personal", "gamma"])
        .agent("pat")
        .run()?;
    assert_eq!(numbers(&asked), [3], "{asked:?}");
    assert!(asked.stdout.contains("drawer personal"), "{asked:?}");
    let internal = sandbox
        .kioku(&["search", "--drawer", "system", "gamma"])
        .agent("pat")
        .run()?;
    assert_eq!(internal.code, 1, "{internal:?}");
    assert!(numbers(&internal).is_empty(), "{internal:?}");
    Ok(())
}

#[test]
fn a_drawer_is_asked_for_by_id_or_alias_and_a_wrong_name_is_refused() -> TestResult {
    let (sandbox, _app) = ready()?;
    let alias = sandbox
        .kioku(&["admin", "drawer", "alias", "app", "ap"])
        .run()?;
    assert_eq!(alias.code, 0, "{alias:?}");
    for name in ["app", "ap"] {
        let out = sandbox
            .kioku(&["search", "--drawer", name, "gamma"])
            .agent("ana")
            .run()?;
        assert_eq!(numbers(&out), [2], "{name}: {out:?}");
    }
    for name in ["nowhere", "App", "ap p", ""] {
        let out = sandbox
            .kioku(&["search", "--drawer", name, "gamma"])
            .agent("ana")
            .run()?;
        assert_eq!(out.code, 1, "{name:?}: {out:?}");
        assert!(numbers(&out).is_empty(), "{out:?}");
    }
    let both = sandbox
        .kioku(&["search", "--all", "--drawer", "app", "gamma"])
        .agent("ana")
        .run()?;
    assert_eq!(both.code, 2, "{both:?}");
    assert!(
        both.stderr.contains("--all") && both.stderr.contains("--drawer"),
        "{both:?}"
    );
    Ok(())
}

// outside every drawer a search looks in the whole house; --all is the same.
#[test]
fn outside_every_drawer_a_search_looks_in_the_whole_house() -> TestResult {
    let (sandbox, _app) = ready()?;
    let outside = sandbox.outside();
    let lost = sandbox
        .kioku(&["search", "gamma"])
        .agent("ana")
        .dir(&outside)
        .run()?;
    assert_eq!(lost.code, 0, "{lost:?}");
    assert_eq!(
        lost.stdout.lines().next(),
        Some("search for \"gamma\" in every drawer except personal and system"),
        "{lost:?}"
    );
    assert_eq!(numbers(&lost).len(), 2, "{lost:?}");
    let all = sandbox
        .kioku(&["search", "--all", "gamma"])
        .agent("ana")
        .dir(&outside)
        .run()?;
    assert_eq!(all.code, 0, "{all:?}");
    assert_eq!(numbers(&all).len(), 2, "{all:?}");
    let one = sandbox
        .kioku(&["search", "--drawer", "app", "gamma"])
        .agent("ana")
        .dir(&outside)
        .run()?;
    assert_eq!(numbers(&one), [2], "{one:?}");
    let folder = sandbox.house().join("projects");
    let inside = sandbox
        .kioku(&["search", "gamma"])
        .agent("ana")
        .dir(&folder)
        .run()?;
    assert_eq!(inside.code, 0, "{inside:?}");
    assert_eq!(
        inside.stdout.lines().next(),
        lost.stdout.lines().next(),
        "a folder that is not a drawer is never guessed: {inside:?}"
    );
    Ok(())
}

// an agent tied to some drawers searches only in them and does not learn the others exist.
#[test]
fn an_agent_tied_to_some_drawers_searches_only_in_them() -> TestResult {
    let (sandbox, _app) = ready()?;
    let tied = sandbox
        .kioku(&["admin", "agent", "add", "cy", "--drawer", "app"])
        .run()?;
    assert_eq!(tied.code, 0, "{tied:?}");
    let all = sandbox
        .kioku(&["search", "--all", "gamma"])
        .agent("cy")
        .run()?;
    assert_eq!(numbers(&all), [2], "{all:?}");
    let other = sandbox
        .kioku(&["search", "--drawer", "home", "gamma"])
        .agent("cy")
        .run()?;
    let unknown = sandbox
        .kioku(&["search", "--drawer", "nowhere", "gamma"])
        .agent("cy")
        .run()?;
    assert_eq!(other.code, 1, "{other:?}");
    assert_eq!(unknown.code, 1, "{unknown:?}");
    assert!(numbers(&other).is_empty(), "{other:?}");
    let personal = sandbox
        .kioku(&["search", "--drawer", "personal", "gamma"])
        .agent("cy")
        .run()?;
    assert_eq!(personal.code, 1, "{personal:?}");
    assert!(
        !personal.all().contains("Gamma in personal"),
        "{personal:?}"
    );
    Ok(())
}

// who may search: every registered agent, workers included; nobody else.
#[test]
fn every_registered_agent_may_search_and_nobody_else() -> TestResult {
    let (sandbox, _app) = ready()?;
    let worker = sandbox
        .kioku(&["admin", "agent", "add", "wk", "--kind", "worker"])
        .run()?;
    assert_eq!(worker.code, 0, "{worker:?}");
    for agent in ["wk", "pat", "bo"] {
        let out = sandbox.kioku(&["search", "gamma"]).agent(agent).run()?;
        assert_eq!(numbers(&out), [1, 2], "{agent}: {out:?}");
    }
    let stranger = sandbox.kioku(&["search", "gamma"]).agent("ghost").run()?;
    assert_eq!(stranger.code, 1, "{stranger:?}");
    let nobody = sandbox.kioku(&["search", "gamma"]).run()?;
    assert_eq!(nobody.code, 2, "{nobody:?}");
    assert!(nobody.stderr.contains("KIOKU_AGENT"), "{nobody:?}");
    let no_house = sandbox
        .kioku(&["search", "gamma"])
        .agent("ana")
        .no_home()
        .dir(&sandbox.outside())
        .run()?;
    assert_eq!(no_house.code, 3, "{no_house:?}");
    Ok(())
}
