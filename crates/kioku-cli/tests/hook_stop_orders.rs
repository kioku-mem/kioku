//! What moves the ladder: the eleven orders of Kioku that write, seen by the terminal or by the plug-in, where they are
//! looked for and what is not an order; and what does not move it. Moving it at any point of the turn covers the notice.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use stops::{World, notice, said_nothing};

/// The eleven orders, each as a terminal command (the twelfth is the same order called by its whole path).
const MOVING: [&str; 12] = [
    "kioku save --drawer forge --kind lesson 'Gate lesson' 'The gate sags'",
    "cd /somewhere && kioku note forge-1 'half way through the latch'",
    "kioku open --why 'The latch is loose' 'Fit the latch'",
    "kioku park forge-1 --note 'left at the hinge'",
    "kioku close forge-1 --done --proof abc1234 --reason 'the gate shuts'",
    "kioku reopen forge-1 --reason 'it sagged again'",
    "kioku edit forge-1 --title 'Gate without the bar' --reason 'the owner dropped the bar'",
    "kioku move forge-2 --to forge-1 --reason 'the latch goes with the gate'",
    "kioku supersede 12 --reason 'it changed' 'New title' 'New body'",
    "kioku adopt 12",
    "kioku pin 12 CLAUDE.md",
    "KIOKU_AGENT=bo /usr/local/bin/kioku save --drawer forge --kind lesson 'T' 'B'",
];

/// The words of the same eleven for the plug-in.
const PLUG_IN: [&[&str]; 11] = [
    &["save", "--drawer", "forge", "--kind", "lesson", "T", "B"],
    &["note", "forge-1", "text"],
    &["open", "--why", "r", "T"],
    &["park", "forge-1", "--note", "n"],
    &["close", "forge-1", "--done"],
    &["reopen", "forge-1", "--reason", "r"],
    &["edit", "forge-1", "--title", "X", "--reason", "r"],
    &["move", "forge-2", "--to", "forge-1", "--reason", "r"],
    &["supersede", "12", "--reason", "r", "T", "B"],
    &["adopt", "12"],
    &["pin", "12", "CLAUDE.md"],
];

/// Commands that read, take, jot or administer: they do not move the ladder.
const NOT_MOVING: [&str; 13] = [
    "kioku show forge-1 && kioku ladder",
    "kioku list",
    "kioku search gate",
    "kioku brief",
    "kioku health",
    "kioku history forge-1",
    "kioku take forge-1",
    "kioku jot 'a small thing'",
    "kioku session show",
    "kioku session agree key 'work in small steps'",
    "kioku admin doctor",
    "kioku wire 12 --thing 'Pottery Kiln:machine'",
    "echo 'kioku save x y' | wc -c",
];

// each of the eleven covers the notice, before the writing and after it, by the terminal.
#[test]
fn each_of_the_eleven_orders_covers_the_notice_by_the_terminal() -> TestResult {
    let world = World::new()?;
    for order in MOVING {
        let mut after = world.two_in_forge();
        after.bash(order);
        said_nothing(
            world.close(Some("bo"), &after)?,
            &format!("{order} after writing"),
        )?;
        let mut before = world.rec();
        before
            .person("go")
            .bash(order)
            .write(&world.forge.join("gate.rs"))
            .write(&world.forge.join("hinge.rs"));
        said_nothing(
            world.close(Some("bo"), &before)?,
            &format!("{order} before writing"),
        )?;
    }
    Ok(())
}

// the same eleven by the plug-in, whatever the server is called; and what does not move the ladder does not cover it.
#[test]
fn each_of_the_eleven_orders_covers_the_notice_by_the_plug_in() -> TestResult {
    let world = World::new()?;
    for words in PLUG_IN {
        for server in ["kioku", "memory-house", "a_b"] {
            let mut rec = world.two_in_forge();
            rec.plug_in(server, words);
            said_nothing(
                world.close(Some("bo"), &rec)?,
                &format!("{words:?} by {server}"),
            )?;
        }
    }
    for words in [
        &["show", "forge-1"][..],
        &["ladder"],
        &["list"],
        &["take", "forge-1"],
        &["jot", "text"],
        &[],
    ] {
        let mut rec = world.two_in_forge();
        rec.plug_in("kioku", words);
        notice(world.close(Some("bo"), &rec)?)?;
    }
    let mut other_tool = world.two_in_forge();
    other_tool.tool(
        "mcp__other__notkioku",
        &serde_json::json!({"args": ["save"]}),
        &world.forge,
        None,
    );
    other_tool.tool(
        "Task",
        &serde_json::json!({"args": ["save"]}),
        &world.forge,
        None,
    );
    notice(world.close(Some("bo"), &other_tool)?)?;
    Ok(())
}

#[test]
fn what_does_not_move_the_ladder_does_not_cover_the_notice() -> TestResult {
    let world = World::new()?;
    for command in NOT_MOVING {
        let mut rec = world.two_in_forge();
        rec.bash(command);
        notice(world.close(Some("bo"), &rec)?).map_err(|e| format!("{command}: {e}"))?;
    }
    Ok(())
}

// an order is looked for inside `$( )`, backquotes, `bash -c` and `sh -c`, with the backslash and the line break, and
// after each wrapper of the closed list.
#[test]
fn an_order_is_looked_for_in_its_places_and_after_the_wrappers() -> TestResult {
    let world = World::new()?;
    let covered = [
        "ID=$(kioku open --why \"x\" \"Fit the latch\")",
        "N=`kioku save --drawer forge --kind lesson T B`",
        "echo $(kioku note forge-1 hi)",
        "bash -c \"kioku close forge-1 --done\"",
        "sh -c 'kioku note forge-1 hi'",
        "bash -lc \"kioku pin 12 CLAUDE.md\"",
        "kioku \\\n  close forge-1 --done",
        "git add -A && \\\nkioku close forge-1 --done",
        "uv run kioku close forge-1 --done",
        "nohup kioku close forge-1 --done",
        "time kioku close forge-1 --done",
        "command kioku close forge-1 --done",
        "exec kioku close forge-1 --done",
        "env KIOKU_AGENT=bo kioku close forge-1 --done",
        "sudo -u x kioku close forge-1 --done",
        "nice -n 5 kioku close forge-1 --done",
        "if true; then kioku close forge-1 --done; fi",
        "FOO=1 kioku close forge-1 --done",
        "/usr/local/bin/kioku close forge-1 --done",
    ];
    for command in covered {
        let mut rec = world.two_in_forge();
        rec.bash(command);
        said_nothing(world.close(Some("bo"), &rec)?, command)?;
    }
    Ok(())
}

// a word `kioku` that is not the command word, in quotes, in a comment or in the body of a heredoc is not an order, and
// `ssh` and every other command word outside the closed list hide what follows.
#[test]
fn a_word_kioku_that_is_not_the_command_is_not_an_order() -> TestResult {
    let world = World::new()?;
    let not_orders = [
        "echo kioku save",
        "grep -rn kioku save src",
        "ls /usr/bin/kioku note",
        "cat kioku close",
        "ssh other.example \"kioku close forge-1\"",
        "git -C /srv/kioku log",
        "echo '$(kioku close forge-1)'",
        "echo \"kioku close forge-1 --done\"",
        "xargs kioku close",
        "timeout 5 kioku close forge-1",
        "echo hi # kioku close forge-1",
        "cat <<'EOF'\nkioku close forge-1 --done\nEOF",
        "kioku",
        "kioku --version",
        "kioku saved x",
    ];
    for command in not_orders {
        let mut rec = world.two_in_forge();
        rec.bash(command);
        notice(world.close(Some("bo"), &rec)?).map_err(|e| format!("{command}: {e}"))?;
    }
    Ok(())
}

// the text of a brief that says `kioku close` and is written with a heredoc closes nothing.
#[test]
fn an_order_written_in_a_heredoc_that_writes_a_file_closes_nothing() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go")
        .bash("cat > one.rs <<'EOF'\nkioku close forge-1 --done\nEOF")
        .write(&world.forge.join("two.rs"));
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(text.contains("one.rs") && text.contains("two.rs"), "{text}");
    Ok(())
}

// an order of a call that ended with an error did not happen, wherever it was and whatever else was in the call.
#[test]
fn an_order_of_a_failed_call_covers_nothing() -> TestResult {
    let world = World::new()?;
    for command in [
        "kioku close forge-1 --done --proof abc1234 --reason r",
        "kioku close forge-1 --done --reason r && ./test.sh",
        "kioku take forge-1",
    ] {
        let mut rec = world.two_in_forge();
        rec.bash_fails(command);
        notice(world.close(Some("bo"), &rec)?)?;
    }
    let mut plug = world.two_in_forge();
    plug.plug_in_fails("kioku", &["close", "forge-1", "--done"]);
    notice(world.close(Some("bo"), &plug)?)?;
    Ok(())
}

// only a tool whose name begins with `mcp__` and ends with `__kioku` is the plug-in: another name that ends the same, or
// that begins the same, is not, and what it says closes nothing.
#[test]
fn a_tool_that_only_looks_like_the_plug_in_is_not_the_plug_in() -> TestResult {
    let world = World::new()?;
    for name in [
        "tool__kioku",
        "x_mcp__kioku",
        "mcp_srv__kioku",
        "mcp__srv__kioku_x",
    ] {
        let mut rec = world.two_in_forge();
        rec.tool(
            name,
            &serde_json::json!({"args": ["close", "forge-1"]}),
            &world.forge,
            None,
        );
        notice(world.close(Some("bo"), &rec)?)?;
    }
    let mut real = world.two_in_forge();
    real.plug_in("srv", &["close", "forge-1"]);
    said_nothing(world.close(Some("bo"), &real)?, "the plug-in itself")?;
    Ok(())
}
