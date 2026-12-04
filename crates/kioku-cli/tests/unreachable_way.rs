//! The line of a house that does not answer, `kioku unreachable | <cause> | <way>`, for every cause there is, from
//! every command that says it (`health` and the forms of `brief`): the cause says what happened, the last part says
//! where to look and whom to tell, and nothing is written.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/reader.rs"]
mod reader;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use reader::tree;
use std::error::Error;
use std::path::PathBuf;
use tasks::ready;

/// The commands that say the line, through the one function they share.
const COMMANDS: [&[&str]; 4] = [
    &["health"],
    &["brief"],
    &["brief", "--all"],
    &["brief", "--drawer", "app"],
];

/// A house that does not answer: the value of `KIOKU_HOME` (none when it is not set), the folder to run in and what
/// the cause has to say.
struct Broken {
    home: Option<String>,
    dir: PathBuf,
    cause: &'static str,
}

fn run(sandbox: &Sandbox, broken: &Broken, args: &[&str]) -> Result<Out, Box<dyn Error>> {
    let mut run = sandbox.kioku(args).agent("ana").dir(&broken.dir);
    run = match &broken.home {
        Some(home) => run.home_var(home),
        None => run.no_home(),
    };
    run.run()
}

/// Every way a house can fail to answer that the program can be made to show.
fn causes(sandbox: &Sandbox) -> Result<Vec<(&'static str, Broken)>, Box<dyn Error>> {
    let root = sandbox.root();
    let at = |name: &str| root.join(name);
    let text = |path: &PathBuf| path.display().to_string();
    let mut all = Vec::new();
    all.push((
        "no house",
        Broken {
            home: None,
            dir: sandbox.outside(),
            cause: "no house found: set KIOKU_HOME",
        },
    ));
    all.push((
        "folder that does not exist",
        Broken {
            home: Some(text(&at("nowhere"))),
            dir: sandbox.outside(),
            cause: "which is not a folder that exists",
        },
    ));
    let bare = at("bare");
    std::fs::create_dir_all(&bare)?;
    all.push((
        "folder with no database",
        Broken {
            home: Some(text(&bare)),
            dir: bare,
            cause: "it has no .kioku/kioku.db",
        },
    ));
    let broken = at("broken");
    std::fs::create_dir_all(broken.join(".kioku"))?;
    std::fs::write(
        broken.join(".kioku").join("kioku.db"),
        "this is not a database, just text that is long enough to be taken for a file",
    )?;
    all.push((
        "database that is text",
        Broken {
            home: Some(text(&broken)),
            dir: broken,
            cause: "the database file is damaged or is not a database",
        },
    ));
    let zero = at("zero");
    std::fs::create_dir_all(zero.join(".kioku"))?;
    std::fs::write(zero.join(".kioku").join("kioku.db"), "")?;
    all.push((
        "database of zero bytes",
        Broken {
            home: Some(text(&zero)),
            dir: zero,
            cause: "the file is not a Kioku database",
        },
    ));
    let other = at("other");
    std::fs::create_dir_all(other.join(".kioku"))?;
    rusqlite::Connection::open(other.join(".kioku").join("kioku.db"))?
        .execute_batch("CREATE TABLE x (a)")?;
    all.push((
        "database of another program",
        Broken {
            home: Some(text(&other)),
            dir: other,
            cause: "the file is not a Kioku database",
        },
    ));
    all.push((
        "variable set and empty",
        Broken {
            home: Some(String::new()),
            dir: sandbox.outside(),
            cause: "KIOKU_HOME is set but empty",
        },
    ));
    Ok(all)
}

fn parts(line: &str) -> Vec<&str> {
    line.split(" | ").collect()
}

/// The last part of a line of a house that does not answer, after checking the whole line.
fn way_of<'a>(out: &'a Out, cause: &str) -> &'a str {
    assert_eq!(out.code, 3, "{out:?}");
    assert!(out.stderr.is_empty(), "{out:?}");
    assert_eq!(out.stdout.lines().count(), 1, "{out:?}");
    assert!(out.stdout.ends_with('\n'), "{out:?}");
    assert!(
        out.stdout
            .bytes()
            .all(|byte| byte == b'\n' || (0x20..0x7f).contains(&byte)),
        "a control byte or a letter that is not ASCII: {out:?}"
    );
    let line = out.stdout.trim_end_matches('\n');
    let parts = parts(line);
    assert!(parts.len() >= 3, "{out:?}");
    assert_eq!(parts.first(), Some(&"kioku unreachable"), "{out:?}");
    let way = parts.last().copied().unwrap_or_default();
    let middle = parts
        .get(1..parts.len().saturating_sub(1))
        .unwrap_or_default()
        .join(" | ");
    assert!(middle.contains(cause), "the cause changed: {out:?}");
    assert!(way.contains("KIOKU_HOME"), "{out:?}");
    assert!(way.contains("owner"), "{out:?}");
    way
}

// every cause, in every command that says the line: the same line, the cause of before in the middle and the way
// at the end, and nothing created, removed or changed in the house that was given or in the folder it runs in.
#[test]
fn every_cause_gets_the_way_from_every_command_and_leaves_nothing() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut ways = Vec::new();
    for (name, broken) in causes(&sandbox)? {
        let health = run(&sandbox, &broken, &["health"])?;
        let health_way = way_of(&health, broken.cause).to_owned();
        for args in COMMANDS {
            // the first run may leave its mark on a file that is not a database of the program; later runs may not
            run(&sandbox, &broken, args)?;
            let before = tree(sandbox.root())?;
            let out = run(&sandbox, &broken, args)?;
            assert_eq!(
                way_of(&out, broken.cause),
                health_way,
                "{name} {args:?}: {out:?}"
            );
            assert_eq!(out.stdout, health.stdout, "{name} {args:?}: {out:?}");
            assert_eq!(tree(sandbox.root())?, before, "{name} {args:?} wrote");
        }
        ways.push(health_way);
    }
    assert!(
        ways.windows(2).all(|pair| pair.first() == pair.get(1)),
        "{ways:?}"
    );
    Ok(())
}

// a database that nobody can read.
#[test]
fn a_database_that_cannot_be_read_gets_the_same_way() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let (sandbox, _) = ready()?;
    let plain = run(&sandbox, &causes(&sandbox)?[0].1, &["health"])?;
    let expected = way_of(&plain, "no house found").to_owned();
    let copy = sandbox.root().join("locked");
    std::fs::create_dir_all(copy.join(".kioku"))?;
    let database = copy.join(".kioku").join("kioku.db");
    std::fs::copy(sandbox.database(), &database)?;
    std::fs::set_permissions(&database, std::fs::Permissions::from_mode(0o000))?;
    if std::fs::File::open(&database).is_ok() {
        // somebody who can read everything cannot be locked out; the cause is not there to measure
        return Ok(());
    }
    let broken = Broken {
        home: Some(copy.display().to_string()),
        dir: copy,
        cause: "database error",
    };
    for args in COMMANDS {
        let out = run(&sandbox, &broken, args)?;
        assert_eq!(way_of(&out, broken.cause), expected, "{args:?} {out:?}");
    }
    Ok(())
}

// the cause that comes from the review of the file when it is opened keeps its own words and gets the way after them.
#[test]
fn a_database_that_fails_its_review_keeps_its_cause_and_gets_the_way() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain = run(&sandbox, &causes(&sandbox)?[0].1, &["health"])?;
    let expected = way_of(&plain, "no house found").to_owned();
    sandbox.save("ana", "lesson", "One", "body one")?;
    {
        let raw = sandbox.raw()?;
        let triggers: Vec<String> = raw
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'memory'",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        for name in triggers {
            raw.execute_batch(&format!("DROP TRIGGER \"{name}\""))?;
        }
        raw.execute_batch("PRAGMA ignore_check_constraints = ON; UPDATE memory SET kind = 'zzz'")?;
    }
    // the check of the whole file runs when there is no record of one that passed: the saving left one
    std::fs::remove_file(sandbox.house().join(".kioku").join("last-check"))?;
    let broken = Broken {
        home: Some(sandbox.house().display().to_string()),
        dir: sandbox.house(),
        cause: "the database file failed its health check; restore it from a copy",
    };
    let health = run(&sandbox, &broken, &["health"])?;
    assert_eq!(way_of(&health, broken.cause), expected, "{health:?}");
    for args in COMMANDS {
        let out = run(&sandbox, &broken, args)?;
        assert_eq!(out.stdout, health.stdout, "{args:?} {out:?}");
        assert_eq!(way_of(&out, broken.cause), expected, "{args:?} {out:?}");
    }
    Ok(())
}

// a house that is named with a line break, the words of the line itself and an escape does not make another line or
// a control byte, and the way is the one of every other cause: a fixed text that repeats nothing of the caller.
#[test]
fn a_hostile_path_of_the_house_gives_one_line_and_the_same_way() -> TestResult {
    let (sandbox, _) = ready()?;
    let plain = run(&sandbox, &causes(&sandbox)?[0].1, &["health"])?;
    let expected = way_of(&plain, "no house found").to_owned();
    let hostile = format!(
        "{}/no\nkioku unreachable | fake\x1b[31m",
        sandbox.root().display()
    );
    let broken = Broken {
        home: Some(hostile),
        dir: sandbox.outside(),
        cause: "which is not a folder that exists",
    };
    for args in COMMANDS {
        let out = run(&sandbox, &broken, args)?;
        assert_eq!(way_of(&out, broken.cause), expected, "{args:?} {out:?}");
        assert!(!out.stdout.contains('\u{1b}'), "{out:?}");
        let way_line = out
            .stdout
            .trim_end()
            .rsplit(" | ")
            .next()
            .unwrap_or_default();
        assert!(!way_line.contains("fake"), "{out:?}");
    }
    Ok(())
}

// whoever calls gets the same line: nobody, an agent, a worker, an agent the house does not know.
#[test]
fn whoever_calls_gets_the_same_line() -> TestResult {
    let (sandbox, _) = ready()?;
    let broken = &causes(&sandbox)?[1].1;
    let home = broken.home.clone().unwrap_or_default();
    let mut lines = Vec::new();
    for agent in [None, Some("ana"), Some("wil"), Some("zed")] {
        for args in COMMANDS {
            let mut call = sandbox.kioku(args).home_var(&home).dir(&broken.dir);
            if let Some(agent) = agent {
                call = call.agent(agent);
            }
            let out = call.run()?;
            way_of(&out, broken.cause);
            lines.push(out.stdout);
        }
    }
    assert!(
        lines.windows(2).all(|pair| pair.first() == pair.get(1)),
        "{lines:?}"
    );
    Ok(())
}

// the other lines of health do not change: it keeps its three parts when a step fails and its own line when all is well.
#[test]
fn the_other_lines_of_health_keep_their_parts() -> TestResult {
    let (sandbox, _) = ready()?;
    let stranger = sandbox.kioku(&["health"]).agent("zed").run()?;
    assert_eq!(stranger.code, 1, "{stranger:?}");
    assert_eq!(parts(stranger.stdout.trim_end()).len(), 3, "{stranger:?}");
    assert!(
        stranger.stdout.starts_with("kioku fails | agent | "),
        "{stranger:?}"
    );
    let well = sandbox.kioku(&["health"]).agent("ana").run()?;
    assert_eq!(
        well.stdout, "kioku ok | memories 0 | current 0 | jots 0\n",
        "{well:?}"
    );
    Ok(())
}
