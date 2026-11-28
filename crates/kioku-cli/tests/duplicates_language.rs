//! The pairs follow the language of the house, read when the command runs: whole words with none, stems and
//! without the empty words with a language, and changing it rewrites nothing.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/looks.rs"]
mod looks;
#[path = "support/tasks.rs"]
mod tasks;

use harness::TestResult;
use looks::{language, memory, read, task};
use tasks::ready;

// with no language a plural is another word and a text of empty words is the twin of its twin; with english the
// stems are the same and the empty words are nothing, so that text is like nothing.
#[test]
fn the_pairs_follow_the_language_the_house_has_when_the_command_runs() -> TestResult {
    let (sandbox, _) = ready()?;
    let a = memory(
        &sandbox,
        "ana",
        "",
        "wall",
        "walls hinges latches painted cracks",
    )?;
    let b = memory(
        &sandbox,
        "bo",
        "",
        "walls",
        "wall hinge latch painting cracking",
    )?;
    let q1 = memory(&sandbox, "ana", "", "the", "of and to")?;
    let q2 = memory(&sandbox, "bo", "", "The", "to and of")?;
    let none = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(
        none.stdout
            .starts_with("pairs of alike memories: 1 in drawer home, by words\n"),
        "{none:?}"
    );
    assert!(
        none.stdout.contains(&format!("#{q1} ~ #{q2} | 100 % ")),
        "{none:?}"
    );
    assert!(!none.stdout.contains(&format!("#{a} ")), "{none:?}");
    language(&sandbox, "english")?;
    let english = read(&sandbox, "ana", 0, &["duplicates"])?;
    assert!(
        english
            .stdout
            .starts_with("pairs of alike memories: 1 in drawer home, by words\n"),
        "{english:?}"
    );
    assert!(
        english
            .stdout
            .contains(&format!("#{a} ~ #{b} | 100 % | wall | walls")),
        "{english:?}"
    );
    assert!(!english.stdout.contains(&format!("#{q1}")), "{english:?}");
    Ok(())
}

// two titles in other forms of the same words are alike tasks in spanish and are not without a language.
#[test]
fn tasks_are_alike_in_the_forms_of_the_language_and_not_without_one() -> TestResult {
    let (sandbox, _) = ready()?;
    let f1 = task(&sandbox, "ana", "", "", "Facturas rectificativas")?;
    let f2 = task(&sandbox, "ana", "", "", "la factura rectificativa")?;
    language(&sandbox, "spanish")?;
    let spanish = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert!(
        spanish.stdout.contains(&format!(
            "{f1} ~ {f2} | 100 % | Facturas rectificativas | la factura rectificativa"
        )),
        "{spanish:?}"
    );
    language(&sandbox, "none")?;
    let none = read(&sandbox, "ana", 0, &["duplicates", "--tasks"])?;
    assert_eq!(
        none.stdout,
        "pairs of alike tasks: none in drawer home, by words\n"
    );
    Ok(())
}
