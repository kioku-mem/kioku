//! The copies that `kioku admin install` keeps of the files it changes are named by the name of each file, and two files of one
//! tool may have the same name in two folders: each one gets a copy of its own, and `kioku admin uninstall` puts each one back.
//! The test starts the executable from outside, with a throwaway `HOME`, the made-up package of `tests/fixtures/package` and
//! programs that the test makes, which leave a mark if they are ever started.
#![cfg(unix)]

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

use harness::TestResult;
use machine::{Machine, put, world};
use package::{claude, install, source};
use undo::{state, without_state};

// Two files that were there before, empty, with the same name in two folders of one tool (two `SKILL.md`), each get a copy of
// their own, with the bytes they had: the run ends well, and `uninstall` puts each one back as it was.
#[test]
fn two_files_with_the_same_name_get_a_copy_each_and_come_back() -> TestResult {
    let machine = Machine::new(&["claude"])?;
    let user = machine.user();
    let skills = claude(&user).join("skills");
    put(&skills.join("review").join("SKILL.md"), b"")?;
    put(&skills.join("lint").join("SKILL.md"), b"")?;
    let before = without_state(world(&[&user])?, &user);

    let out = install(&machine, &package::fixture(), &["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for name in ["review", "lint"] {
        let file = format!("skills/{name}/SKILL.md");
        assert_eq!(std::fs::read(claude(&user).join(&file))?, source(&file)?);
    }
    let mut copies = Vec::new();
    machine::tree(&state(&user).join("backups"), &mut copies)?;
    let files: Vec<&String> = copies
        .iter()
        .filter(|line| line.contains(" file "))
        .collect();
    assert_eq!(files.len(), 2, "{copies:?}");
    assert!(files.iter().all(|line| line.ends_with(" []")), "{copies:?}");

    let out = machine.uninstall(&["--yes"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(without_state(world(&[&user])?, &user), before);
    Ok(())
}
