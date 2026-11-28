//! What an agent tied to a drawer meets in the commands of the owner tasks: a drawer or a memory that it does not see
//! is answered as one that does not exist, so the answer confirms nothing and the house is not told to anybody who is
//! not allowed to see it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use std::path::PathBuf;
use tasks::{count, said};

struct World {
    sandbox: Sandbox,
    app: PathBuf,
    own: String,
    hidden: String,
}

fn saved_by(
    sandbox: &Sandbox,
    agent: &str,
    folder: &std::path::Path,
    title: &str,
    body: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let out = sandbox
        .kioku(&["save", "--kind", "knowledge", title, body])
        .agent(agent)
        .dir(folder)
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    Ok(out
        .stdout
        .split('#')
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .unwrap_or_default()
        .to_owned())
}

/// A house with the drawers `app` and `shop`, the owner `pat`, `bo` who is not tied and `tia` tied to `app`. `tia`
/// has a memory in `app` and `bo` one in `shop`, which `tia` does not see.
fn world() -> Result<World, Box<dyn std::error::Error>> {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["bo"])?;
    let app = sandbox.add_drawer("app", "projects/app")?;
    let shop = sandbox.add_drawer("shop", "projects/shop")?;
    said(
        &sandbox,
        "pat",
        0,
        &["admin", "agent", "add", "tia", "--drawer", "app"],
    )?;
    let own = saved_by(
        &sandbox,
        "tia",
        &app,
        "Gate colour",
        "The gate is painted green",
    )?;
    let hidden = saved_by(
        &sandbox,
        "bo",
        &shop,
        "Stock count",
        "Forty crates wait in the back",
    )?;
    Ok(World {
        sandbox,
        app,
        own,
        hidden,
    })
}

fn by_tia(w: &World, args: &[&str]) -> Result<Out, Box<dyn std::error::Error>> {
    w.sandbox.kioku(args).agent("tia").dir(&w.app).run()
}

// opening a task for the owner in a drawer that the agent does not see says what opening any task there says, and the
// same as for a drawer that does not exist; nothing is written.
#[test]
fn opening_for_the_owner_in_a_drawer_that_is_not_seen_is_answered_as_an_unknown_one() -> TestResult
{
    let w = world()?;
    let before = count(&w.sandbox, "SELECT count(*) FROM task")?;
    let plain = by_tia(
        &w,
        &[
            "open",
            "--drawer",
            "shop",
            "--why",
            "To see",
            "--",
            "Count the nails",
        ],
    )?;
    let owner = by_tia(
        &w,
        &[
            "open",
            "--for",
            "owner",
            "--drawer",
            "shop",
            "--why",
            "To see",
            "--",
            "Count the nails",
        ],
    )?;
    let missing = by_tia(
        &w,
        &[
            "open",
            "--for",
            "owner",
            "--drawer",
            "nowhere",
            "--why",
            "To see",
            "--",
            "Count the nails",
        ],
    )?;
    assert_eq!(plain.code, 1, "{plain:?}");
    assert_eq!(owner.code, plain.code, "{owner:?}");
    assert_eq!(owner.stderr, plain.stderr, "{owner:?}");
    assert_eq!(owner.stdout, plain.stdout, "{owner:?}");
    assert_eq!(
        owner.stderr.replace("shop", "nowhere"),
        missing.stderr,
        "{owner:?} {missing:?}"
    );
    assert_eq!(count(&w.sandbox, "SELECT count(*) FROM task")?, before);
    Ok(())
}

// disputing a memory of a drawer that the agent does not see is answered as a memory that does not exist, without
// the drawer, the title or the owner of the memory.
#[test]
fn disputing_a_memory_that_is_not_seen_is_answered_as_one_that_does_not_exist() -> TestResult {
    let w = world()?;
    let before = count(&w.sandbox, "SELECT count(*) FROM task")?;
    let hidden = by_tia(&w, &["dispute", &w.hidden, "--against", &w.own])?;
    let number = 9_999.to_string();
    let missing = by_tia(&w, &["dispute", &number, "--against", &w.own])?;
    assert_eq!(hidden.code, 1, "{hidden:?}");
    assert_eq!(hidden.code, missing.code, "{missing:?}");
    assert_eq!(
        hidden.stderr.replace(&w.hidden, "N"),
        missing.stderr.replace(&number, "N"),
        "{hidden:?} {missing:?}"
    );
    let all = hidden.all();
    for secret in ["shop", "Stock count", "crates", "bo"] {
        assert!(!all.contains(secret), "{secret} in {hidden:?}");
    }
    assert_eq!(count(&w.sandbox, "SELECT count(*) FROM task")?, before);
    Ok(())
}
