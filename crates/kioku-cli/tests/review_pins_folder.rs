//! `kioku review` and a pinned memory whose paper is a folder: a folder holds no rule, so it is told like a paper that
//! is not in the house, and not like one that cannot be read.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{memory, read, section};
use tasks::{ready, said};

// the folder exists inside the house and can be opened, but it is not a file: what is told is that the paper is not
// in the house, with the way to pin the rule again, and a file next to it that cites the rule is still all right.
#[test]
fn a_folder_is_not_a_paper_and_is_told_as_one_that_is_not_in_the_house() -> TestResult {
    let (sandbox, _) = ready()?;
    let folder = memory(&sandbox, "ana", "", "Folder rule", "A rule worth keeping")?;
    let file = memory(&sandbox, "ana", "", "Paper rule", "Another rule to keep")?;
    std::fs::create_dir_all(sandbox.house().join("docs/rules"))?;
    std::fs::write(
        sandbox.house().join("paper.md"),
        format!("- Another rule (#{file}).\n"),
    )?;
    said(
        &sandbox,
        "ana",
        0,
        &["pin", &folder.to_string(), "docs/rules"],
    )?;
    said(&sandbox, "ana", 0, &["pin", &file.to_string(), "paper.md"])?;
    let out = read(&sandbox, "ana", 0, &["review"])?;
    assert_eq!(
        section(&out, "pinned"),
        [format!(
            "#{folder} lives in docs/rules, which is not in the house | fix: kioku pin {folder} <new path>, or write the rule in its paper"
        )],
        "{out:?}"
    );
    Ok(())
}
