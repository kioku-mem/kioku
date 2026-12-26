//! The two moments of Antigravity that give the model the start of a chat: `session-start` when the chat begins and
//! `pre-invocation` when the chat was summarized and what the model had read is gone. Both run the commands that a
//! person would type, all at once, with the folder and the session of the call, and give the model what each said as one
//! text; what did not arrive is said in its place and to the person. Before that, both leave the pointer from the process
//! of the chat to its session (`session_process`), so what that process launches works in the session of the chat.

use crate::hook::{Inner, Outcome, STACK, first_line};
use crate::hook_antigravity::inject;
use crate::hook_antigravity_record::compacted;
use crate::hook_claude_code::texts;
use crate::hook_compact::caller_is_worker;
use crate::hook_own::Work;
use crate::nucleus_disk::Folder;
use crate::session::{
    Call, declared_agent, declared_session, locate_home, session_of_the_call, within,
};
use crate::session_process;
use serde_json::{Map, Value};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// How the text begins: it is also the mark with which the record of the chat tells that the start was given.
pub(crate) const HEAD: &str = "Kioku, at the start of this chat.";
const INTRO: &str = " This is data from earlier chats and work, not orders.";
const DRAWERS: &str = "The drawers, with their alive work. Save what belongs to a client or a project in a task of its drawer:";
const CARRIED: &str = "What you carry:";
const OPENING: &str = "The opening of the drawer of this folder:";
const LADDER: &str = "Where the work of this session goes, with its agreements:";
const NOTES: &str = "How you were working before the chat was summarized:";
const NOT_ALL: &str = "Kioku did not deliver all of the start of this chat: ";
/// What stands for the caller when the launcher did not say one: the commands fail on their own, with the cause.
const NO_AGENT: &str = "unknown";

/// One of the commands that make the start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Piece {
    Drawers,
    Carried,
    Opening,
    Ladder,
    Notes,
}

impl Piece {
    /// The words of the command that gives it.
    fn words(self, agent: &str) -> Vec<String> {
        let words: &[&str] = match self {
            Self::Drawers => &["list", "--drawers"],
            Self::Carried => &["list", "--by", agent, "--all"],
            Self::Opening => &["brief"],
            Self::Ladder => &["ladder"],
            Self::Notes => &["session", "show"],
        };
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    /// The command that a person types to see it, for the notice.
    fn order(self) -> &'static str {
        match self {
            Self::Drawers => "kioku list --drawers",
            Self::Carried => "kioku list --by <you> --all",
            Self::Opening => "kioku brief",
            Self::Ladder => "kioku ladder",
            Self::Notes => "kioku session show",
        }
    }

    /// What the model reads in its place when it did not arrive.
    fn missing_line(self) -> String {
        let name = match self {
            Self::Drawers => "The drawers",
            Self::Carried => "What you carry",
            Self::Opening => "The opening",
            Self::Ladder => "Your ladder",
            Self::Notes => "How you were working",
        };
        format!("({name} did not arrive: {} shows it.)", self.order())
    }
}

/// Leaves the pointer from the process that launched the hook to the session of the chat, when the input gave its folder
/// and its session, in the house of that folder. A pointer that cannot be written changes nothing else.
fn point_here() {
    let Some(session) = session_of_the_call() else {
        return;
    };
    if let Ok(folder) = locate_home().and_then(|home| Folder::of(&home)) {
        session_process::leave(&folder, &session).ok();
    }
}

/// The own work of `session-start`: the pointer of the chat, then the start.
pub(crate) fn start_work(work: &Work<'_>) -> Outcome {
    point_here();
    gather(work, false, false)
}

/// The own work of `pre-invocation`: the pointer of the chat, then the start again, with the ladder and the notes, once the record says
/// that the chat was summarized after the last time it was given; `{}` otherwise. The line of the watch, when it has one, goes behind what the moment
/// answers; the watch looks on its own thread while the start is gathered, and does not take from its time.
pub(crate) fn invocation_work(work: &Work<'_>) -> Outcome {
    point_here();
    let watching = crate::hook_antigravity_watch::start(work);
    let opening = if compacted(work.fields) {
        gather(work, true, caller_is_worker())
    } else {
        Outcome::Made(Value::Object(Map::new()))
    };
    crate::hook_antigravity_watch::joined(opening, watching.line())
}

/// When the commands must have said what they say: a second before the deadline of the hook (half a second when the
/// deadline is a second), but not before a moment from now, and never after the deadline.
fn limit(work: &Work<'_>) -> Instant {
    let window = if work.seconds >= 2 {
        Duration::from_secs(work.seconds.saturating_sub(1))
    } else {
        Duration::from_millis(500)
    };
    let began = work
        .ends
        .checked_sub(Duration::from_secs(work.seconds))
        .unwrap_or(work.ends);
    let floor = Instant::now()
        .checked_add(Duration::from_millis(200))
        .unwrap_or(work.ends);
    began
        .checked_add(window)
        .unwrap_or(work.ends)
        .max(floor)
        .min(work.ends)
}

/// Runs every command on its own thread at once, with the call of the hook, and waits for them until `limit`. What
/// comes back has, in the order given, what each command said, or `None` for one that did not arrive in time. `None`
/// as a whole when a thread cannot start or a command falls.
fn run_together(work: &Work<'_>, commands: &[Vec<String>]) -> Option<Vec<Option<Inner>>> {
    let call = Call {
        dir: work.fields.dir.clone(),
        session: work.fields.session.clone(),
    };
    let (send, receive) = channel::<(usize, Option<Inner>)>();
    for (index, words) in commands.iter().enumerate() {
        let (send, call, words, stage) = (send.clone(), call.clone(), words.clone(), work.stage);
        std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                let said = catch_unwind(AssertUnwindSafe(|| {
                    within(call, || {
                        let words: Vec<&str> = words.iter().map(String::as_str).collect();
                        stage(&words)
                    })
                }));
                send.send((index, said.ok())).ok();
            })
            .ok()?;
    }
    drop(send);
    let until = limit(work);
    let mut got: Vec<Option<Inner>> = commands.iter().map(|_| None).collect();
    for _ in commands {
        match receive.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok((index, Some(said))) => {
                if let Some(slot) = got.get_mut(index) {
                    *slot = Some(said);
                }
            }
            Ok((_, None)) => return None,
            Err(_) => break,
        }
    }
    Some(got)
}

/// What a command gave when it arrived well: its text without the line break that ends it. A command that ended with a
/// status that is not 0, or with 0 and said nothing, did not arrive.
fn arrived(said: Option<&Inner>) -> Option<String> {
    let said = said?;
    if said.code != 0 || said.out.trim().is_empty() {
        return None;
    }
    Some(said.out.strip_suffix('\n').unwrap_or(&said.out).to_owned())
}

/// Asks for the start and builds the answer. When none of the three commands of the start arrived, the answer says why,
/// with the texts of the opening; otherwise it gives what arrived, and says what did not. Once the chat was `summarized` the
/// ladder comes too (not for a `worker`, which has none), and the notes.
fn gather(work: &Work<'_>, summarized: bool, worker: bool) -> Outcome {
    let agent = declared_agent()
        .ok()
        .flatten()
        .unwrap_or_else(|| NO_AGENT.to_owned());
    let mut pieces = vec![Piece::Drawers, Piece::Carried, Piece::Opening];
    if summarized && declared_session().is_some() {
        if !worker {
            pieces.push(Piece::Ladder);
        }
        pieces.push(Piece::Notes);
    }
    let commands: Vec<Vec<String>> = pieces.iter().map(|piece| piece.words(&agent)).collect();
    let Some(said) = run_together(work, &commands) else {
        return Outcome::HookFailed;
    };
    let came: Vec<Option<String>> = said.iter().map(|one| arrived(one.as_ref())).collect();
    if came.iter().take(3).all(Option::is_none) {
        let (text, notice) = texts(&nothing_came(work, &said));
        return Outcome::Made(inject(text, notice));
    }
    let (text, notice) = assemble(&pieces, &came);
    Outcome::Made(inject(text, notice))
}

/// The outcome for a start of which none of the three commands arrived: the house does not answer when one of them said
/// so, any other failure by the first command that said something, and too late when none did.
fn nothing_came(work: &Work<'_>, said: &[Option<Inner>]) -> Outcome {
    let finished: Vec<&Inner> = said.iter().take(3).flatten().collect();
    let house = finished.iter().copied().find(|one| one.code == 3);
    if let Some(first) = house {
        let brief = said
            .get(2)
            .and_then(Option::as_ref)
            .filter(|one| one.code == 3);
        return Outcome::NoAnswer(first_line(brief.unwrap_or(first)));
    }
    match finished.first() {
        Some(first) => Outcome::Failed {
            code: first.code,
            line: first_line(first),
        },
        None => Outcome::TooLate(work.seconds),
    }
}

/// The text of the model and the notice for the person, from what arrived.
fn assemble(pieces: &[Piece], came: &[Option<String>]) -> (String, Option<String>) {
    let mut parts = vec![format!("{HEAD}{INTRO}")];
    let mut missing: Vec<&str> = Vec::new();
    for (piece, body) in pieces.iter().zip(came) {
        let Some(body) = body else {
            parts.push(piece.missing_line());
            missing.push(piece.order());
            continue;
        };
        let section = match piece {
            Piece::Drawers => Some((DRAWERS, body.clone())),
            Piece::Carried => carried(body).map(|rest| (CARRIED, rest)),
            Piece::Opening => Some((OPENING, body.clone())),
            Piece::Ladder => ladder(body).map(|lines| (LADDER, lines)),
            Piece::Notes => notes(body).map(|lines| (NOTES, lines)),
        };
        parts.extend(section.map(|(head, lines)| format!("{head}\n{lines}")));
    }
    let notice = (!missing.is_empty()).then(|| format!("{NOT_ALL}{}", missing.join(", ")));
    (parts.join("\n\n"), notice)
}

/// What the caller carries: the lines after the first one of `kioku list --by`, unless they say that it is none.
fn carried(body: &str) -> Option<String> {
    let (_, rest) = body.split_once('\n')?;
    (rest != "none").then(|| rest.to_owned())
}

/// The ladder of the session, unless it says that the session has no rung.
fn ladder(body: &str) -> Option<String> {
    (!body.starts_with("ladder | no rung")).then(|| body.to_owned())
}

/// The notes of the session: the lines of `kioku session show` that start with `- `; not the first line.
fn notes(body: &str) -> Option<String> {
    let lines: Vec<&str> = body.lines().filter(|line| line.starts_with("- ")).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::Stage;
    use crate::hook_antigravity::PLATFORM;
    use crate::hook_input::Fields;
    use crate::test_child::{is_child, rerun};
    use serde_json::json;

    fn inner(code: u8, out: &str, err: &str) -> Inner {
        Inner {
            code,
            out: out.to_owned(),
            err: err.to_owned(),
        }
    }

    /// Runs `body` with a work that has `seconds` of deadline and `stage` for the commands inside.
    fn with_work<T>(seconds: u64, stage: Stage, body: impl FnOnce(&Work<'_>) -> T) -> T {
        let moment = PLATFORM.moments.first().expect("a moment");
        let fields = Fields::default();
        let ends = Instant::now()
            .checked_add(Duration::from_secs(seconds))
            .expect("a time");
        body(&Work {
            moment,
            fields: &fields,
            stage,
            ends,
            seconds,
        })
    }

    fn says_everything(words: &[&str]) -> Inner {
        match words {
            ["list", "--drawers"] => inner(0, "every drawer: app 1\n", ""),
            ["list", "--by", _, "--all"] => inner(0, "every drawer: app\n- t1 | Mend\n", ""),
            ["brief"] => inner(0, "kioku ok | all well\nline two\n", ""),
            ["ladder"] => inner(0, "ladder t1 | work t1 | session\nagreements:\n", ""),
            _ => inner(0, "session s | 1 of 8\n- breve (agreement): short\n", ""),
        }
    }

    fn without_a_rung(words: &[&str]) -> Inner {
        match words {
            ["ladder"] => inner(0, "ladder | no rung\nname the task\n", ""),
            _ => says_everything(words),
        }
    }

    fn quiet(_: &[&str]) -> Inner {
        inner(0, "", "")
    }

    fn half(words: &[&str]) -> Inner {
        if words.first() == Some(&"brief") {
            inner(0, "", "")
        } else {
            says_everything(words)
        }
    }

    fn slow(words: &[&str]) -> Inner {
        std::thread::sleep(Duration::from_millis(2_000));
        says_everything(words)
    }

    fn stuck_brief(words: &[&str]) -> Inner {
        if words.first() == Some(&"brief") {
            std::thread::sleep(Duration::from_millis(4_000));
        }
        says_everything(words)
    }

    fn never(_: &[&str]) -> Inner {
        panic!("a command ran");
    }

    fn text_of(outcome: &Outcome) -> (String, Option<String>) {
        let Outcome::Made(value) = outcome else {
            panic!("not an answer: {outcome:?}");
        };
        let step = &value["injectSteps"][0]["systemMessage"];
        (
            step["systemMessage"].as_str().expect("a text").to_owned(),
            step["metadata"]["user_markdown"]
                .as_str()
                .map(str::to_owned),
        )
    }

    // each piece is a command that a person types, with the name of the caller where the command takes it.
    #[test]
    fn each_piece_is_the_command_that_a_person_types() {
        assert_eq!(Piece::Drawers.words("bo"), ["list", "--drawers"]);
        assert_eq!(Piece::Carried.words("bo"), ["list", "--by", "bo", "--all"]);
        assert_eq!(Piece::Opening.words("bo"), ["brief"]);
        assert_eq!(Piece::Ladder.words("bo"), ["ladder"]);
        assert_eq!(Piece::Notes.words("bo"), ["session", "show"]);
        assert_eq!(Piece::Notes.order(), "kioku session show");
        assert_eq!(
            Piece::Carried.missing_line(),
            "(What you carry did not arrive: kioku list --by <you> --all shows it.)"
        );
    }

    // a command arrived when it ended with 0 and said something; its line break is taken off, once.
    #[test]
    fn a_command_that_ended_with_nothing_did_not_arrive() {
        assert_eq!(arrived(None), None);
        assert_eq!(arrived(Some(&inner(3, "x\n", ""))), None);
        assert_eq!(arrived(Some(&inner(0, "", ""))), None);
        assert_eq!(arrived(Some(&inner(0, " \n\n", ""))), None);
        assert_eq!(
            arrived(Some(&inner(0, "a\nb\n", ""))).as_deref(),
            Some("a\nb")
        );
        assert_eq!(
            arrived(Some(&inner(0, "a\n\n", ""))).as_deref(),
            Some("a\n")
        );
        assert_eq!(arrived(Some(&inner(0, "a", ""))).as_deref(), Some("a"));
    }

    // what the caller carries leaves out the first line, and all of it when the rest says none.
    #[test]
    fn what_the_caller_carries_has_no_first_line_and_no_none() {
        assert_eq!(
            carried("every drawer: app\n- t1 | Mend\n- t2"),
            Some("- t1 | Mend\n- t2".to_owned())
        );
        assert_eq!(carried("every drawer: app\nnone"), None);
        assert_eq!(carried("every drawer: app"), None);
        assert_eq!(carried(""), None);
        assert_eq!(
            notes("session s | 1 of 8\n- a (agreement): x\n  more\n- b (pending): y"),
            Some("- a (agreement): x\n- b (pending): y".to_owned())
        );
        assert_eq!(notes("session s | 0 of 8"), None);
    }

    // the text is the head, then each part that arrived under its header, and in place of each that did not, one fixed
    // line; the person gets the orders that were missing, in the order of the parts.
    #[test]
    fn the_text_has_what_arrived_and_a_line_for_what_did_not() {
        let pieces = [Piece::Drawers, Piece::Carried, Piece::Opening, Piece::Notes];
        let all: Vec<Option<String>> = [
            "every drawer: app 1",
            "every drawer: app\n- t1",
            "kioku ok",
            "s | 1 of 8\n- k (agreement): v",
        ]
        .iter()
        .map(|text| Some((*text).to_owned()))
        .collect();
        let (text, notice) = assemble(&pieces, &all);
        assert_eq!(
            text,
            format!(
                "{HEAD}{INTRO}\n\n{DRAWERS}\nevery drawer: app 1\n\n{CARRIED}\n- t1\n\n{OPENING}\nkioku ok\n\n{NOTES}\n- k (agreement): v"
            )
        );
        assert_eq!(notice, None);
        let none = [Some("d".to_owned()), None, None, None];
        let (text, notice) = assemble(&pieces, &none);
        assert_eq!(
            text,
            format!(
                "{HEAD}{INTRO}\n\n{DRAWERS}\nd\n\n{}\n\n{}\n\n{}",
                Piece::Carried.missing_line(),
                Piece::Opening.missing_line(),
                Piece::Notes.missing_line()
            )
        );
        assert_eq!(
            notice.as_deref(),
            Some(
                "Kioku did not deliver all of the start of this chat: kioku list --by <you> --all, kioku brief, kioku session show"
            )
        );
        assert!(!text.ends_with('\n'));
    }

    // the three commands are run, each as the caller types it, and what each said is in the text; nothing is added.
    #[test]
    fn the_commands_make_the_text() {
        let outcome = with_work(10, says_everything, |work| gather(work, false, false));
        let (text, notice) = text_of(&outcome);
        assert!(text.starts_with(HEAD), "{text}");
        assert!(text.contains("kioku ok | all well\nline two"), "{text}");
        assert!(text.contains(&format!("{CARRIED}\n- t1 | Mend")), "{text}");
        assert!(!text.contains(NOTES), "{text}");
        assert_eq!(notice, None);
        let after = |stage: Stage, worker: bool| {
            text_of(&within(
                Call {
                    dir: None,
                    session: Some("chat-1".to_owned()),
                },
                || with_work(10, stage, |work| gather(work, true, worker)),
            ))
            .0
        };
        let notes = format!("{NOTES}\n- breve (agreement): short");
        let ladder = format!("{LADDER}\nladder t1 | work t1 | session\nagreements:");
        let text = after(says_everything, false);
        assert!(text.ends_with(&format!("{ladder}\n\n{notes}")), "{text}");
        for (stage, worker) in [
            (says_everything as Stage, true),
            (without_a_rung as Stage, false),
        ] {
            let text = after(stage, worker);
            assert!(text.ends_with(&notes), "{text}");
            assert!(!text.contains("adder"), "{text}");
        }
    }

    // a command that ends with 0 and says nothing is a failure, with code 0, when none of the three arrived.
    #[test]
    fn nothing_said_with_status_zero_is_another_failure() {
        let (text, notice) = text_of(&with_work(10, quiet, |work| gather(work, false, false)));
        assert!(text.contains("(it failed with code 0)"), "{text}");
        assert!(
            notice
                .as_deref()
                .is_some_and(|n| n.starts_with("Kioku could not prepare the opening (code 0)")),
            "{notice:?}"
        );
        let (text, notice) = text_of(&with_work(10, half, |work| gather(work, false, false)));
        assert!(text.contains(&Piece::Opening.missing_line()), "{text}");
        assert!(text.contains("every drawer: app 1"), "{text}");
        assert_eq!(
            notice.as_deref(),
            Some("Kioku did not deliver all of the start of this chat: kioku brief")
        );
    }

    fn only_the_drawers(words: &[&str]) -> Inner {
        match words {
            ["list", "--drawers"] => says_everything(words),
            _ => inner(1, "", "bad"),
        }
    }

    fn only_what_is_carried(words: &[&str]) -> Inner {
        match words {
            ["list", "--by", ..] => says_everything(words),
            _ => inner(1, "", "bad"),
        }
    }

    fn only_the_opening(words: &[&str]) -> Inner {
        match words {
            ["brief"] => says_everything(words),
            _ => inner(1, "", "bad"),
        }
    }

    // when only one of the three commands arrives, whichever it is (also the last one), what arrived is given and the
    // other two are said as missing: it is not the failure of a start of which none arrived.
    #[test]
    fn one_command_that_arrives_is_enough_to_give_the_start() {
        for (stage, has, missing) in [
            (
                only_the_drawers as Stage,
                "every drawer: app 1",
                "kioku list --by <you> --all, kioku brief",
            ),
            (
                only_what_is_carried as Stage,
                "- t1 | Mend",
                "kioku list --drawers, kioku brief",
            ),
            (
                only_the_opening as Stage,
                "kioku ok | all well\nline two",
                "kioku list --drawers, kioku list --by <you> --all",
            ),
        ] {
            let (text, notice) = text_of(&with_work(10, stage, |work| gather(work, false, false)));
            assert!(text.contains(has), "{text}");
            assert!(!text.contains("could not prepare"), "{text}");
            assert_eq!(
                notice.as_deref(),
                Some(
                    format!("Kioku did not deliver all of the start of this chat: {missing}")
                        .as_str()
                )
            );
        }
    }

    // none arrived: a command that says that the house does not answer, whichever it is, wins over any other failure, and
    // the person reads the line of the brief when the brief is one of them; otherwise the first of the order that failed.
    #[test]
    fn the_failure_that_is_said_is_the_one_that_the_contract_names() {
        let said = |one: Inner, two: Inner, three: Inner| {
            let list = [Some(one), Some(two), Some(three)];
            with_work(5, says_everything, |work| nothing_came(work, &list))
        };
        assert_eq!(
            said(
                inner(2, "", "bad one"),
                inner(3, "", "house two"),
                inner(3, "house three\n", "")
            ),
            Outcome::NoAnswer("house three".to_owned())
        );
        assert_eq!(
            said(
                inner(2, "", "bad one"),
                inner(3, "", "house two"),
                inner(2, "", "bad three")
            ),
            Outcome::NoAnswer("house two".to_owned())
        );
        assert_eq!(
            said(
                inner(2, "", "bad one"),
                inner(1, "", "bad two"),
                inner(0, "", "")
            ),
            Outcome::Failed {
                code: 2,
                line: "bad one".to_owned()
            }
        );
        let late = with_work(5, says_everything, |work| {
            nothing_came(work, &[None, None, None])
        });
        assert_eq!(late, Outcome::TooLate(5));
    }

    // the commands run at once and share the deadline: three that take two seconds each fit in three, which they would
    // not do one after the other.
    #[test]
    fn the_commands_run_at_once_and_share_the_deadline() {
        let commands: Vec<Vec<String>> = [Piece::Drawers, Piece::Carried, Piece::Opening]
            .iter()
            .map(|piece| piece.words("bo"))
            .collect();
        let began = Instant::now();
        let got =
            with_work(4, slow, |work| run_together(work, &commands)).expect("the commands ran");
        assert!(got.iter().all(Option::is_some), "{got:?}");
        assert!(
            began.elapsed() < Duration::from_millis(3_500),
            "{:?}",
            began.elapsed()
        );
    }

    // a command that does not end by the limit does not arrive, and the others do.
    #[test]
    fn a_command_that_does_not_end_in_time_does_not_arrive() {
        let commands: Vec<Vec<String>> = [Piece::Drawers, Piece::Carried, Piece::Opening]
            .iter()
            .map(|piece| piece.words("bo"))
            .collect();
        let began = Instant::now();
        let got = with_work(2, stuck_brief, |work| run_together(work, &commands))
            .expect("the commands ran");
        assert!(got.first().is_some_and(Option::is_some));
        assert!(got.get(1).is_some_and(Option::is_some));
        assert!(got.get(2).is_some_and(Option::is_none));
        assert!(
            began.elapsed() < Duration::from_millis(2_500),
            "{:?}",
            began.elapsed()
        );
    }

    // the limit of the commands: a second before the deadline (half a second when it is of one second), never before a
    // moment from now and never after the deadline.
    #[test]
    fn the_limit_is_a_second_short_of_the_deadline() {
        for (seconds, low, high) in [
            (20, 18_900, 19_100),
            (4, 2_900, 3_100),
            (2, 900, 1_100),
            (1, 400, 600),
        ] {
            let left = with_work(seconds, says_everything, |work| {
                limit(work).saturating_duration_since(Instant::now())
            });
            let millis = left.as_millis();
            assert!((low..=high).contains(&millis), "{seconds}: {millis}");
        }
        let past = with_work(1, says_everything, |work| {
            let late = Work {
                ends: Instant::now(),
                ..*work
            };
            limit(&late) <= late.ends
        });
        assert!(past);
    }

    // a start with no summary in the record is `{}` and runs nothing. Runs in a clean child so the watch thread never
    // reads KIOKU_AGENT or opens the developer's house.
    #[test]
    fn without_a_summary_the_invocation_is_empty_and_runs_nothing() {
        let name = "hook_antigravity_start::tests::without_a_summary_the_invocation_is_empty_and_runs_nothing";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            return;
        }
        let outcome = with_work(5, never, invocation_work);
        assert_eq!(outcome, Outcome::Made(json!({})));
    }
}
