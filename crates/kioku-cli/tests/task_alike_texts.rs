//! What the stop of closing compares when it looks for steps that talk about the same: the texts of the closing task and
//! of the step, the floor of 0.35 of the shorter text, and the language of the house.

#[path = "support/alike.rs"]
mod alike;
#[path = "support/harness.rs"]
mod harness;
#[path = "support/tasks.rs"]
mod tasks;

use alike::{Closer, asked, close_with, closed_line, keep, open, open_with};
use harness::{Sandbox, TestResult};
use tasks::{ready, said, state};

/// The words and options one task puts into the case.
struct Side {
    title: String,
    why: String,
    options: Vec<String>,
}

/// An older step, the task that closes it and what they say, with no word in common.
struct Case {
    n: usize,
    step: Side,
    closing: Side,
    reason: String,
    memory: (String, String),
    step_memory: Option<String>,
}

fn case(n: usize) -> Case {
    Case {
        n,
        step: Side {
            title: format!("Cand{n}"),
            why: format!("Cand{n}"),
            options: Vec::new(),
        },
        closing: Side {
            title: format!("Closer{n}"),
            why: format!("Neutral{n}"),
            options: Vec::new(),
        },
        reason: format!("Reason{n}"),
        memory: (
            format!("Proof{n}"),
            format!("Escapement{n} ticks{n} evenly{n}"),
        ),
        step_memory: None,
    }
}

fn language(sandbox: &Sandbox, value: &str) -> TestResult {
    let set = sandbox.kioku(&["admin", "language", value]).run()?;
    assert_eq!(set.code, 0, "{set:?}");
    Ok(())
}

/// Builds the work of the case and closes the task: it stops about the step when `ask`, and closes in one line if not.
fn play(sandbox: &Sandbox, c: &Case, ask: bool) -> TestResult {
    let n = c.n;
    let mother = open(sandbox, None, &format!("Hall{n}"), &format!("Hall{n}"))?;
    let options: Vec<&str> = c.step.options.iter().map(String::as_str).collect();
    let step = open_with(sandbox, Some(&mother), &c.step.why, &options, &c.step.title)?;
    if let Some(title) = &c.step_memory {
        keep(sandbox, &step, title, &format!("Pointer{n} note{n}"))?;
    }
    let options: Vec<&str> = c.closing.options.iter().map(String::as_str).collect();
    let id = open_with(
        sandbox,
        Some(&mother),
        &c.closing.why,
        &options,
        &c.closing.title,
    )?;
    let proof = keep(sandbox, &id, &c.memory.0, &c.memory.1)?;
    let closer = Closer { id, proof };
    if ask {
        let out = close_with(sandbox, 4, &closer, &c.reason, &[])?;
        assert_eq!(asked(&out), vec![step], "{out:?}");
    } else {
        let out = close_with(sandbox, 0, &closer, &c.reason, &[])?;
        assert_eq!(out.stdout, closed_line(&closer), "{out:?}");
        assert_eq!(state(sandbox, &step)?, "open -");
    }
    Ok(())
}

/// Six words that both texts share when `ours` and `theirs` hold them.
fn probe(sandbox: &Sandbox, n: usize, ours: &str, theirs: &str, ask: bool) -> TestResult {
    let words = format!("gear{n} lever{n} pinion{n} spring{n} ratchet{n} dial{n}");
    let mut c = case(n);
    match ours {
        "title" => c.closing.title.clone_from(&words),
        "why" => c.closing.why.clone_from(&words),
        "description" => c.closing.options = vec!["--description".to_owned(), words.clone()],
        "reason" => c.reason.clone_from(&words),
        "memory title" => c.memory.0.clone_from(&words),
        "memory body" => c.memory.1.clone_from(&words),
        "done when" => c.closing.options = vec!["--done-when".to_owned(), words.clone()],
        other => return Err(format!("the closing task has no {other}").into()),
    }
    match theirs {
        "title" => c.step.title.clone_from(&words),
        "why" => c.step.why.clone_from(&words),
        "description" => c.step.options = vec!["--description".to_owned(), words.clone()],
        "name" => c.step.options = vec!["--name".to_owned(), format!("gear{n} lever{n} pinion{n}")],
        "done when" => c.step.options = vec!["--done-when".to_owned(), words.clone()],
        "memory" => c.step_memory = Some(words.clone()),
        other => return Err(format!("the step has no {other}").into()),
    }
    play(sandbox, &c, ask)
}

// of the closing task count its title, its why, its description, the reason of the closing and the titles of its
// memories; its done-when and the bodies of its memories do not.
#[test]
fn the_texts_of_the_closing_task_that_count() -> TestResult {
    let (sandbox, _) = ready()?;
    for (n, ours) in ["title", "why", "description", "reason", "memory title"]
        .into_iter()
        .enumerate()
    {
        probe(&sandbox, n.saturating_add(1), ours, "why", true)?;
    }
    probe(&sandbox, 10, "memory body", "why", false)?;
    probe(&sandbox, 11, "done when", "why", false)?;
    Ok(())
}

// of the step count its title, its short name, its why and its description; its done-when and its memories do not.
#[test]
fn the_texts_of_the_step_that_count() -> TestResult {
    let (sandbox, _) = ready()?;
    for (n, theirs) in ["title", "why", "description", "name"]
        .into_iter()
        .enumerate()
    {
        probe(&sandbox, n.saturating_add(1), "why", theirs, true)?;
    }
    probe(&sandbox, 10, "why", "done when", false)?;
    probe(&sandbox, 11, "why", "memory", false)?;
    Ok(())
}

// only the current memories of the closing task give their titles: a memory that was replaced says nothing.
#[test]
fn the_title_of_a_replaced_memory_does_not_count() -> TestResult {
    let (sandbox, _) = ready()?;
    let words = "gear1 lever1 pinion1 spring1 ratchet1 dial1";
    let mother = open(&sandbox, None, "Hall1", "Hall1")?;
    let step = open(&sandbox, Some(&mother), words, "Cand1")?;
    let id = open(&sandbox, Some(&mother), "Neutral1", "Closer1")?;
    let old = keep(&sandbox, &id, words, "Escapement1 ticks1 evenly1")?;
    let new = said(
        &sandbox,
        "ana",
        0,
        &[
            "supersede",
            &old.to_string(),
            "--reason",
            "Better",
            "--",
            "Proof1",
            "Escapement1 ticks1 evenly1 again",
        ],
    )?;
    let proof: i64 = new
        .stdout
        .strip_prefix("saved #")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|digits| digits.parse().ok())
        .ok_or("no number")?;
    let closer = Closer { id, proof };
    let out = close_with(&sandbox, 0, &closer, "Reason1", &[])?;
    assert_eq!(out.stdout, closed_line(&closer), "{out:?}");
    assert_eq!(state(&sandbox, &step)?, "open -");
    Ok(())
}

/// A step of twenty words (its title and nineteen of its why) against a closing task that says `shared` of them in its
/// description, `fill` words more in the same place and `in_reason` of them in the reason.
fn floor(
    sandbox: &Sandbox,
    n: usize,
    shared: usize,
    fill: usize,
    in_reason: usize,
    ask: bool,
) -> TestResult {
    let word = |i: usize| format!("cw{i}x{n}");
    let mut c = case(n);
    c.step.why = (1..=19).map(word).collect::<Vec<_>>().join(" ");
    let mut description: Vec<String> = (1..=shared).map(word).collect();
    description.extend((1..=fill).map(|i| format!("fl{i}x{n}")));
    if !description.is_empty() {
        c.closing.options = vec!["--description".to_owned(), description.join(" ")];
    }
    let mut reason = vec![format!("done{n}")];
    reason.extend((1..=in_reason).map(word));
    c.reason = reason.join(" ");
    play(sandbox, &c, ask)
}

// the floor is 0.35 of the words of the shorter text: 7 of 20 counts, 6 of 20 does not, and when the closing task has
// fewer words than the step it is the closing task that sets the length.
#[test]
fn the_floor_is_exact_and_the_shorter_text_sets_the_length() -> TestResult {
    let (sandbox, _) = ready()?;
    floor(&sandbox, 1, 7, 30, 0, true)?;
    floor(&sandbox, 2, 6, 30, 0, false)?;
    floor(&sandbox, 3, 0, 0, 3, true)?;
    floor(&sandbox, 4, 0, 0, 2, false)?;
    Ok(())
}

/// A step and a closing task that say the same `step` and `closing`, in the why.
fn say(sandbox: &Sandbox, n: usize, step: &str, closing: &str, ask: bool) -> TestResult {
    let mut c = case(n);
    step.clone_into(&mut c.step.why);
    closing.clone_into(&mut c.closing.why);
    play(sandbox, &c, ask)
}

// a house with no language compares whole words and the empty words count; with a language, a word is its stem and the
// empty words do not count, a step with no word is like nothing, and changing the language counts at once.
#[test]
fn the_language_of_the_house_decides_what_is_alike() -> TestResult {
    let (sandbox, _) = ready()?;
    let (forms, other_forms) = (
        "squeaking hinges polishing handles",
        "squeaked hinge polished handle",
    );
    say(&sandbox, 1, "the and of to in", "the and of to in", true)?;
    say(&sandbox, 2, forms, other_forms, false)?;
    let mut c = case(3);
    c.step.title = "The".to_owned();
    c.step.why = "and of to in".to_owned();
    c.closing.why = "the and of to in".to_owned();
    play(&sandbox, &c, true)?;
    language(&sandbox, "english")?;
    say(&sandbox, 4, forms, other_forms, true)?;
    say(&sandbox, 5, "the and of to in", "the and of to in", false)?;
    let mut c = case(6);
    c.step.title = "Of".to_owned();
    c.step.why = "and of to in".to_owned();
    c.closing.why = "the and of to in".to_owned();
    play(&sandbox, &c, false)?;
    language(&sandbox, "none")?;
    say(&sandbox, 7, "the and of to in", "the and of to in", true)?;
    say(&sandbox, 8, forms, other_forms, false)?;
    language(&sandbox, "spanish")?;
    say(
        &sandbox,
        9,
        "facturas rectificativas pendientes",
        "factura rectificativa pendiente",
        true,
    )?;
    say(&sandbox, 10, "de la en", "de la en", false)?;
    Ok(())
}

// a language that the program does not know, put there by hand, is never guessed: the stop refuses and says how to set
// it, and writes nothing; with no older step there is nothing to compare and the closing goes on.
#[test]
fn a_language_the_program_does_not_know_refuses_the_stop() -> TestResult {
    let (sandbox, _) = ready()?;
    let mother = open(&sandbox, None, "Hall1", "Hall1")?;
    let alone = alike::closer(&sandbox, &mother, 1, "Neutral1")?;
    let mother = open(&sandbox, None, "Hall2", "Hall2")?;
    let step = open(&sandbox, Some(&mother), "Cand2", "Cand2")?;
    let closer = alike::closer(&sandbox, &mother, 2, "Neutral2")?;
    sandbox
        .raw()?
        .execute_batch("UPDATE meta SET value = 'klingon' WHERE key = 'language'")?;
    let out = alike::close(&sandbox, 1, &closer, &[])?;
    assert!(out.stderr.contains("kioku admin language"), "{out:?}");
    assert!(out.stderr.contains("klingon"), "{out:?}");
    assert_eq!(state(&sandbox, &closer.id)?, "open -");
    assert_eq!(state(&sandbox, &step)?, "open -");
    let out = alike::close(&sandbox, 0, &alone, &[])?;
    assert_eq!(out.stdout, closed_line(&alone), "{out:?}");
    Ok(())
}
