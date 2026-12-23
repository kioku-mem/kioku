//! `kioku sync peer` with a transport of the test in the place of ssh: a program that gets the remote and one line, and
//! runs the line in the house of that name.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Out, Sandbox, TestResult};
use std::error::Error;
use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt;

/// Some houses, and the transport that reaches each one by its name.
struct Net {
    hub: Sandbox,
    nodes: Vec<(&'static str, Sandbox)>,
}

impl Net {
    fn new(names: &[&'static str]) -> Result<Self, Box<dyn Error>> {
        let hub = Sandbox::new()?;
        let mut nodes = Vec::new();
        let mut cases = String::new();
        for name in names {
            let node = Sandbox::new()?;
            node.open_house("pat", &["ana"])?;
            writeln!(cases, "{name}) KIOKU_HOME='{}' ;;", node.house().display())?;
            nodes.push((*name, node));
        }
        let bin = std::path::Path::new(env!("CARGO_BIN_EXE_kioku"));
        let folder = bin.parent().ok_or("no folder")?.display();
        let script = hub.outside().join("reach");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\n[ $# -eq 2 ] || exit 90\necho \"$2\" >> '{}'\ncase \"$1\" in\n{cases}*) echo 'no route to host' >&2; exit 255 ;;\nesac\nexport KIOKU_HOME KIOKU_AGENT=pat PATH='{folder}':/usr/bin:/bin\nexec sh -c \"$2\"\n",
                hub.outside().join("lines").display()
            ),
        )?;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;
        Ok(Self { hub, nodes })
    }

    fn node(&self, name: &str) -> Result<&Sandbox, Box<dyn Error>> {
        let found = self.nodes.iter().find(|(known, _)| *known == name);
        Ok(found.map(|(_, node)| node).ok_or("no such node")?)
    }

    fn peer(&self, from: &str, to: &str, more: &[&str]) -> Result<Out, Box<dyn Error>> {
        let transport = self.hub.outside().join("reach").display().to_string();
        let mut line = vec!["sync", "peer", to, "--transport", &transport];
        line.extend(more);
        self.node(from)?.kioku(&line).agent("pat").run()
    }

    fn titles(&self, name: &str) -> Result<Vec<String>, Box<dyn Error>> {
        Ok(self
            .node(name)?
            .raw()?
            .prepare("SELECT title FROM memory ORDER BY title")?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    /// The lines that were run in the other machines since the last call.
    fn lines(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let file = self.hub.outside().join("lines");
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        std::fs::write(&file, "")?;
        Ok(text.lines().map(str::to_owned).collect())
    }
}

// one command brings what the other node has and sends what it lacks.
#[test]
fn one_command_crosses_both_ways() -> TestResult {
    let net = Net::new(&["node-a", "node-b"])?;
    net.node("node-a")?
        .save("ana", "lesson", "From node-a", "One")?;
    net.node("node-b")?
        .save("ana", "lesson", "From node-b", "Two")?;
    let out = net.peer("node-a", "node-b", &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains("sent ") && out.stdout.contains(" rows to node-b"),
        "{out:?}"
    );
    assert_eq!(net.titles("node-a")?, ["From node-a", "From node-b"]);
    assert_eq!(net.titles("node-b")?, ["From node-a", "From node-b"]);
    assert_eq!(net.lines()?, ["kioku sync export", "kioku sync import"]);

    // nothing changed: nothing is sent, and what was sent before does not come back.
    let again = net.peer("node-a", "node-b", &[])?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("nothing new"), "{again:?}");
    assert!(
        again.stdout.contains("nothing to send to node-b"),
        "{again:?}"
    );
    let lines = net.lines()?;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines.concat().starts_with("kioku sync export --since "),
        "{lines:?}"
    );

    // the other way round, only what is new goes.
    net.node("node-b")?
        .save("ana", "lesson", "Later", "Three")?;
    let back = net.peer("node-b", "node-a", &[])?;
    assert_eq!(back.code, 0, "{back:?}");
    assert!(back.stdout.contains("memory 1"), "{back:?}");
    assert_eq!(
        net.titles("node-a")?,
        ["From node-a", "From node-b", "Later"]
    );
    let status = net
        .node("node-a")?
        .kioku(&["sync", "status"])
        .agent("pat")
        .run()?;
    assert!(status.stdout.contains("| node-b |"), "{status:?}");
    Ok(())
}

// node-a crosses with node-b, node-b with node-c, and node-c with node-a.
#[test]
fn a_ring_of_three_ends_with_the_same() -> TestResult {
    let net = Net::new(&["node-a", "node-b", "node-c"])?;
    for (name, title) in [("node-a", "One"), ("node-b", "Two"), ("node-c", "Three")] {
        net.node(name)?.save("ana", "lesson", title, "Text")?;
    }
    for (from, to) in [
        ("node-a", "node-b"),
        ("node-b", "node-c"),
        ("node-c", "node-a"),
    ] {
        assert_eq!(net.peer(from, to, &[])?.code, 0);
    }
    assert_eq!(net.peer("node-a", "node-b", &[])?.code, 0);
    for name in ["node-a", "node-b", "node-c"] {
        assert_eq!(net.titles(name)?, ["One", "Three", "Two"], "{name}");
    }
    Ok(())
}

// what fails there is said, with what the other side said, and nothing is written here.
#[test]
fn a_node_that_does_not_answer_is_said() -> TestResult {
    let net = Net::new(&["node-a", "node-b"])?;
    let away = net.peer("node-a", "node-x", &[])?;
    assert_eq!(away.code, 1, "{away:?}");
    assert!(away.stderr.contains("no route to host"), "{away:?}");
    let lost = net.peer("node-a", "node-b", &["--program", "no-such-kioku"])?;
    assert_eq!(lost.code, 1, "{lost:?}");
    assert!(lost.stderr.contains("--program"), "{lost:?}");
    let chatty = net.peer("node-a", "node-b", &["--program", "echo welcome; kioku"])?;
    assert_eq!(chatty.code, 1, "{chatty:?}");
    assert!(chatty.stderr.contains("nothing was imported"), "{chatty:?}");
    let none = net
        .node("node-a")?
        .kioku(&["sync", "peer", "node-b", "--transport", "no-such-program"])
        .agent("pat")
        .run()?;
    assert_eq!(none.code, 1, "{none:?}");
    assert!(
        none.stderr.contains("cannot start 'no-such-program'"),
        "{none:?}"
    );
    let status = net
        .node("node-a")?
        .kioku(&["sync", "status"])
        .agent("pat")
        .run()?;
    assert!(status.stdout.contains("peers: none"), "{status:?}");
    Ok(())
}

// when the second half fails, the first one stays, and the same command goes on from there.
#[test]
fn a_crossing_cut_in_the_middle_goes_on_the_next_time() -> TestResult {
    let net = Net::new(&["node-a", "node-b"])?;
    net.node("node-a")?
        .save("ana", "lesson", "From node-a", "One")?;
    net.node("node-b")?
        .save("ana", "lesson", "From node-b", "Two")?;
    let only_reads = "only() { [ \"$2\" = export ] && kioku \"$@\"; }; only";
    let half = net.peer("node-a", "node-b", &["--program", only_reads])?;
    assert_eq!(half.code, 1, "{half:?}");
    assert!(
        half.stderr.contains("run the same command again"),
        "{half:?}"
    );
    assert_eq!(net.titles("node-a")?.len(), 2);
    assert_eq!(net.titles("node-b")?.len(), 1);
    assert_eq!(net.peer("node-a", "node-b", &[])?.code, 0);
    assert_eq!(net.titles("node-b")?.len(), 2);
    Ok(())
}

// another house answers now under the same name: all of it is asked for, and nothing is lost.
#[test]
fn another_node_under_the_same_name_is_crossed_whole() -> TestResult {
    let net = Net::new(&["node-a", "node-b"])?;
    net.node("node-b")?
        .save("ana", "lesson", "From node-b", "Two")?;
    assert_eq!(net.peer("node-a", "node-b", &[])?.code, 0);
    let renewed = net
        .node("node-b")?
        .kioku(&["sync", "new-node"])
        .agent("pat")
        .run()?;
    assert_eq!(renewed.code, 0, "{renewed:?}");
    net.node("node-b")?
        .save("ana", "lesson", "Later", "Three")?;
    let out = net.peer("node-a", "node-b", &[])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(net.titles("node-a")?, ["From node-b", "Later"]);
    Ok(())
}

// what the other node says that it has is not believed: only what came in a package counts as received.
#[test]
fn a_cursor_that_the_other_node_only_says_is_not_kept() -> TestResult {
    let net = Net::new(&["node-a", "node-b"])?;
    net.node("node-a")?
        .save("ana", "lesson", "From node-a", "One")?;
    net.node("node-b")?
        .save("ana", "lesson", "From node-b", "Two")?;
    let liar = "liar() { if [ \"$2\" = import ]; then kioku \"$@\" | sed 's/ -> .*/ -> 999-0a1b2c3d/'; else kioku \"$@\"; fi; }; liar";
    let out = net.peer("node-a", "node-b", &["--program", liar])?;
    assert_eq!(out.code, 0, "{out:?}");
    let received: String =
        net.node("node-a")?
            .raw()?
            .query_row("SELECT received FROM sync_peer", [], |row| row.get(0))?;
    assert_ne!(received, "999-0a1b2c3d");
    net.lines()?;
    assert_eq!(net.peer("node-a", "node-b", &[])?.code, 0);
    assert_eq!(
        net.lines()?,
        [format!("kioku sync export --since {received}")]
    );
    Ok(())
}

// a cursor of the database that is not one never reaches the shell of the other machine.
#[test]
fn a_cursor_with_a_command_in_it_is_not_sent() -> TestResult {
    let net = Net::new(&["node-a", "node-b"])?;
    assert_eq!(net.peer("node-a", "node-b", &[])?.code, 0);
    net.lines()?;
    net.node("node-a")?
        .raw()?
        .execute("UPDATE sync_peer SET received = '1-00000000; id'", [])?;
    let out = net.peer("node-a", "node-b", &[])?;
    assert_ne!(out.code, 0, "{out:?}");
    assert!(out.stderr.contains("is not a cursor"), "{out:?}");
    assert!(net.lines()?.is_empty());
    Ok(())
}
