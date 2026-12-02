//! What the tests of the stop of `kioku wire` add to the house of the tests of `kioku thing`: running `wire` and asking what it did,
//! with the text that a stop says written out.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::harness::Out;
use crate::seeing::{Res, Seeing};

/// The three ways out that every stop closes with.
pub const EXITS: &str = "if it is one of those, name it with its kind: --thing \"<name>:<kind>\"\n\
if the memory calls one of those by another name, give it as an alias: --alias \"<the name the memory uses> = <name>:<kind>\"\n\
if it is another thing, repeat the same command with --new\n";

/// The whole text of a stop of memory `memory`, with the lines of its blocks in `body`.
pub fn stop_text(memory: i64, body: &[&str]) -> String {
    let mut text =
        format!("stopped before wiring #{memory} | these new things look like others that exist\n");
    for line in body {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(EXITS);
    text
}

/// The lines of a block, from the text after `also, these new things look like others that exist:` to the end, without the exits.
pub fn blocks_of(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| *line != "also, these new things look like others that exist:")
        .skip(1)
        .take_while(|line| line.starts_with("  "))
        .collect()
}

impl Seeing {
    /// Runs `kioku wire <memory> <args>` as `agent`, whatever it answers.
    pub fn wire_out(&self, agent: &str, memory: i64, args: &[&str]) -> Res<Out> {
        let number = memory.to_string();
        let mut words = vec!["wire", number.as_str()];
        words.extend_from_slice(args);
        self.sandbox.kioku(&words).agent(agent).run()
    }

    /// Runs `wire` and checks that it was done: status 0 and nothing on the error output.
    pub fn wired(&self, agent: &str, memory: i64, args: &[&str]) -> Res<Out> {
        let out = self.wire_out(agent, memory, args)?;
        assert_eq!(out.code, 0, "{args:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{args:?}: {out:?}");
        Ok(out)
    }

    /// Runs `wire` and checks that it stopped: status 4, the whole answer on the normal output, nothing on the error output and
    /// nothing written.
    pub fn stopped(&self, agent: &str, memory: i64, args: &[&str]) -> Res<Out> {
        let before = self.fingerprint()?;
        let out = self.wire_out(agent, memory, args)?;
        assert_eq!(out.code, 4, "{args:?}: {out:?}");
        assert!(out.stderr.is_empty(), "{args:?}: {out:?}");
        assert!(
            out.stdout.starts_with(&format!(
                "stopped before wiring #{memory} | these new things look like others that exist\n"
            )),
            "{args:?}: {out:?}"
        );
        assert!(out.stdout.ends_with(EXITS), "{args:?}: {out:?}");
        assert_eq!(self.fingerprint()?, before, "{args:?} stopped and wrote");
        assert!(
            !out.stdout.chars().any(|c| c.is_control() && c != '\n'),
            "{args:?}: a control character in {out:?}"
        );
        Ok(out)
    }

    /// Runs `wire` and checks that it was refused with `code`: the cause on the error output, which starts with `kioku: `, nothing
    /// on the normal output and nothing written.
    pub fn wire_refused(&self, agent: &str, memory: i64, args: &[&str], code: i32) -> Res<Out> {
        let before = self.fingerprint()?;
        let out = self.wire_out(agent, memory, args)?;
        assert_eq!(out.code, code, "{agent}: {args:?}: {out:?}");
        assert!(out.stderr.starts_with("kioku: "), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        assert_eq!(
            self.fingerprint()?,
            before,
            "{args:?} was refused and wrote"
        );
        assert!(
            !out.stderr.chars().any(|c| c.is_control() && c != '\n'),
            "{args:?}: a control character in {out:?}"
        );
        Ok(out)
    }

    /// How many things live in a drawer.
    pub fn things_in(&self, drawer: &str) -> Res<String> {
        self.cell(&format!(
            "SELECT count(*) FROM thing WHERE drawer = '{drawer}'"
        ))
    }
}
