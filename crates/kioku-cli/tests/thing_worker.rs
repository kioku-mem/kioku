//! `kioku thing` for a worker: it sees a thing, its aliases and its memories as an agent does, with the same answer byte for byte, and the
//! same refusal in each case (except the personal drawer, where a worker is not offered `admin agent allow`); reading leaves no mark;
//! a worker tied to a drawer sees what a tied agent sees.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use seeing::{Seeing, head};

fn world() -> Result<Seeing, Box<dyn std::error::Error>> {
    let house = Seeing::new()?;
    house.agent("wit", &["--kind", "worker", "--drawer", "app"])?;
    let kiln_note = house.save("bo", "app", "Kiln schedule")?;
    let yard_note = house.save("bo", "yard", "Dock gear")?;
    let home_note = house.save("bo", &house.home, "House gear")?;
    let vault_note = house.save("ana", "personal", "Vault codes")?;
    let kiln = house.thing("app", "Pottery Kiln", "pottery kiln", "machine", "bo")?;
    house.thing("yard", "Dock Crane", "dock crane", "machine", "bo")?;
    let printer = house.thing(
        &house.home,
        "Shared Printer",
        "shared printer",
        "machine",
        "bo",
    )?;
    house.thing("app", "Kiln Scale", "kiln scale", "machine", "bo")?;
    house.thing(&house.home, "Kiln Scale", "kiln scale", "machine", "bo")?;
    house.thing("app", "Oficina", "oficina", "program", "bo")?;
    house.thing("app", "Oficina", "oficina", "site", "bo")?;
    let vault = house.thing("personal", "Vault", "vault", "paper", "ana")?;
    house.alias(&kiln, "The Big Oven", "the big oven", Some(kiln_note))?;
    house.mention(kiln_note, &kiln)?;
    house.mention(yard_note, &kiln)?;
    house.mention(home_note, &printer)?;
    house.mention(vault_note, &printer)?;
    house.mention(vault_note, &vault)?;
    Ok(house)
}

/// Runs the same order as an agent and as a worker from the same folder, and checks that status, answer and refusal are the same.
fn same(house: &Seeing, folder: &str, args: &[&str]) -> TestResult {
    let agent = house.run("bo", folder, args)?;
    let worker = house.run("wil", folder, args)?;
    assert_eq!(agent.code, worker.code, "{folder} {args:?}");
    assert_eq!(agent.stdout, worker.stdout, "{folder} {args:?}");
    assert_eq!(agent.stderr, worker.stderr, "{folder} {args:?}");
    Ok(())
}

// a worker is shown a thing with its alias and its memories as an agent is, and the answer is the same byte for byte.
#[test]
fn a_worker_sees_a_thing_as_an_agent_does() -> TestResult {
    let house = world()?;
    let out = house.shows("wil", "app", &["Pottery Kiln"])?;
    assert_eq!(head(&out), "thing Pottery Kiln | machine | drawer app");
    assert!(
        out.stdout.lines().any(|l| l == "aliases: The Big Oven"),
        "{out:?}"
    );
    assert!(out.stdout.lines().any(|l| l == "memories (2):"), "{out:?}");
    for (folder, args) in [
        ("app", vec!["Pottery Kiln"]),
        ("app", vec!["the big oven"]),
        ("app", vec!["Shared Printer"]),
        ("app", vec!["Dock Crane", "--drawer", "yard"]),
        ("app", vec!["Dock Crane", "--all"]),
        ("yard", vec!["Kiln Scale"]),
    ] {
        same(&house, folder, &args)?;
    }
    // On `--drawer personal`, both an unpermitted agent and a worker are refused with status 1 and no output;
    // the agent is given `admin agent allow`, while the worker is told a worker cannot be allowed there.
    for args in [
        ["Shared Printer", "--drawer", "personal"],
        ["Vault", "--drawer", "personal"],
    ] {
        let agent = house.run("bo", "app", &args)?;
        let worker = house.run("wil", "app", &args)?;
        assert_eq!(agent.code, 1, "{args:?}: {agent:?}");
        assert_eq!(worker.code, 1, "{args:?}: {worker:?}");
        assert_eq!(agent.stdout, "", "{args:?}: {agent:?}");
        assert_eq!(worker.stdout, "", "{args:?}: {worker:?}");
        assert!(
            agent
                .stderr
                .contains("ask the owner to run 'kioku admin agent allow bo --personal'"),
            "{args:?}: {agent:?}"
        );
        assert!(
            worker
                .stderr
                .contains("a worker cannot be allowed in the personal drawer")
                && !worker.stderr.contains("admin agent allow"),
            "{args:?}: {worker:?}"
        );
    }
    Ok(())
}

// the refusals are the same for a worker and for an agent: another drawer, two of one name, a drawer that does not exist, what is not
// there, the personal drawer from outside, and what is badly written.
#[test]
fn a_worker_is_refused_as_an_agent_is() -> TestResult {
    let house = world()?;
    for (folder, args) in [
        ("app", vec!["Dock Crane"]),
        ("app", vec!["Kiln Scale", "--all"]),
        ("app", vec!["oficina"]),
        ("app", vec!["Missing Gear"]),
        ("app", vec!["Vault"]),
        ("app", vec!["Dock Crane", "--drawer", "nowhere"]),
        ("outside", vec!["Pottery Kiln"]),
        ("app", vec!["Pottery Kiln:machin"]),
        ("app", vec![]),
    ] {
        same(&house, folder, &args)?;
        let worker = house.run("wil", folder, &args)?;
        assert!(worker.code == 1 || worker.code == 2, "{args:?}: {worker:?}");
    }
    Ok(())
}

// a worker reads and leaves no mark: nothing is written by reading.
#[test]
fn a_worker_leaves_no_mark_by_reading() -> TestResult {
    let house = world()?;
    let before = house.fingerprint()?;
    house.shows("wil", "app", &["Pottery Kiln"])?;
    house.shows("wil", "app", &["Shared Printer", "--all"])?;
    assert_eq!(house.fingerprint()?, before);
    Ok(())
}

// a worker tied to a drawer sees what a tied agent sees: the memories of its drawer, and an unknown drawer for one it does not see.
#[test]
fn a_tied_worker_sees_what_a_tied_agent_sees() -> TestResult {
    let house = world()?;
    let out = house.shows("wit", "app", &["Pottery Kiln"])?;
    assert!(out.stdout.lines().any(|l| l == "memories (1):"), "{out:?}");
    assert!(!out.stdout.contains("yard"), "{out:?}");
    let crane = house.refuses("wit", "app", &["Dock Crane"], 1)?;
    assert!(!crane.stderr.contains("yard"), "{crane:?}");
    let chosen = house.refuses("wit", "app", &["Dock Crane", "--drawer", "yard"], 1)?;
    assert!(
        chosen.stderr.contains("unknown drawer 'yard'"),
        "{chosen:?}"
    );
    let tia = house.shows("tia", "app", &["Pottery Kiln"])?;
    assert_eq!(out.stdout, tia.stdout);
    Ok(())
}
