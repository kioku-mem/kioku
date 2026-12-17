//! Every command and every option the program has, taken from the program and not from a list written here: with an
//! option that is unknown, with a value that is missing and with a value that is not wanted, the reader gives its
//! first line and a way. A command or an option that arrives later is in the sweep without anyone adding it.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/reader.rs"]
mod reader;
#[path = "support/tasks.rs"]
mod tasks;

use harness::{Out, Sandbox, TestResult};
use reader::{
    Caller, check_extra_way, check_missing_way, check_unknown_way, commands, options, refusal_with,
};
use tasks::ready;

/// One refusal to provoke and what it has to say.
enum Case {
    Unknown(String),
    Missing(String),
    Extra(String),
}

fn judge(case: &Case, out: &Out, args: &[String]) {
    // `kioku hook` says the same with 1, because an AI tool runs it and may take a 2 for an order to stop (see `hook_given`).
    let code = if args.first().is_some_and(|word| word == "hook") {
        1
    } else {
        2
    };
    match case {
        Case::Unknown(name) => {
            let hints = refusal_with(out, code, &format!("kioku: unknown option {name}"));
            check_unknown_way(&hints, name.strip_prefix("--"), out);
        }
        Case::Missing(option) => {
            let hints = refusal_with(
                out,
                code,
                &format!("kioku: missing argument for option '--{option}'"),
            );
            check_missing_way(&hints, option, out);
        }
        Case::Extra(option) => {
            let hints = refusal_with(
                out,
                code,
                &format!("kioku: unexpected argument for option '--{option}': \"1\""),
            );
            check_extra_way(&hints, option, out);
        }
    }
    assert!(out.stderr.lines().count() >= 2, "{args:?} {out:?}");
}

fn sweep(sandbox: &Sandbox, jobs: &[(Vec<String>, Case)]) -> Result<(), String> {
    let threads = 8;
    let size = jobs.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let runners: Vec<_> = jobs
            .chunks(size)
            .map(|chunk| {
                scope.spawn(move || -> Result<(), String> {
                    for (args, case) in chunk {
                        let words: Vec<&str> = args.iter().map(String::as_str).collect();
                        let out = reader::run_as(sandbox, Caller::Nobody, &words)
                            .map_err(|error| error.to_string())?;
                        judge(case, &out, args);
                    }
                    Ok(())
                })
            })
            .collect();
        let done: Vec<_> = runners
            .into_iter()
            .map(std::thread::ScopedJoinHandle::join)
            .collect();
        for result in done {
            result.map_err(|_| "a runner failed a check".to_owned())??;
        }
        Ok(())
    })
}

fn with(form: &[String], tail: &[&str]) -> Vec<String> {
    form.iter()
        .cloned()
        .chain(tail.iter().map(|word| (*word).to_owned()))
        .collect()
}

// the program says what it has, and the sweep has enough to be a sweep.
#[test]
fn the_program_has_commands_and_options_to_sweep() -> TestResult {
    let (sandbox, _) = ready()?;
    let commands = commands(&sandbox)?;
    let (valued, plain) = options(&sandbox)?;
    assert!(commands.len() >= 20, "{commands:?}");
    assert!(valued.len() >= 20, "{valued:?}");
    assert!(plain.len() >= 10, "{plain:?}");
    assert!(valued.iter().any(|name| name == "undo"), "{valued:?}");
    assert!(valued.iter().any(|name| name == "folder"), "{valued:?}");
    Ok(())
}

// every command, with an unknown option long, short and stuck to a value, and with the short one that people try first
// (`--help` gives the usage, see `help.rs`).
#[test]
fn every_command_gives_the_way_for_an_unknown_option() -> TestResult {
    let (sandbox, _) = ready()?;
    let mut jobs = Vec::new();
    for form in commands(&sandbox)? {
        for name in ["--bogus", "-x", "-h"] {
            jobs.push((with(&form, &[name]), Case::Unknown(name.to_owned())));
        }
        jobs.push((
            with(&form, &["--bogus=1"]),
            Case::Unknown("--bogus".to_owned()),
        ));
        jobs.push((with(&form, &["-abc"]), Case::Unknown("-a".to_owned())));
    }
    sweep(&sandbox, &jobs)?;
    Ok(())
}

// every option that takes a value, put last in every command, and alone, gives the way to give the value. `--undo` takes
// no value in `setup`, where it is the whole command (see `setup_back`), so `setup` is left out for it.
#[test]
fn every_option_with_a_value_gives_the_way_to_give_it_in_every_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let (valued, _) = options(&sandbox)?;
    let forms = commands(&sandbox)?;
    let mut jobs = Vec::new();
    for name in &valued {
        let flag = format!("--{name}");
        jobs.push((vec![flag.clone()], Case::Missing(name.clone())));
        for form in &forms {
            if name == "undo" && form.first().is_some_and(|word| word == "setup") {
                continue;
            }
            jobs.push((with(form, &[&flag]), Case::Missing(name.clone())));
        }
    }
    jobs.push((
        vec!["open".to_owned(), "--area".to_owned()],
        Case::Missing("area".to_owned()),
    ));
    sweep(&sandbox, &jobs)?;
    Ok(())
}

// every option that takes none, with a value stuck to it, in every command. `--new` takes a value in `save` (the ticket of a
// stop, see `save_ticket`), so `save` is left out for it.
#[test]
fn every_option_without_a_value_says_so_in_every_command() -> TestResult {
    let (sandbox, _) = ready()?;
    let (_, plain) = options(&sandbox)?;
    let forms = commands(&sandbox)?;
    let mut jobs = Vec::new();
    for name in &plain {
        let stuck = format!("--{name}=1");
        jobs.push((vec![stuck.clone()], Case::Extra(name.clone())));
        for form in &forms {
            if name == "new" && form.first().is_some_and(|word| word == "save") {
                continue;
            }
            jobs.push((with(form, &[&stuck]), Case::Extra(name.clone())));
        }
    }
    jobs.push((
        vec!["list".to_owned(), "--area=1".to_owned()],
        Case::Extra("area".to_owned()),
    ));
    sweep(&sandbox, &jobs)?;
    Ok(())
}
