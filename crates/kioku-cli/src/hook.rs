//! `kioku hook <platform> <event>`: what a platform starts by itself at a moment of a session, answered with what the
//! commands that a person would type say. This module is what every platform shares: the table of platforms, the
//! reading of the input, the folder and the session of the call, the deadline, the three ways of failing and the
//! writing of the answer. A platform has its own module with its table of moments and the form of its answers.

use crate::failure::Failure;
use crate::hook_antigravity;
use crate::hook_claude_code;
use crate::hook_input::{FieldNames, read_fields};
use crate::hook_own::{Own, Work, take_back};
use crate::session::{Call, within};
use kioku_core::render::escape_line;
use serde_json::Value;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Once;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

/// The environment variable with the seconds a hook may take.
pub(crate) const DEADLINE_VAR: &str = "KIOKU_HOOK_DEADLINE";
/// The seconds a deadline may be: the lowest and the highest.
const DEADLINES: std::ops::RangeInclusive<u64> = 1..=600;
/// The stack of the thread that does the work: the one of the main thread.
pub(crate) const STACK: usize = 8_388_608;

/// What the command inside said.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Inner {
    pub(crate) code: u8,
    pub(crate) out: String,
    pub(crate) err: String,
}

/// What happened, which each moment turns into its answer.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Outcome {
    /// The command inside ended well and said this.
    Delivered(String),
    /// The house does not answer: the command inside ended with status 3 and this line.
    NoAnswer(String),
    /// The command did not end in the seconds of the deadline.
    TooLate(u64),
    /// Any other failure: the status, and the first line the terminal would have written.
    Failed { code: u8, line: String },
    /// The hook itself failed.
    HookFailed,
    /// The own work of the moment finished and made this answer.
    Made(Value),
    /// The own work has this to say and left a file as its record: the file goes if the answer cannot be written.
    Recorded { text: String, record: PathBuf },
}

/// One moment of a platform: the row of its table.
#[derive(Debug)]
pub(crate) struct Moment {
    /// The name on the command line.
    pub(crate) name: &'static str,
    /// The event of the platform that delivers the answer to the model.
    pub(crate) event: &'static str,
    /// The words of the command that the hook runs inside; empty for a moment whose own work runs none.
    pub(crate) inner: &'static [&'static str],
    /// The most bytes the input may have.
    pub(crate) input_cap: usize,
    /// The seconds the hook may take when no deadline is given.
    pub(crate) default_deadline: u64,
    /// The seconds that the platform waits for the hook before it cuts it, as the hookup sets them.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the hookup reads the timeout of each moment")
    )]
    pub(crate) hook_timeout: u64,
    /// Makes the answer of this moment.
    pub(crate) answer: fn(&Moment, &Outcome) -> Value,
    /// What the moment does itself when running `inner` once is not all of it.
    pub(crate) own: Option<Own>,
}

/// One platform: the row of its fields and its table of moments.
#[derive(Debug)]
pub(crate) struct Platform {
    /// The name on the command line.
    pub(crate) name: &'static str,
    /// The names of the fields of its input.
    pub(crate) fields: FieldNames,
    /// Its moments.
    pub(crate) moments: &'static [Moment],
}

/// The platforms there are.
pub(crate) static PLATFORMS: [&Platform; 2] =
    [&hook_claude_code::PLATFORM, &hook_antigravity::PLATFORM];

/// The stage that runs the command inside.
pub(crate) type Stage = fn(&[&str]) -> Inner;

fn unknown_platform(word: &str) -> Failure {
    let names: Vec<&str> = PLATFORMS.iter().map(|platform| platform.name).collect();
    Failure::refused(format!(
        "unknown platform '{}'\nhint: the platforms are {}",
        escape_line(word),
        names.join(", ")
    ))
}

fn unknown_event(platform: &Platform, word: &str) -> Failure {
    let names: Vec<&str> = platform.moments.iter().map(|moment| moment.name).collect();
    Failure::refused(format!(
        "unknown event '{}' for platform '{}'\nhint: the events of {} are {}",
        escape_line(word),
        platform.name,
        platform.name,
        names.join(", ")
    ))
}

/// Finds the platform and the moment, which are decided before the input is read or the house is looked at.
fn find(platform: &str, event: &str) -> Result<(&'static Platform, &'static Moment), Failure> {
    let table = PLATFORMS
        .iter()
        .find(|table| table.name == platform)
        .ok_or_else(|| unknown_platform(platform))?;
    let moment = table
        .moments
        .iter()
        .find(|moment| moment.name == event)
        .ok_or_else(|| unknown_event(table, event))?;
    Ok((table, moment))
}

/// Runs the hook of a moment: it reads the input of the process, runs the command inside and writes the answer.
///
/// # Errors
/// Returns a refusal when the platform or the moment does not exist, and a failure when the answer cannot be written.
pub(crate) fn run(platform: &str, event: &str, out: &mut dyn Write) -> Result<(), Failure> {
    run_with(platform, event, inside, Box::new(std::io::stdin()), out)
}

/// The same with the stage and the source of the input given, which the tests replace.
pub(crate) fn run_with(
    platform: &str,
    event: &str,
    stage: Stage,
    source: Box<dyn Read + Send>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let (table, moment) = find(platform, event)?;
    silence_panics();
    serve(table, moment, stage, source, out)
}

/// Does the work of a moment within its deadline and writes the answer.
pub(crate) fn serve(
    table: &'static Platform,
    moment: &'static Moment,
    stage: Stage,
    source: Box<dyn Read + Send>,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    let seconds = deadline_seconds(moment);
    let ends = Instant::now()
        .checked_add(Duration::from_secs(seconds))
        .unwrap_or_else(Instant::now);
    let outcome = within_deadline(seconds, move || {
        work(table, moment, stage, source, (ends, seconds))
    });
    write_json(out, &(moment.answer)(moment, &outcome)).inspect_err(|_| take_back(&outcome))
}

/// Reads the input, puts its folder and session in the call and runs the command inside.
fn work(
    platform: &Platform,
    moment: &Moment,
    stage: Stage,
    mut source: Box<dyn Read + Send>,
    (ends, seconds): (Instant, u64),
) -> Outcome {
    let own = moment.own.as_ref();
    let names = own.map_or(&[][..], |own| own.fields);
    let fields = read_fields(&mut source, moment.input_cap, platform.fields, names);
    let call = Call {
        dir: fields.dir.clone(),
        session: fields.session.clone(),
    };
    match own {
        Some(own) => within(call, || {
            (own.work)(&Work {
                moment,
                fields: &fields,
                stage,
                ends,
                seconds,
            })
        }),
        None => classify(&within(call, || stage(moment.inner))),
    }
}

/// The command inside, said as the terminal would say it.
pub(crate) fn inside(words: &[&str]) -> Inner {
    let args: Vec<OsString> = words.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::run(&args, &mut std::io::empty(), &mut out, &mut err);
    Inner {
        code,
        out: String::from_utf8_lossy(&out).into_owned(),
        err: String::from_utf8_lossy(&err).into_owned(),
    }
}

fn classify(done: &Inner) -> Outcome {
    let line = first_line(done);
    match done.code {
        0 if !done.out.trim().is_empty() => Outcome::Delivered(done.out.clone()),
        3 => Outcome::NoAnswer(line),
        code => Outcome::Failed { code, line },
    }
}

/// The first line that the terminal would have written for a failure, with no control character.
pub(crate) fn first_line(done: &Inner) -> String {
    let text = if done.err.trim().is_empty() {
        &done.out
    } else {
        &done.err
    };
    let line = text.lines().next().unwrap_or_default().trim();
    line.chars()
        .map(|c| {
            if c.is_control() {
                format!("\\u{{{:x}}}", u32::from(c))
            } else {
                c.to_string()
            }
        })
        .collect()
}

/// Runs `work` on its own thread and waits `seconds` for it. A thread that panics sends nothing, which is the hook
/// failing. The thread that does not end is left behind and the process ends without it; what the command inside had
/// begun to write is undone by the database.
fn within_deadline(seconds: u64, work: impl FnOnce() -> Outcome + Send + 'static) -> Outcome {
    let (send, receive) = channel();
    let spawned = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            send.send(work()).ok();
        });
    if spawned.is_err() {
        return Outcome::HookFailed;
    }
    match receive.recv_timeout(Duration::from_secs(seconds)) {
        Ok(outcome) => outcome,
        Err(RecvTimeoutError::Disconnected) => Outcome::HookFailed,
        Err(RecvTimeoutError::Timeout) => Outcome::TooLate(seconds),
    }
}

/// The seconds of the deadline: the whole number of `KIOKU_HOOK_DEADLINE` when it is written with digits only and is
/// from 1 to 600, and the one of the moment when it is not.
fn deadline_seconds(moment: &Moment) -> u64 {
    deadline_from(std::env::var_os(DEADLINE_VAR), moment)
}

fn deadline_from(value: Option<OsString>, moment: &Moment) -> u64 {
    value
        .and_then(|value| value.into_string().ok())
        .and_then(|text| parse_deadline(&text))
        .unwrap_or(moment.default_deadline)
}

fn parse_deadline(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u64>().ok().filter(|n| DEADLINES.contains(n))
}

/// Puts a handler of panics that writes nothing, once: a panic of the work is caught and said by the answer, and the
/// message that the default handler would write on the errors must not be written. It is state of the whole process,
/// which is why a hook only runs from the executable.
pub(crate) fn silence_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| std::panic::set_hook(Box::new(|_| {})));
}

/// Writes the answer whole, in one write, as one line.
fn write_json(out: &mut dyn Write, value: &Value) -> Result<(), Failure> {
    let mut line = value.to_string();
    line.push('\n');
    out.write_all(line.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|error| Failure::refused(format!("cannot write the output: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{current_dir, required_session};
    use crate::test_child::{is_child, rerun};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn answer(_: &Moment, outcome: &Outcome) -> Value {
        Value::String(format!("{outcome:?}"))
    }

    static TEST_PLATFORM: Platform = Platform {
        name: "test-platform",
        fields: FieldNames {
            dir: "workdir",
            session: "conversationId",
        },
        moments: &[TEST_MOMENT],
    };

    const TEST_MOMENT: Moment = Moment {
        name: "test-moment",
        event: "TestEvent",
        inner: &["version"],
        input_cap: 4096,
        default_deadline: 7,
        hook_timeout: 9,
        answer,
        own: None,
    };

    fn said(text: &str) -> Inner {
        Inner {
            code: 0,
            out: text.to_owned(),
            err: String::new(),
        }
    }

    fn served(stage: Stage, input: String) -> String {
        let mut out = Vec::new();
        serve(
            &TEST_PLATFORM,
            &TEST_MOMENT,
            stage,
            Box::new(std::io::Cursor::new(input.into_bytes())),
            &mut out,
        )
        .expect("the answer is written");
        String::from_utf8(out).expect("text")
    }

    /// A writer that counts the calls to `write` and `flush`.
    struct Counting {
        writes: AtomicUsize,
        flushes: AtomicUsize,
        bytes: Vec<u8>,
    }

    impl Write for Counting {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.writes.fetch_add(1, Ordering::Relaxed);
            self.bytes.extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.flushes.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    // the answer is one write and one flush, whole and ending in one line break.
    #[test]
    fn the_answer_is_written_in_one_write() {
        let mut out = Counting {
            writes: AtomicUsize::new(0),
            flushes: AtomicUsize::new(0),
            bytes: Vec::new(),
        };
        write_json(&mut out, &Value::String("a\nb \"c\"".to_owned())).expect("written");
        assert_eq!(out.writes.load(Ordering::Relaxed), 1);
        assert_eq!(out.flushes.load(Ordering::Relaxed), 1);
        assert_eq!(out.bytes, b"\"a\\nb \\\"c\\\"\"\n");
    }

    // the table of every platform: the deadline of each moment is lower than the timeout that the platform waits, both
    // are in the range of a deadline, and the names are the exact words of the command line.
    #[test]
    fn every_moment_takes_less_than_the_platform_waits_for_it() {
        assert!(!PLATFORMS.is_empty());
        for platform in PLATFORMS {
            assert!(!platform.moments.is_empty(), "{}", platform.name);
            for moment in platform.moments {
                assert!(
                    moment.default_deadline < moment.hook_timeout,
                    "{}",
                    moment.name
                );
                assert!(
                    DEADLINES.contains(&moment.default_deadline),
                    "{}",
                    moment.name
                );
                assert!(
                    moment.input_cap > 0 && (!moment.inner.is_empty() || moment.own.is_some()),
                    "{}",
                    moment.name
                );
                for word in [platform.name, moment.name] {
                    assert!(
                        word.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'),
                        "{word}"
                    );
                }
            }
        }
    }

    // the deadline is the digits of the variable when they are from 1 to 600, and the one of the moment otherwise.
    #[test]
    fn the_deadline_is_digits_from_one_to_six_hundred_or_the_one_of_the_moment() {
        let from = |value: Option<&str>| deadline_from(value.map(OsString::from), &TEST_MOMENT);
        assert_eq!(from(None), 7);
        assert_eq!(from(Some("1")), 1);
        assert_eq!(from(Some("600")), 600);
        assert_eq!(from(Some("012")), 12);
        for bad in [
            "0",
            "601",
            "abc",
            "-3",
            "",
            "2.5",
            " 2",
            "2 ",
            "+5",
            "1e1",
            "99999999999999999999",
            "\u{663}",
        ] {
            assert_eq!(from(Some(bad)), 7, "{bad:?}");
        }
        assert_eq!(deadline_from(Some(OsString::from("5")), &TEST_MOMENT), 5);
    }

    // what the command inside says is told apart in three ways, and the first line of a failure has no control byte.
    #[test]
    fn the_command_inside_is_told_apart_in_three_ways() {
        assert_eq!(
            classify(&said("text\n")),
            Outcome::Delivered("text\n".to_owned())
        );
        let silent = classify(&said(""));
        assert_eq!(
            silent,
            Outcome::Failed {
                code: 0,
                line: String::new()
            }
        );
        assert_eq!(
            classify(&said(" \n")),
            Outcome::Failed {
                code: 0,
                line: String::new()
            }
        );
        let house = Inner {
            code: 3,
            out: "kioku unreachable | x | y\n".to_owned(),
            err: String::new(),
        };
        assert_eq!(
            classify(&house),
            Outcome::NoAnswer("kioku unreachable | x | y".to_owned())
        );
        let other = Inner {
            code: 2,
            out: String::new(),
            err: "kioku: a\u{1b}[0m b\nsecond\n".to_owned(),
        };
        assert_eq!(
            classify(&other),
            Outcome::Failed {
                code: 2,
                line: "kioku: a\\u{1b}[0m b".to_owned()
            }
        );
        let ended = Inner {
            code: 1,
            out: "refused\n".to_owned(),
            err: String::new(),
        };
        assert_eq!(
            classify(&ended),
            Outcome::Failed {
                code: 1,
                line: "refused".to_owned()
            }
        );
    }

    // the work that does not end in time is left behind and the answer is the deadline; a panic is the hook failing.
    #[test]
    fn work_that_is_late_or_that_panics_is_told() {
        let started = std::time::Instant::now();
        let late = within_deadline(1, || {
            std::thread::sleep(Duration::from_secs(4));
            Outcome::HookFailed
        });
        assert_eq!(late, Outcome::TooLate(1));
        assert!(started.elapsed() < Duration::from_secs(3));
        assert_eq!(
            within_deadline(5, || panic!("not shown")),
            Outcome::HookFailed
        );
        assert_eq!(
            within_deadline(5, || Outcome::TooLate(9)),
            Outcome::TooLate(9)
        );
    }

    fn see(_: &[&str]) -> Inner {
        let session = required_session().unwrap_or_else(|_| "none".to_owned());
        let dir = current_dir().map_or_else(|_| String::new(), |dir| dir.display().to_string());
        said(&format!("{dir} {session}"))
    }

    /// What the test moment writes when the command inside said `text` and all went well.
    fn delivered(text: &str) -> String {
        format!("{}\n", Value::String(format!("Delivered({text:?})")))
    }

    // the folder and the session of the input reach the command inside by the names of the table, a bad one is not
    // given, and two calls at once in the same process do not mix.
    #[test]
    fn the_input_gives_the_call_of_the_command_inside() {
        let here = std::env::temp_dir();
        let other = std::env::current_dir().expect("a folder");
        let input = |dir: &std::path::Path, session: &str| {
            serde_json::json!({ "workdir": dir.display().to_string(), "conversationId": session, "cwd": "/ignored", "session_id": "ignored" })
                .to_string()
        };
        let (first, second) = std::thread::scope(|scope| {
            let first = scope.spawn(|| served(see, input(&here, "first")));
            let second = scope.spawn(|| served(see, input(&other, "second")));
            (
                first.join().expect("joined"),
                second.join().expect("joined"),
            )
        });
        assert_eq!(first, delivered(&format!("{} first", here.display())));
        assert_eq!(second, delivered(&format!("{} second", other.display())));
        assert_eq!(std::env::current_dir().expect("a folder"), other);
        let bad =
            serde_json::json!({ "workdir": "relative", "conversationId": "no good" }).to_string();
        assert_eq!(served(see, bad), delivered(&see(&[]).out));
    }

    // the limit of the input is the one of the row of the moment: an input over it has no fields, one inside it has.
    #[test]
    fn the_limit_of_the_input_is_the_one_of_the_moment() {
        let here = std::env::temp_dir().display().to_string();
        let padded = |size: usize| {
            serde_json::json!({ "workdir": here, "conversationId": "padded", "pad": "x".repeat(size) }).to_string()
        };
        let small = padded(1_000);
        let big = padded(5_000);
        assert!(small.len() < TEST_MOMENT.input_cap && big.len() > TEST_MOMENT.input_cap);
        assert_eq!(served(see, small), delivered(&format!("{here} padded")));
        assert_eq!(served(see, big), delivered(&see(&[]).out));
    }

    // a name that does not exist is refused with the names that do, before the input is read.
    #[test]
    fn a_name_that_does_not_exist_is_refused_before_anything_else() {
        let mut out = Vec::new();
        let platform = run_with(
            "Claude-Code",
            "session-start",
            inside,
            Box::new(std::io::empty()),
            &mut out,
        )
        .expect_err("refused");
        assert_eq!(platform.code, crate::failure::REFUSED);
        assert!(
            platform
                .message
                .starts_with("unknown platform 'Claude-Code'\nhint: ")
        );
        assert!(platform.message.contains("claude-code"));
        let event = run_with(
            "claude-code",
            "SessionStart",
            inside,
            Box::new(std::io::empty()),
            &mut out,
        )
        .expect_err("refused");
        assert!(
            event
                .message
                .starts_with("unknown event 'SessionStart' for platform 'claude-code'\nhint: ")
        );
        assert!(event.message.contains("session-start"));
        assert!(out.is_empty());
    }

    fn boom(_: &[&str]) -> Inner {
        panic!("this must not be written");
    }

    // a panic inside writes nothing on the errors: the test program runs again as a child process whose stage falls on
    // purpose, and its errors are empty while its output has one line with the answer and its status is 0.
    #[test]
    fn a_panic_writes_nothing_on_the_errors() {
        let name = "hook::tests::a_panic_writes_nothing_on_the_errors";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            assert!(
                done.stderr.is_empty(),
                "{:?}",
                String::from_utf8_lossy(&done.stderr)
            );
            let said = String::from_utf8_lossy(&done.stdout);
            let from = said.find('{').expect("the answer");
            let line = said
                .get(from..)
                .and_then(|rest| rest.lines().next())
                .expect("a line");
            let value: Value = serde_json::from_str(line).expect("JSON");
            assert!(
                value["hookSpecificOutput"]["additionalContext"]
                    .as_str()
                    .is_some_and(|text| text.contains("the hook itself failed"))
            );
            assert_eq!(
                value["systemMessage"],
                "Kioku could not prepare the opening: the hook itself failed"
            );
            return;
        }
        run_with(
            "claude-code",
            "session-start",
            boom,
            Box::new(std::io::empty()),
            &mut std::io::stdout(),
        )
        .expect("the answer is written");
    }

    // the command inside is the same that a person types.
    #[test]
    fn the_command_inside_is_the_command_of_a_person() {
        let done = inside(&["--version"]);
        assert_eq!((done.code, done.err.as_str()), (0, ""));
        assert_eq!(done.out, format!("kioku {}\n", kioku_core::version()));
        let refused = inside(&["zzq"]);
        assert_eq!(refused.code, crate::failure::USAGE);
        assert!(refused.err.starts_with("kioku: unknown command"));
    }

    fn recorded_path() -> PathBuf {
        std::env::temp_dir().join(format!("kioku-recorded-{}", std::process::id()))
    }

    fn recording(_: &Work<'_>) -> Outcome {
        let record = recorded_path();
        std::fs::write(&record, "").expect("a record");
        Outcome::Recorded {
            text: "said".to_owned(),
            record,
        }
    }

    static RECORDING_PLATFORM: Platform = Platform {
        name: "test-platform",
        fields: FieldNames {
            dir: "workdir",
            session: "conversationId",
        },
        moments: &[RECORDING_MOMENT],
    };

    const RECORDING_MOMENT: Moment = Moment {
        name: "recording",
        event: "TestEvent",
        inner: &[],
        input_cap: 4096,
        default_deadline: 7,
        hook_timeout: 9,
        answer,
        own: Some(Own {
            fields: &[],
            work: recording,
        }),
    };

    /// A writer that cannot write.
    struct Refusing;

    impl Write for Refusing {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("full"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    // the record that an answer left stays when the answer is written and is taken away when it cannot be written.
    #[test]
    fn a_record_is_taken_back_when_the_answer_cannot_be_written() {
        let serve_with = |out: &mut dyn Write| {
            serve(
                &RECORDING_PLATFORM,
                &RECORDING_MOMENT,
                see,
                Box::new(std::io::empty()),
                out,
            )
        };
        let mut written = Vec::new();
        serve_with(&mut written).expect("the answer is written");
        assert!(recorded_path().exists());
        std::fs::remove_file(recorded_path()).expect("removed");
        assert!(serve_with(&mut Refusing).is_err());
        assert!(!recorded_path().exists());
    }
}
