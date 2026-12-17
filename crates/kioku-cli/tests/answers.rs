//! The questions of a package: `kioku admin install --package <folder> --answer <id>=<value>` takes what the person answered,
//! fills with it the files of the package that ask to be filled, and puts it where the settings and the requirements of the
//! package name it. The program asks nothing: the answers come on the command line. Each test starts the executable from
//! outside, with a throwaway `HOME` and a copy of the made-up package of `tests/fixtures/answers`.
#![cfg(unix)]

#[path = "support/answers.rs"]
mod answers;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/package.rs"]
mod package;
#[path = "support/undo.rs"]
mod undo;

use answers::{FILLED, RAW, ZEB, copy, filled, fixture, install, set};
use harness::TestResult;
use machine::{Machine, SETTINGS, text, world};
use package::{change, claude, opencode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::path::Path;
use undo::{manifest, parsed};

const NAME_ZEB: &str = "name=Zebulon";

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").ok();
            hex
        })
}

/// What the filled file holds in the folder `dir`, for the answers `name` and `language`.
fn wanted(
    machine: &Machine,
    dir: &Path,
    (name, language): (&str, &str),
) -> Result<String, Box<dyn std::error::Error>> {
    let user = machine.user();
    let package = text(&std::fs::canonicalize(dir)?);
    Ok(format!(
        "# Greeter\n\nThe owner of the house is pat, and this agent is bo.\nGreet {name} in {language}.\nHouse {}, home {}, package {package}, settings {{}}.\nBraces that are not a mark stay as they are: {{ {{x}} }} and {{{{ spaced }}}}.\n",
        machine.house(),
        text(&user),
    ))
}

// A1, A3. The answers come by `--answer`, a question without one takes its default, and a file that asks to be filled gets
// them, with the folder of the package, the home, the house, the owner, the agent and, in each tool, the folder of that tool.
// A file that does not ask is copied byte for byte, marks and all.
#[test]
fn a_filled_file_gets_the_answers_and_the_marks() -> TestResult {
    let machine = Machine::new(&["claude", "opencode"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let shape = wanted(&machine, &dir, (ZEB, "en"))?;
    for folder in [claude(&user), opencode(&user)] {
        let found = std::fs::read_to_string(folder.join(FILLED))?;
        assert_eq!(found, shape.replace("{}", &text(&folder)));
    }
    let raw = std::fs::read(claude(&user).join(RAW))?;
    assert_eq!(raw, std::fs::read(fixture().join("paper/raw.md"))?);
    Ok(())
}

// A2. A question without an answer and without a default refuses the run, the preview too, with a line for each one that is
// missing and its text; an answer to a question that the package does not ask, or out of its closed list, is refused.
#[test]
fn an_answer_that_is_missing_or_not_asked_refuses_the_run() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    change(&dir, |list| {
        if let Some(Value::Object(second)) = list.pointer_mut("/questions/1") {
            second.remove("default");
        }
    })?;
    let missing = "kioku: the package greeter asks questions that have no answer and no default\nquestion name | en: What is your name?\nquestion language | en: Which language should the agent speak?\nhint: give each one with --answer <id>=<value>\n";
    let dir_ok = copy(&machine)?;
    let cases: [(&Path, &[&str], &str); 3] = [
        (&dir, &[], missing),
        (
            &dir_ok,
            &["--answer", NAME_ZEB, "--answer", "color=red"],
            "kioku: --answer color names no question of the package greeter\n",
        ),
        (
            &dir_ok,
            &["--answer", "language=fr", "--answer", NAME_ZEB],
            "kioku: --answer language is fr, which is not one of en, es\n",
        ),
    ];
    let before = world(&[&user])?;
    for (folder, given, said) in cases {
        for yes in [&[][..], &["--yes"][..]] {
            let args: Vec<&str> = given.iter().chain(yes).copied().collect();
            let out = install(&machine, folder, &args)?;
            assert_eq!(out.code, 1, "{args:?}: {out:?}");
            assert_eq!(out.stderr, said, "{args:?}");
            assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
            assert_eq!(world(&[&user])?, before, "{args:?}");
        }
    }
    Ok(())
}

// A4. In the settings and in the requirements of a package, the mark of an answer becomes the answer.
#[test]
fn the_answers_go_in_settings_and_requirements() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let mark = "{{user_dir}}/{{answer.name}}.mark";
    let named = json!({
        "name": "named",
        "check": ["/bin/sh", "-c", "test -f \"$0\"", mark],
        "install": {std::env::consts::OS: ["/bin/sh", "-c", ": > \"$0\"", mark]}
    });
    set(&dir, ("", None), "requires", json!([named]))?;
    let args = ["--answer", NAME_ZEB, "--answer", "language=es", "--yes"];
    let out = install(&machine, &dir, &args)?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(user.join(format!("{ZEB}.mark")).exists());
    let settings = parsed(&user.join(SETTINGS))?;
    let language = settings.pointer("/env/GREETER_LANGUAGE");
    assert_eq!(language, Some(&json!("es")));
    Ok(())
}

// A5. The record of a filled file has the SHA-256 of what was written, and the manifest says which questions were answered,
// never the answers.
#[test]
fn the_manifest_keeps_which_questions_were_answered() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let manifest = manifest(&user)?;
    assert_eq!(manifest.get("answered"), Some(&json!(["name"])));
    assert!(!manifest.to_string().contains(ZEB));
    let path = text(&filled(&user));
    let record = (manifest.get("files").and_then(Value::as_array))
        .and_then(|all| all.iter().find(|one| one.get("path") == Some(&json!(path))))
        .ok_or("no record of the filled file")?;
    let written = sha(&std::fs::read(filled(&user))?);
    assert_eq!(record.get("sha256"), Some(&json!(written)));
    Ok(())
}

// A6. The same answers again change nothing. Other answers write again the filled file that the installer put and nobody
// changed, and `uninstall` still takes it away; a filled file that its owner changed is refused, as any file.
#[test]
fn other_answers_write_again_a_filled_file_that_nobody_changed() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let dir = copy(&machine)?;
    let path = text(&filled(&user));
    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let first = manifest(&user)?;
    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout.contains(&format!("file {path} | unchanged\n")),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("installed | files 0 | commands 0 | nothing needed writing\n")
    );
    assert_eq!(manifest(&user)?, first);

    let out = install(&machine, &dir, &["--answer", "name=Ada"])?;
    let again = format!("file {path} | would update | filled again | would back up\n");
    assert!(out.stdout.contains(&again), "{out:?}");
    let out = install(&machine, &dir, &["--answer", "name=Ada", "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(std::fs::read_to_string(filled(&user))?.contains("Greet Ada in en.\n"));
    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(!filled(&user).exists());

    let out = install(&machine, &dir, &["--answer", NAME_ZEB, "--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let mut edited = std::fs::read_to_string(filled(&user))?;
    edited.push_str("A line of the owner.\n");
    std::fs::write(filled(&user), &edited)?;
    let out = install(&machine, &dir, &["--answer", "name=Ada", "--yes"])?;
    assert_eq!(out.code, 1, "{out:?}");
    let refused = format!("kioku: {path} exists and is not from this installer");
    assert!(out.stderr.starts_with(&refused), "{out:?}");
    assert_eq!(std::fs::read_to_string(filled(&user))?, edited);
    Ok(())
}

/// A change of a copy of the made-up package, and what its refusal says.
type Spoil = (Box<dyn Fn(&Path) -> TestResult>, &'static str);

fn field(
    list: &'static str,
    number: Option<usize>,
    name: &'static str,
    value: Value,
) -> Box<dyn Fn(&Path) -> TestResult> {
    Box::new(move |dir| set(dir, (list, number), name, value.clone()))
}

fn paper(bytes: &'static [u8]) -> Box<dyn Fn(&Path) -> TestResult> {
    Box::new(move |dir| Ok(std::fs::write(dir.join("paper/greeter.md"), bytes)?))
}

// A11, A3. Questions or checks that are not right, and a filled file that is not text or has a mark that is none of the
// known ones, refuse the whole package, with or without `--yes`, with one line that says what.
#[test]
fn questions_and_checks_that_are_not_right_are_refused_whole() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let cases: Vec<Spoil> = vec![
        (
            field("", None, "questions", json!({})),
            "`questions` is not a list",
        ),
        (
            field("questions", Some(0), "id", json!("bad id")),
            "questions 1 has an id that is not made of letters, digits and dashes",
        ),
        (
            field("questions", Some(1), "id", json!("name")),
            "two questions have the id name",
        ),
        (
            field("questions", Some(0), "text", json!("What?")),
            "questions 1 has no object of texts `text`",
        ),
        (
            field("questions", Some(1), "default", json!("fr")),
            "questions 2 has a default that is not one of its choices",
        ),
        (
            field("", None, "checks", json!({})),
            "`checks` is not a list",
        ),
        (
            field("checks", Some(0), "name", json!(5)),
            "checks 1 has no text `name`",
        ),
        (
            field("checks", Some(0), "command", json!("greet")),
            "checks 1 has no list of texts `command`",
        ),
        (
            field("checks", Some(0), "agents", json!(["cursor"])),
            "unknown platform 'cursor'; the platforms are claude-code, antigravity, opencode",
        ),
        (
            field(
                "checks",
                Some(0),
                "agents",
                json!(["claude-code", "opencode"]),
            ),
            "checks 1 has {{agent_dir}} and is not for one agent",
        ),
        (
            field("checks", Some(0), "status", json!("0")),
            "checks 1 has no number `status`",
        ),
        (
            field("files", Some(0), "fill", json!("yes")),
            "files 1 has a `fill` that is not true or false",
        ),
        (
            paper(&[0x48, 0xff, 0xfe]),
            "the file paper/greeter.md asks to be filled and is not text in UTF-8",
        ),
        (
            paper(b"Hello {{nope}}.\n"),
            "the file paper/greeter.md has the mark {{nope}}, which is not a mark of a filled file",
        ),
        (
            paper(b"Hello {{answer.color}}.\n"),
            "the file paper/greeter.md has the mark {{answer.color}}, which is not a mark of a filled file",
        ),
    ];
    for (spoil, what) in cases {
        machine.reset(&["claude"])?;
        let dir = copy(&machine)?;
        spoil(&dir)?;
        let before = world(&[&user])?;
        for args in [
            &["--answer", NAME_ZEB][..],
            &["--answer", NAME_ZEB, "--yes"][..],
        ] {
            let out = install(&machine, &dir, args)?;
            assert_eq!(out.code, 1, "{what}: {out:?}");
            let line = format!("kioku: the package in {} is refused: {what}\n", text(&dir));
            assert_eq!(out.stderr, line, "{what}");
            assert!(out.stdout.is_empty(), "{what}: {out:?}");
            assert_eq!(world(&[&user])?, before, "{what}");
        }
    }
    Ok(())
}
