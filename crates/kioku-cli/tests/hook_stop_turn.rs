//! The turn and the step as the record tells them: only a line of the person cuts the turn; a compact cuts it too; what
//! a close already bounced in the step is not bounced again, until a note moves the ladder, a task is taken or a compact
//! comes.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use serde_json::{Value, json};
use stops::{Rec, World, notice, said_nothing};

/// A change to the line of the person, to make it another kind of line.
type Form = Box<dyn Fn(&mut Value)>;

/// Closes the turn as `bo` and, when it bounced, leaves the notice in the record like the platform does.
fn turn(world: &World, rec: &mut Rec) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let found = world.close(Some("bo"), rec)?;
    if let Some(text) = &found {
        rec.notice(text);
    }
    Ok(found)
}

// a line of the person is one with text that is not blank, or blocks with no result of a tool, with no `origin` or with
// `human`; anything else in the middle of the turn leaves the turn as it was.
#[test]
fn only_a_line_of_the_person_cuts_the_turn() -> TestResult {
    let world = World::new()?;
    let forms: Vec<Form> = vec![
        Box::new(|v| v["origin"] = json!({"kind": "task-notification"})),
        Box::new(|v| v["isMeta"] = json!(true)),
        Box::new(|v| v["isCompactSummary"] = json!(true)),
        Box::new(|v| v["isSidechain"] = json!(true)),
        Box::new(|v| v["origin"] = json!({"kind": "other"})),
        Box::new(|v| v["origin"] = json!("x")),
        Box::new(|v| v["message"]["content"] = json!("   ")),
        Box::new(|v| v["message"]["content"] = json!([])),
        Box::new(
            |v| v["message"]["content"] = json!([{"type": "tool_result", "tool_use_id": "zz", "content": "ok"}, {"type": "text", "text": "x"}]),
        ),
    ];
    for form in forms {
        let mut rec = world.two_in_forge();
        let mut line = rec.person_line("<task-notification>done</task-notification>");
        form(&mut line);
        rec.raw(&line);
        notice(world.close(Some("bo"), &rec)?)?;
    }
    let cutting: Vec<Form> = vec![
        Box::new(|v| {
            if let Some(map) = v.as_object_mut() {
                map.remove("origin");
            }
        }),
        Box::new(|v| v["origin"] = json!(null)),
        Box::new(|v| v["message"]["content"] = json!([{"type": "text", "text": "and now?"}])),
    ];
    for form in cutting {
        let mut rec = world.two_in_forge();
        let mut line = rec.person_line("and now?");
        form(&mut line);
        rec.raw(&line);
        said_nothing(
            world.close(Some("bo"), &rec)?,
            "a line of the person after the writing",
        )?;
    }
    Ok(())
}

// only the turn of now counts, and a tool in the middle of a turn does not end it.
#[test]
fn only_the_turn_of_now_counts() -> TestResult {
    let world = World::new()?;
    let mut rec = world.two_in_forge();
    rec.person("and now?");
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "writing before the last message of the person",
    )?;
    rec.write(&world.forge.join("latch.rs"));
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "one write after a batch of the turn before",
    )?;
    let mut mid = world.rec();
    mid.person("build")
        .write(&world.forge.join("gate.rs"))
        .bash("ls")
        .write(&world.forge.join("hinge.rs"));
    notice(world.close(Some("bo"), &mid)?)?;
    Ok(())
}

// a compact cuts the turn and the step: what came before it does not count and what came after does.
#[test]
fn a_compact_cuts_the_turn() -> TestResult {
    let world = World::new()?;
    let mut rec = world.two_in_forge();
    rec.compact();
    said_nothing(world.close(Some("bo"), &rec)?, "writing before a compact")?;
    rec.write(&world.forge.join("latch.rs"));
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "one write after the compact",
    )?;
    rec.write(&world.forge.join("bolt.rs"));
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(
        text.contains("latch.rs") && text.contains("bolt.rs") && !text.contains("gate.rs"),
        "{text}"
    );
    Ok(())
}

// the same batch bounces once in a step; a new file or another drawer bounces; the notice of another hook does not
// count; a notice of this very turn covers it even when the platform does not say so.
#[test]
fn each_work_bounces_once_in_a_step() -> TestResult {
    let world = World::new()?;
    let mut rec = world.two_in_forge();
    let first = turn(&world, &mut rec)?;
    notice(first)?;
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "the second close of the same turn, with the notice in the record",
    )?;
    rec.person("again")
        .write(&world.forge.join("gate.rs"))
        .write(&world.forge.join("hinge.rs"));
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "the same batch in the next turn",
    )?;
    rec.write(&world.forge.join("latch.rs"));
    let text = notice(turn(&world, &mut rec)?)?;
    assert!(
        text.contains("1 file of drawer forge")
            && text.contains("latch.rs")
            && !text.contains("gate.rs"),
        "{text}"
    );
    rec.person("elsewhere")
        .write(&world.quarry.join("a.rs"))
        .write(&world.quarry.join("b.rs"));
    let text = notice(turn(&world, &mut rec)?)?;
    assert!(text.contains("quarry") && !text.contains("forge"), "{text}");
    let mut other = world.two_in_forge();
    other.notice_of("SessionStart", "an opening that is not a close");
    notice(world.close(Some("bo"), &other)?)?;
    let mut again = world.two_in_forge();
    again.person("go");
    again
        .write(&world.forge.join("gate.rs"))
        .write(&world.forge.join("hinge.rs"));
    let said = notice(world.close(Some("bo"), &again)?)?;
    again
        .person("once more")
        .write(&world.forge.join("gate.rs"))
        .write(&world.forge.join("hinge.rs"));
    again.notice_of("SessionStart", &said);
    notice(world.close(Some("bo"), &again)?)?;
    Ok(())
}

// a commit is bounced once per drawer in a step.
#[test]
fn a_commit_bounces_once_in_a_step() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go").bash("git commit -m x");
    notice(turn(&world, &mut rec)?)?;
    rec.person("go on").bash("git commit -m y");
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "a second commit in the same step",
    )?;
    let quarry = world.quarry.display().to_string();
    let quarry = quarry
        .strip_prefix(r"\\?\")
        .unwrap_or(&quarry)
        .replace('\\', "/");
    rec.bash(&format!("git -C {quarry} commit -m z"));
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(
        text.contains("a commit in drawer quarry") && !text.contains("drawer forge"),
        "{text}"
    );
    Ok(())
}

// a task taken in the turn starts a new step, and so does one taken in an earlier turn, an order that moves the
// ladder in an earlier turn and a compact; a call that failed starts nothing.
#[test]
fn a_new_step_forgets_what_was_bounced() -> TestResult {
    let world = World::new()?;
    let base = || -> Result<Rec, Box<dyn std::error::Error>> {
        let mut rec = world.two_in_forge();
        notice(turn(&world, &mut rec)?)?;
        Ok(rec)
    };
    let again = |rec: &mut Rec| {
        rec.write(&world.forge.join("gate.rs"))
            .write(&world.forge.join("hinge.rs"));
    };
    let mut in_turn = base()?;
    in_turn.person("next").bash("kioku take forge-1");
    again(&mut in_turn);
    notice(world.close(Some("bo"), &in_turn)?)?;
    // a notice that stands before the take, in the very same turn, is of the step before.
    let mut same_turn = world.two_in_forge();
    let first = notice(world.close(Some("bo"), &same_turn)?)?;
    same_turn.notice(&first).bash("kioku take forge-1");
    notice(world.close(Some("bo"), &same_turn)?)?;
    let mut earlier = base()?;
    earlier
        .person("take it")
        .bash("kioku take forge-1")
        .person("go");
    again(&mut earlier);
    notice(world.close(Some("bo"), &earlier)?)?;
    let mut plug = base()?;
    plug.person("take it")
        .plug_in("kioku", &["take", "forge-1"])
        .person("go");
    again(&mut plug);
    notice(world.close(Some("bo"), &plug)?)?;
    let mut note = base()?;
    note.person("note it")
        .bash("kioku note forge-1 'half way'")
        .person("go");
    again(&mut note);
    notice(world.close(Some("bo"), &note)?)?;
    let mut compact = base()?;
    compact.compact().person("go");
    again(&mut compact);
    notice(world.close(Some("bo"), &compact)?)?;
    let mut failed_take = base()?;
    failed_take
        .person("take it")
        .bash_fails("kioku take forge-1")
        .person("go");
    again(&mut failed_take);
    said_nothing(world.close(Some("bo"), &failed_take)?, "a take that failed")?;
    let mut failed_note = base()?;
    failed_note
        .person("note it")
        .bash_fails("kioku note forge-1 'half way'")
        .person("go");
    again(&mut failed_note);
    said_nothing(world.close(Some("bo"), &failed_note)?, "a note that failed")?;
    let mut read = base()?;
    read.person("look").bash("kioku show forge-1").person("go");
    again(&mut read);
    said_nothing(world.close(Some("bo"), &read)?, "a read")?;
    Ok(())
}

// what a call of the terminal of an earlier turn wrote or committed is not work of this one, not even when its line
// names Kioku, which is when the line is read; the same calls in the turn of now are work.
#[test]
fn what_a_terminal_call_of_an_earlier_turn_did_is_not_work_of_this_one() -> TestResult {
    let world = World::new()?;
    let writes = "echo a > one.rs; echo b > two.rs; kioku show forge-1";
    let commit = "git commit -m kioku && kioku show forge-1";
    for command in [writes, commit] {
        let mut before = world.rec();
        before.person("before").bash(command).person("now");
        said_nothing(world.close(Some("bo"), &before)?, command)?;
        let mut now = world.rec();
        now.person("now").bash(command);
        notice(world.close(Some("bo"), &now)?)?;
    }
    Ok(())
}

// two files with the same path inside two folders of one drawer are two files: telling of one pair does not cover the
// other, and the same pair again is covered.
#[test]
fn the_same_path_in_two_folders_of_a_drawer_is_not_the_same_file() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("first")
        .write(&world.forge.join("x.rs"))
        .write(&world.forge.join("y.rs"));
    let first = notice(world.close(Some("bo"), &rec)?)?;
    rec.notice(&first)
        .person("second")
        .write(&world.extra.join("x.rs"))
        .write(&world.extra.join("y.rs"));
    let second = notice(world.close(Some("bo"), &rec)?)?;
    assert!(second.contains("2 files of drawer forge"), "{second}");
    rec.notice(&second)
        .person("third")
        .write(&world.extra.join("x.rs"))
        .write(&world.extra.join("y.rs"));
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "the pair of the other folder was told",
    )?;
    Ok(())
}
