//! Who runs `kioku admin hookup` and for whom: the owner of the house runs it, for an agent that is registered and is not
//! the owner (a worker is fine, it has fewer permissions and not more); anybody else is refused as for any command of the
//! owner; a house that does not answer is a 3. A refusal writes nothing.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;

use harness::{Out, TestResult};
use hookup::Rig;

const PLATFORMS: [&str; 3] = ["claude-code", "antigravity", "opencode"];

fn first(out: &Out) -> &str {
    out.stderr.lines().next().unwrap_or_default()
}

// the owner runs it with no agent or as itself, for an agent and for a worker.
#[test]
fn the_owner_runs_it_for_an_agent_or_a_worker() -> TestResult {
    let rig = Rig::new(false)?;
    for platform in PLATFORMS {
        for (caller, agent) in [
            (None, "bo"),
            (Some("pat"), "bo"),
            (None, "wil"),
            (None, "tia"),
            (None, "ana"),
        ] {
            let out = rig.raw(platform, agent, caller)?;
            let shown = hookup::parse(&out)?;
            assert_eq!(shown.agent, agent);
        }
    }
    Ok(())
}

// the owner as the agent of the settings is refused: a setting would give the commands of the owner to a model.
#[test]
fn the_owner_as_the_agent_of_the_settings_is_refused() -> TestResult {
    let rig = Rig::new(false)?;
    let before = rig.snapshot()?;
    for platform in PLATFORMS {
        for caller in [None, Some("pat")] {
            let out = rig.raw(platform, "pat", caller)?;
            assert_eq!(out.code, 1, "{out:?}");
            assert!(out.stdout.is_empty(), "{out:?}");
            assert_eq!(
                first(&out),
                "kioku: agent 'pat' is the owner of the house; a platform has to start an agent that is not the owner"
            );
            let hints: Vec<&str> = out.stderr.lines().skip(1).collect();
            assert!(
                !hints.is_empty() && hints.iter().all(|l| l.starts_with("hint: ")),
                "{out:?}"
            );
            assert!(
                hints.join("\n").contains("kioku admin agent add"),
                "{out:?}"
            );
        }
    }
    assert_eq!(rig.snapshot()?, before);
    Ok(())
}

// whoever is not the owner is refused with the words of every command of the owner, and nothing is said or written.
#[test]
fn whoever_is_not_the_owner_is_refused_like_any_command_of_the_owner() -> TestResult {
    let rig = Rig::new(false)?;
    let before = rig.snapshot()?;
    for caller in ["ana", "bo", "wil", "tia"] {
        let listed = rig.call(&["admin", "agent", "list"]).agent(caller).run()?;
        assert_eq!(listed.code, 1, "{listed:?}");
        for platform in PLATFORMS {
            let out = rig.raw(platform, "bo", Some(caller))?;
            assert_eq!(out.code, 1, "{caller}: {out:?}");
            assert!(out.stdout.is_empty(), "{caller}: {out:?}");
            assert_eq!(first(&out), first(&listed), "{caller}");
        }
    }
    let unknown = rig
        .call(&["admin", "hookup", "nowhere", "--agent", "nobody"])
        .agent("bo")
        .run()?;
    assert_eq!(
        first(&unknown),
        "kioku: only the owner can do this; ask the owner"
    );
    assert_eq!(rig.snapshot()?, before);
    Ok(())
}

// the first refusal is the answer: the house, then who runs it, then the platform, then the agent.
#[test]
fn the_first_refusal_is_the_answer() -> TestResult {
    let rig = Rig::new(false)?;
    let platform_first = rig.raw("nowhere", "nobody", None)?;
    assert!(
        first(&platform_first).starts_with("kioku: unknown platform"),
        "{platform_first:?}"
    );
    let agent_second = rig.raw("claude-code", "nobody", None)?;
    assert!(
        first(&agent_second).contains("is not registered"),
        "{agent_second:?}"
    );
    let owner_last = rig.raw("claude-code", "pat", None)?;
    assert!(
        first(&owner_last).contains("is the owner of the house"),
        "{owner_last:?}"
    );
    let owner_unknown = rig.raw("nowhere", "pat", None)?;
    assert!(
        first(&owner_unknown).starts_with("kioku: unknown platform"),
        "{owner_unknown:?}"
    );
    Ok(())
}

// a house that does not answer is a 3 with one line `kioku: ...` and nothing on the standard output; it is judged before
// the platform.
#[test]
fn a_house_that_does_not_answer_is_a_three() -> TestResult {
    let rig = Rig::new(false)?;
    let sandbox = &rig.sandbox;
    let empty = sandbox.root().join("empty");
    std::fs::create_dir_all(&empty)?;
    let broken = sandbox.root().join("broken");
    std::fs::create_dir_all(broken.join(".kioku"))?;
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, just text that is long enough to be taken for a file",
    )?;
    let outside = sandbox.outside();
    let missing = sandbox.root().join("missing");
    let cases: Vec<(Option<String>, &std::path::Path)> = vec![
        (None, &outside),
        (Some(missing.display().to_string()), &outside),
        (Some(empty.display().to_string()), &empty),
        (Some(broken.display().to_string()), &broken),
    ];
    for (home, dir) in cases {
        for platform in ["claude-code", "nowhere"] {
            let call = rig
                .call(&["admin", "hookup", platform, "--agent", "bo"])
                .dir(dir);
            let out = match &home {
                Some(path) => call.home_var(path).run()?,
                None => call.no_home().run()?,
            };
            assert_eq!(out.code, 3, "{home:?}: {out:?}");
            assert!(out.stdout.is_empty(), "{out:?}");
            assert!(first(&out).starts_with("kioku: "), "{out:?}");
            assert!(!out.stderr.contains("kioku unreachable"), "{out:?}");
        }
    }
    Ok(())
}
