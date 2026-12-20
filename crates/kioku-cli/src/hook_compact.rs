//! Two moments of Claude Code that come after the start of a session. `session-start-compact` gives the model, after a
//! compact, the ladder of its session (`kioku ladder`) and, behind it, the notes of the session (`kioku session show`),
//! and on every start it leaves the pointer from the process of the session to the session (`session_process`).
//! `session-end` files the notes away by itself, without the list of `kioku session close`, and says nothing. Both
//! work with the folder and the session of the call.

use crate::hook::{Inner, Moment, Outcome, first_line};
use crate::hook_claude_code::{rearm_here, with_notice};
use crate::hook_fit::{Fitted, Pieces, fit};
use crate::hook_own::Work;
use crate::nucleus_disk::Folder;
use crate::session::{
    declared_session, locate_home, open_store, required_agent, session_of_the_call,
};
use crate::session_process;
use kioku_core::AgentKind;
use serde_json::{Map, Value};

/// The field of the input that says how the session started.
const SOURCE: &str = "source";
/// The only way of starting that brings something back.
const COMPACT: &str = "compact";
/// The most letters of the first line of a failure that the person reads.
const LINE_LIMIT: usize = 500;

/// The header of the notes for an agent.
pub(crate) const HEADER_AGENT: &str =
    "How you and the owner of the house were working before the compact:";
/// The header of the notes for a worker.
pub(crate) const HEADER_WORKER: &str =
    "How you and whoever gave you this job were working before the compact:";
/// What the model reads when its ladder did not come.
pub(crate) const NO_LADDER: &str =
    "Your ladder did not arrive after the compact; `kioku ladder` can give it.";
/// What the model reads when the deadline ran out.
pub(crate) const TOO_LATE: &str = "Kioku does not answer: the ladder and the notes of the session did not arrive after the compact, and the owner of the house does not know yet. `kioku ladder` and `kioku session show` may still answer.";
/// What the model reads when the hook itself failed.
pub(crate) const HOOK_FAILED: &str = "Kioku could not prepare what comes back after the compact (the hook itself failed), and the owner of the house does not know yet. `kioku ladder` and `kioku session show` may still answer.";
/// What the person reads when the hook itself failed.
const HOOK_FAILED_PERSON: &str =
    "Kioku could not prepare what comes back after the compact: the hook itself failed";
/// What the person reads when the ladder was cut.
const LADDER_CUT_PERSON: &str =
    "the ladder did not fit in what a hook can give and was cut after its last whole line";
/// What the person reads when the notes were cut.
const NOTES_CUT_PERSON: &str = "the notes of the session did not fit in what a hook can give and were cut after their last whole line";

/// What `kioku ladder` gave.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Ladder {
    /// It was not asked for: a worker has no ladder.
    Skipped,
    Lines(Vec<String>),
    /// It failed: the first line of the failure.
    Failed(String),
}

/// What `kioku session show` gave.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Notes {
    /// The lines of the notes, the one of the session first, when there are notes.
    Lines(Vec<String>),
    /// No notes.
    Empty,
    /// It failed: the first line of the failure.
    Failed(String),
    /// There is no house.
    NoHouse,
}

/// The lines of a text as they are, without the line break that ends it.
fn lines_of(text: &str) -> Vec<String> {
    text.strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .map(str::to_owned)
        .collect()
}

/// The first line of a failure, as the terminal would have written it, of 500 letters at most: the first 497 and three
/// points when it is longer.
fn failure_line(done: &Inner) -> String {
    let line = first_line(done);
    if line.is_empty() {
        return "it said nothing".to_owned();
    }
    if line.chars().count() <= LINE_LIMIT {
        return line;
    }
    let kept = LINE_LIMIT.saturating_sub(3);
    line.chars().take(kept).chain("...".chars()).collect()
}

/// What the ladder command said.
pub(crate) fn ladder_of(done: &Inner) -> Ladder {
    if done.code == 0 && !done.out.trim().is_empty() {
        Ladder::Lines(lines_of(&done.out))
    } else {
        Ladder::Failed(failure_line(done))
    }
}

/// How many lines of notes the first line of `kioku session show` says.
fn notes_count(first: &str) -> u32 {
    let mut parts = first.split(" | ");
    let (Some(head), Some(count)) = (parts.next(), parts.next()) else {
        return 0;
    };
    if !head.starts_with("session ") {
        return 0;
    }
    count
        .split(' ')
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0)
}

/// What the command that shows the notes said; `ladder_came` says that the ladder came, so that a house that is not
/// there is a failure and not a silence.
pub(crate) fn notes_of(done: &Inner, ladder_came: bool) -> Notes {
    match done.code {
        0 => {
            let lines = lines_of(&done.out);
            if lines.first().is_some_and(|first| notes_count(first) > 0) {
                Notes::Lines(lines)
            } else {
                Notes::Empty
            }
        }
        3 if !ladder_came => Notes::NoHouse,
        _ => Notes::Failed(failure_line(done)),
    }
}

/// The object that Claude Code reads: what the model reads and what the person reads, each only when there is one.
fn object(event: &str, context: Option<String>, message: Option<String>) -> Value {
    let mut answer = Map::new();
    if let Some(text) = context {
        let mut special = Map::new();
        special.insert("hookEventName".to_owned(), Value::String(event.to_owned()));
        special.insert("additionalContext".to_owned(), Value::String(text));
        answer.insert("hookSpecificOutput".to_owned(), Value::Object(special));
    }
    if let Some(text) = message {
        answer.insert("systemMessage".to_owned(), Value::String(text));
    }
    Value::Object(answer)
}

/// The answer of `session-start-compact` for what the commands said.
pub(crate) fn answer_for(event: &str, worker: bool, ladder: &Ladder, notes: &Notes) -> Value {
    if matches!(notes, Notes::NoHouse) {
        return object(event, None, None);
    }
    let mut ladder_said = None;
    let mut notes_said = None;
    let ladder_lines = match ladder {
        Ladder::Skipped => Vec::new(),
        Ladder::Lines(lines) => lines.clone(),
        Ladder::Failed(line) => {
            ladder_said = Some(format!(
                "the ladder did not arrive after the compact: {line}"
            ));
            vec![NO_LADDER.to_owned()]
        }
    };
    let note_lines = match notes {
        Notes::Lines(lines) => lines.clone(),
        Notes::Failed(line) => {
            notes_said = Some(format!(
                "the notes of the session did not arrive after the compact: {line}"
            ));
            Vec::new()
        }
        Notes::Empty | Notes::NoHouse => Vec::new(),
    };
    let mut context = None;
    if !matches!(ladder, Ladder::Skipped) || !note_lines.is_empty() {
        let header = if worker { HEADER_WORKER } else { HEADER_AGENT };
        let Fitted {
            text,
            ladder_cut,
            notes_cut,
        } = fit(&Pieces {
            ladder: &ladder_lines,
            header,
            notes: &note_lines,
        });
        if ladder_cut {
            ladder_said = Some(LADDER_CUT_PERSON.to_owned());
        }
        if notes_cut {
            notes_said = Some(NOTES_CUT_PERSON.to_owned());
        }
        context = Some(text);
    }
    let said: Vec<String> = [ladder_said, notes_said].into_iter().flatten().collect();
    let message = (!said.is_empty()).then(|| format!("Kioku: {}", said.join("; ")));
    object(event, context, message)
}

/// Whether the caller is a worker: only what the house says about it counts, and what cannot be read is an agent.
pub(crate) fn caller_is_worker() -> bool {
    let Ok(name) = required_agent() else {
        return false;
    };
    let Ok((_, store)) = open_store() else {
        return false;
    };
    store
        .agent(&name)
        .is_ok_and(|agent| agent.kind == AgentKind::Worker)
}

/// The own work of `session-start-compact`: nothing unless the session started with a compact and there is a session.
/// The warning of a full window is rearmed first, and a rearming that fails is added to what the person reads.
pub(crate) fn compact_work(work: &Work<'_>) -> Outcome {
    point_here();
    let is_compact = work.fields.own_text(SOURCE) == Some(COMPACT);
    if !is_compact || declared_session().is_none() {
        return Outcome::Made(object(work.moment.event, None, None));
    }
    let notice = rearm_here();
    with_notice(work.moment, gather(work, caller_is_worker()), notice)
}

/// Asks for the ladder (not for a worker) and then for the notes, and builds the answer. The deadline is looked at
/// before each command.
pub(crate) fn gather(work: &Work<'_>, worker: bool) -> Outcome {
    if work.is_late() {
        return Outcome::TooLate(work.seconds);
    }
    let ladder = if worker {
        Ladder::Skipped
    } else {
        ladder_of(&(work.stage)(&["ladder"]))
    };
    if work.is_late() {
        return Outcome::TooLate(work.seconds);
    }
    let shown = (work.stage)(&["session", "show"]);
    let notes = notes_of(&shown, matches!(ladder, Ladder::Lines(_)));
    Outcome::Made(answer_for(work.moment.event, worker, &ladder, &notes))
}

/// The answer of `session-start-compact` for each outcome.
pub(crate) fn compact_answer(moment: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Made(value) => value.clone(),
        Outcome::TooLate(seconds) => object(
            moment.event,
            Some(TOO_LATE.to_owned()),
            Some(format!(
                "Kioku does not answer: the ladder and the notes of the session did not arrive in {seconds} s after the compact"
            )),
        ),
        _ => object(
            moment.event,
            Some(HOOK_FAILED.to_owned()),
            Some(HOOK_FAILED_PERSON.to_owned()),
        ),
    }
}

/// Leaves, for every way of starting, the pointer from the process that runs the session to the session of the input,
/// in the house of the folder of the input. A pointer that cannot be written changes nothing else.
fn point_here() {
    let Some(session) = session_of_the_call() else {
        return;
    };
    if let Ok(folder) = locate_home().and_then(|home| Folder::of(&home)) {
        session_process::leave(&folder, &session).ok();
    }
}

/// The own work of `session-end`: files the notes of the session away when there is a session, by itself and not by
/// the command of an agent, which stops while something is open; what happened is not said.
pub(crate) fn end_work(work: &Work<'_>) -> Outcome {
    if let Some(session) = declared_session()
        && !work.is_late()
        && let Ok(folder) = locate_home().and_then(|home| Folder::of(&home))
    {
        drop(folder.close(&session));
    }
    Outcome::Made(Value::Object(Map::new()))
}

/// The answer of `session-end` and `session-env`: always the empty object, whatever happened.
pub(crate) fn end_answer(_: &Moment, _: &Outcome) -> Value {
    Value::Object(Map::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Stage, serve};
    use crate::hook_claude_code::PLATFORM;
    use crate::hook_input::Fields;
    use crate::session::{Call, within};
    use crate::test_child::{is_child, rerun};
    use std::cell::RefCell;
    use std::time::{Duration, Instant};

    thread_local! {
        static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn moment(name: &str) -> &'static Moment {
        PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == name)
            .expect("the moment is in the table")
    }

    fn said(code: u8, out: &str, err: &str) -> Inner {
        Inner {
            code,
            out: out.to_owned(),
            err: err.to_owned(),
        }
    }

    /// A stage that notes what it was asked and answers as the real commands would for a session with two notes.
    fn pretend(words: &[&str]) -> Inner {
        CALLS.with(|calls| calls.borrow_mut().push(words.join(" ")));
        match words {
            ["ladder"] => said(
                0,
                "ladder s-1 | work s-1 | session\nwork s-1 | A task\n",
                "",
            ),
            ["session", "show"] => said(
                0,
                "session s1 | 2 of 8 | rung s-1\n- a (agreement): one\n- b (pending, from wil): two\n",
                "",
            ),
            _ => said(0, "session archived | s1\n", ""),
        }
    }

    fn calls() -> Vec<String> {
        CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
    }

    fn work_with<'a>(
        moment: &'a Moment,
        fields: &'a Fields,
        stage: Stage,
        ends: Instant,
    ) -> Work<'a> {
        Work {
            moment,
            fields,
            stage,
            ends,
            seconds: 20,
        }
    }

    fn in_a_year() -> Instant {
        Instant::now()
            .checked_add(Duration::from_secs(3600))
            .expect("an hour from now")
    }

    fn context(value: &Value) -> &str {
        value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .expect("a context")
    }

    // the ladder is asked first and then the notes; the text is the first line, the ladder, a blank line, the header and
    // the notes, each as it came.
    #[test]
    fn the_ladder_is_asked_before_the_notes_and_goes_before_them() {
        let fields = Fields::default();
        let work = work_with(
            moment("session-start-compact"),
            &fields,
            pretend,
            in_a_year(),
        );
        let Outcome::Made(value) = gather(&work, false) else {
            panic!("an answer");
        };
        assert_eq!(calls(), ["ladder", "session show"]);
        assert_eq!(
            context(&value),
            format!(
                "{}\nladder s-1 | work s-1 | session\nwork s-1 | A task\n\n{HEADER_AGENT}\nsession s1 | 2 of 8 | rung s-1\n- a (agreement): one\n- b (pending, from wil): two",
                crate::hook_fit::FIRST
            )
        );
        assert!(value.get("systemMessage").is_none());
    }

    // a worker is never asked for a ladder: only the notes, with the header of whoever gave it the job.
    #[test]
    fn a_worker_is_not_asked_for_a_ladder() {
        let fields = Fields::default();
        let work = work_with(
            moment("session-start-compact"),
            &fields,
            pretend,
            in_a_year(),
        );
        let Outcome::Made(value) = gather(&work, true) else {
            panic!("an answer");
        };
        assert_eq!(calls(), ["session show"]);
        let text = context(&value);
        assert!(
            text.contains(HEADER_WORKER) && !text.contains("ladder"),
            "{text}"
        );
    }

    fn slow(words: &[&str]) -> Inner {
        std::thread::sleep(Duration::from_millis(150));
        pretend(words)
    }

    // the deadline is looked at before each command: when it is over after the ladder, the notes are not asked for, and when
    // it is over from the start nothing is asked. Runs in a clean child so `end_work` never reads KIOKU_HOME.
    #[test]
    fn the_deadline_cuts_before_the_notes_are_asked() {
        let name = "hook_compact::tests::the_deadline_cuts_before_the_notes_are_asked";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            return;
        }
        let fields = Fields::default();
        let soon = Instant::now() + Duration::from_millis(50);
        let work = work_with(moment("session-start-compact"), &fields, slow, soon);
        assert_eq!(gather(&work, false), Outcome::TooLate(20));
        assert_eq!(calls(), ["ladder"]);
        let over = work_with(
            moment("session-start-compact"),
            &fields,
            pretend,
            Instant::now(),
        );
        assert_eq!(gather(&over, false), Outcome::TooLate(20));
        assert!(calls().is_empty());
        let end = work_with(moment("session-end"), &fields, pretend, Instant::now());
        within(
            Call {
                dir: Some(std::env::temp_dir()),
                session: Some("s1".to_owned()),
            },
            || end_work(&end),
        );
        assert!(calls().is_empty());
    }

    // the end files the notes away by itself, never by the command `session close`, and its answer is always `{}`.
    // Runs in a clean child so `end_work` never reads KIOKU_HOME or closes a real session.
    #[test]
    fn the_end_closes_the_session_and_says_nothing() {
        let name = "hook_compact::tests::the_end_closes_the_session_and_says_nothing";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            return;
        }
        let fields = Fields::default();
        let moment = moment("session-end");
        let work = work_with(moment, &fields, pretend, in_a_year());
        let call = Call {
            dir: Some(std::env::temp_dir()),
            session: Some("s1".to_owned()),
        };
        let outcome = within(call, || end_work(&work));
        assert!(calls().is_empty());
        let empty = Value::Object(Map::new());
        assert_eq!(outcome, Outcome::Made(empty.clone()));
        for outcome in [
            outcome,
            Outcome::TooLate(3),
            Outcome::HookFailed,
            Outcome::Failed {
                code: 1,
                line: "x".to_owned(),
            },
        ] {
            assert_eq!((moment.answer)(moment, &outcome), empty);
        }
    }

    fn lines(count: usize) -> Vec<String> {
        (0..count).map(|index| format!("line {index}")).collect()
    }

    // what each combination of what the commands said gives the model and the person.
    #[test]
    fn what_the_commands_said_gives_the_model_and_the_person_their_texts() {
        let event = "SessionStart";
        let ladder_failed = Ladder::Failed("kioku: a cause".to_owned());
        let notes = Notes::Lines(lines(3));
        let answer = answer_for(event, false, &ladder_failed, &notes);
        assert!(context(&answer).starts_with(&format!(
            "{}\n{NO_LADDER}\n\n{HEADER_AGENT}\nline 0",
            crate::hook_fit::FIRST
        )));
        assert_eq!(
            answer["systemMessage"],
            "Kioku: the ladder did not arrive after the compact: kioku: a cause"
        );
        let notes_failed = Notes::Failed("kioku: damaged".to_owned());
        let both = answer_for(event, false, &ladder_failed, &notes_failed);
        assert_eq!(
            context(&both),
            format!("{}\n{NO_LADDER}", crate::hook_fit::FIRST)
        );
        assert_eq!(
            both["systemMessage"],
            "Kioku: the ladder did not arrive after the compact: kioku: a cause; the notes of the session did not arrive after the compact: kioku: damaged"
        );
        let worker = answer_for(event, true, &Ladder::Skipped, &notes_failed);
        assert!(worker.get("hookSpecificOutput").is_none());
        assert_eq!(
            worker["systemMessage"],
            "Kioku: the notes of the session did not arrive after the compact: kioku: damaged"
        );
        let empty = Value::Object(Map::new());
        assert_eq!(
            answer_for(event, true, &Ladder::Skipped, &Notes::Empty),
            empty
        );
        assert_eq!(
            answer_for(event, true, &Ladder::Skipped, &Notes::NoHouse),
            empty
        );
        assert_eq!(
            answer_for(event, false, &ladder_failed, &Notes::NoHouse),
            empty
        );
        let alone = answer_for(event, false, &Ladder::Lines(lines(2)), &Notes::Empty);
        assert_eq!(
            context(&alone),
            format!("{}\nline 0\nline 1", crate::hook_fit::FIRST)
        );
        assert!(alone.get("systemMessage").is_none());
    }

    // what `kioku session show` said: no house is silence only when the ladder did not come either; a failure keeps its first
    // line; notes with no line are empty.
    #[test]
    fn the_notes_command_is_read_by_its_status_and_its_first_line() {
        let house = said(3, "kioku unreachable | no house | way\n", "");
        assert_eq!(notes_of(&house, false), Notes::NoHouse);
        assert_eq!(
            notes_of(&house, true),
            Notes::Failed("kioku unreachable | no house | way".to_owned())
        );
        assert_eq!(
            notes_of(
                &said(0, "session s1 | 0 of 8 | rung none\nempty: nothing\n", ""),
                true
            ),
            Notes::Empty
        );
        assert_eq!(notes_of(&said(0, "", ""), true), Notes::Empty);
        assert!(
            matches!(notes_of(&said(0, "session s1 | 1 of 8 | rung none\n- a (agreement): x\n", ""), true), Notes::Lines(found) if found.len() == 2)
        );
        assert_eq!(
            notes_of(&said(1, "", "kioku: damaged\nmore\n"), true),
            Notes::Failed("kioku: damaged".to_owned())
        );
        assert_eq!(
            ladder_of(&said(0, " \n", "")),
            Ladder::Failed("it said nothing".to_owned())
        );
    }

    // the first line of a failure goes whole with 500 letters; with more it is cut to the first 497 and three points.
    #[test]
    fn the_first_line_of_a_failure_is_cut_to_500_letters() {
        for (size, whole) in [(499, true), (500, true), (501, false), (12_000, false)] {
            let line = "a".repeat(size);
            let cut = failure_line(&said(1, "", &format!("{line}\nsecond")));
            if whole {
                assert_eq!(cut, line);
            } else {
                assert_eq!(cut, format!("{}...", "a".repeat(497)));
            }
        }
        let accents = "\u{f1}".repeat(501);
        let cut = failure_line(&said(1, "", &accents));
        assert_eq!((cut.chars().count(), cut.ends_with("...")), (500, true));
    }

    fn boom(_: &[&str]) -> Inner {
        panic!("this must not be written");
    }

    // a command inside that falls is the hook itself failing: the model and the person read their fixed texts, and the
    // answer is one whole object. Runs in a clean child so `compact_work` never reads KIOKU_AGENT or opens the
    // developer's house.
    #[test]
    fn the_hook_itself_failing_has_its_texts() {
        let name = "hook_compact::tests::the_hook_itself_failing_has_its_texts";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            return;
        }
        let input = "{\"source\":\"compact\",\"session_id\":\"abc\"}".to_owned();
        let mut out = Vec::new();
        serve(
            &PLATFORM,
            moment("session-start-compact"),
            boom,
            Box::new(std::io::Cursor::new(input.into_bytes())),
            &mut out,
        )
        .expect("the answer is written");
        let value: Value = serde_json::from_slice(&out).expect("JSON");
        assert_eq!(context(&value), HOOK_FAILED);
        assert_eq!(value["systemMessage"], HOOK_FAILED_PERSON);
        assert_eq!(value.as_object().map(Map::len), Some(2));
    }

    // the same, as a whole process: nothing on the errors, one line, status 0.
    #[test]
    fn a_panic_after_a_compact_writes_nothing_on_the_errors() {
        let name = "hook_compact::tests::a_panic_after_a_compact_writes_nothing_on_the_errors";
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
            assert_eq!(context(&value), HOOK_FAILED);
            return;
        }
        let input = "{\"source\":\"compact\",\"session_id\":\"abc\"}".to_owned();
        crate::hook::run_with(
            "claude-code",
            "session-start-compact",
            boom,
            Box::new(std::io::Cursor::new(input.into_bytes())),
            &mut std::io::stdout(),
        )
        .expect("the answer is written");
    }

    // the texts that the model reads say facts: no order, nothing outside ASCII, no bar, no slash, no name of the variable of
    // the house, and the ones of a failure say who does not know yet.
    #[test]
    fn the_texts_for_the_model_say_facts() {
        let texts = [
            (crate::hook_fit::FIRST, false),
            (HEADER_AGENT, false),
            (HEADER_WORKER, false),
            (NO_LADDER, false),
            (crate::hook_fit::LADDER_CUT, false),
            (crate::hook_fit::NOTES_CUT, false),
            (TOO_LATE, true),
            (HOOK_FAILED, true),
        ];
        for (text, owner_does_not_know) in texts {
            for order in [
                "Tell ", "tell ", "Do not ", "do not ", "Don't", "Please", "You must", "you must",
                "Never ",
            ] {
                assert!(!text.contains(order), "{order}: {text}");
            }
            assert!(text.is_ascii(), "{text}");
            assert!(
                !text.contains('|') && !text.contains('/') && !text.contains("KIOKU_HOME"),
                "{text}"
            );
            assert_eq!(
                text.contains("does not know yet"),
                owner_does_not_know,
                "{text}"
            );
        }
    }

    // the page of the moments of Claude Code carries the fixed texts, so that a hookup can give the same.
    #[test]
    fn the_page_carries_the_fixed_texts() {
        let page = include_str!("../../../docs/reference/hooks-claude-code.md");
        for text in [
            crate::hook_fit::FIRST,
            HEADER_AGENT,
            HEADER_WORKER,
            NO_LADDER,
            crate::hook_fit::LADDER_CUT,
            crate::hook_fit::NOTES_CUT,
            TOO_LATE,
            HOOK_FAILED,
        ] {
            assert!(page.contains(text), "{text}");
        }
    }

    // the answer of the deadline: the model reads the fixed text and the person the seconds.
    #[test]
    fn the_deadline_has_its_texts() {
        let moment = moment("session-start-compact");
        let value = (moment.answer)(moment, &Outcome::TooLate(7));
        assert_eq!(context(&value), TOO_LATE);
        assert_eq!(
            value["systemMessage"],
            "Kioku does not answer: the ladder and the notes of the session did not arrive in 7 s after the compact"
        );
    }
}
