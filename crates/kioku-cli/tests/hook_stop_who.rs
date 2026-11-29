//! Who is bounced and by what they see: the agent that writes in Kioku, which the environment says as in the terminal,
//! and only for the drawers it sees. What the input says about who calls or where the house is does not count.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use serde_json::json;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use stops::{Rec, World, notice, said_nothing};

// an agent, the owner and an agent with its own drawers are bounced; a worker, nobody, an agent that does not exist, an
// empty one and one that is not UTF-8 are not.
#[test]
fn the_agent_that_writes_is_bounced_and_the_others_are_not() -> TestResult {
    let world = World::new()?;
    let rec = world.two_in_forge();
    for name in ["bo", "pat", "ted"] {
        notice(world.close(Some(name), &rec)?)?;
    }
    said_nothing(world.close(Some("wil"), &rec)?, "a worker")?;
    said_nothing(world.close(None, &rec)?, "no agent")?;
    said_nothing(
        world.close(Some("zq9"), &rec)?,
        "an agent that does not exist",
    )?;
    said_nothing(world.close(Some(""), &rec)?, "an empty agent")?;
    let odd = world
        .runner()
        .agent_os(OsString::from_vec(vec![0xff, b'a']));
    said_nothing(world.close_run(odd, &rec)?, "an agent that is not UTF-8")?;
    Ok(())
}

// what the input says about who calls or where the house is does not change either.
#[test]
fn what_the_input_says_does_not_change_who_calls_or_the_house() -> TestResult {
    let world = World::new()?;
    let rec = world.two_in_forge();
    let other = world.sb.root().join("other");
    std::fs::create_dir_all(&other)?;
    said_nothing(
        world.close_with(None, &rec, |input| {
            input["agent"] = json!("bo");
            input["KIOKU_AGENT"] = json!("bo");
        })?,
        "an agent that only the input says",
    )?;
    let text = notice(world.close_with(Some("bo"), &rec, |input| {
        let place = other.display().to_string();
        input["KIOKU_HOME"] = json!(place);
        input["home"] = json!(place);
    })?)?;
    assert!(text.contains("forge"), "{text}");
    Ok(())
}

// a tied agent is bounced for what it sees and does not learn that another drawer exists.
#[test]
fn a_tied_agent_is_bounced_only_for_what_it_sees() -> TestResult {
    let world = World::new()?;
    let (quarry, app) = (&world.quarry, &world.app);
    let mut other = world.rec();
    other
        .person("build")
        .write(&quarry.join("a.rs"))
        .write(&quarry.join("b.rs"));
    said_nothing(
        world.close(Some("ted"), &other)?,
        "ted writes in quarry, which it does not see",
    )?;
    let mut both = world.two_in_forge();
    both.write(&quarry.join("a.rs")).write(&quarry.join("b.rs"));
    let text = notice(world.close(Some("ted"), &both)?)?;
    assert!(
        text.contains("forge") && !text.contains("quarry") && !text.contains("a.rs"),
        "{text}"
    );
    let text = notice(world.close(Some("bo"), &both)?)?;
    assert!(text.contains("forge") && text.contains("quarry"), "{text}");
    let mut in_app = world.rec();
    in_app
        .person("build")
        .write(&app.join("a.rs"))
        .write(&app.join("b.rs"));
    assert!(notice(world.close(Some("tia"), &in_app)?)?.contains("app"));
    said_nothing(
        world.close(Some("tia"), &world.two_in_forge())?,
        "tia writes in forge, which it does not see",
    )?;
    Ok(())
}

// the drawer is the deepest one among all that have a folder, whether the caller sees it or not: an agent tied to
// `home` does not get what is in `forge`, and gets what is in the house and in no other drawer.
#[test]
fn the_deepest_drawer_decides_even_when_the_caller_does_not_see_it() -> TestResult {
    let world = World::new()?;
    said_nothing(
        world.close(Some("hh"), &world.two_in_forge())?,
        "hh writes in forge, which it does not see",
    )?;
    let notes = world.house().join("notes");
    std::fs::create_dir_all(&notes)?;
    let mut rec = Rec::new(&world.house());
    rec.person("build")
        .write(&notes.join("a.md"))
        .write(&notes.join("b.md"));
    let text = notice(world.close(Some("hh"), &rec)?)?;
    assert!(text.contains("home") && text.contains("a.md"), "{text}");
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(text.contains("home") && !text.contains("forge"), "{text}");
    let mut split = Rec::new(&world.house());
    split
        .person("build")
        .write(&notes.join("a.md"))
        .write(&world.forge.join("gate.rs"));
    said_nothing(
        world.close(Some("bo"), &split)?,
        "one file in home and one in forge: one in each",
    )?;
    Ok(())
}
