//! The moment `stop` of a platform: the agent has just answered and the turn closes. The hook looks at what the agent
//! did in the turn, which it reads from the record of the conversation, and when the agent wrote work and no order of
//! Kioku moved its ladder, it bounces once with a notice that the platform hands to the model. In every other case, and
//! in every failure, it says nothing. Each platform writes its record in a form of its own, so the reading of the record
//! is given by the platform; the decision and the notice are the same for all.

use crate::bounce_plan::{changes, plan};
use crate::hook::{Moment, Outcome};
use crate::hook_input::Fields;
use crate::hook_own::Work;
use crate::hook_stop_drawers::Roots;
use crate::hook_stop_text::notice;
use crate::session::{current_dir, declared_agent, open_store};
use crate::transcript::{Span, read_span};
use kioku_core::platform::user_home;
use kioku_core::{AgentInfo, AgentKind, Store};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The fields of the input that this moment keeps besides the folder and the session.
pub(crate) const KEEPS: &[&str] = &["transcript_path", "stop_hook_active", "agent_id"];

/// What the moment does when it has nothing to say: the same for a quiet close and for a failure. The work finished
/// and made an empty answer; it is not a failure.
fn quiet() -> Outcome {
    Outcome::Made(Value::Object(Map::new()))
}

/// How a platform reads its record: the turn and the step from the file at the path, with the folder of the call for the
/// lines that do not say theirs and the variables of the environment. `None` when the record cannot be read or an order
/// that moves the ladder was given in the turn.
pub(crate) type Reader = fn(&Path, Option<&Path>, &dyn Fn(&str) -> Option<String>) -> Option<Span>;

/// The work of the moment with the record of Claude Code: the notice when the turn asks for one, and nothing otherwise.
pub(crate) fn work(given: &Work<'_>) -> Outcome {
    work_with(given, read_span)
}

/// The work of the moment with the record that `reader` reads.
pub(crate) fn work_with(given: &Work<'_>, reader: Reader) -> Outcome {
    decide(given.fields, reader).map_or_else(quiet, Outcome::Delivered)
}

/// The path of the record: a text that is an absolute path, or that begins with `~/` and is resolved with the home of
/// the user.
pub(crate) fn record_path(value: &Value) -> Option<PathBuf> {
    let text = value.as_str()?;
    let path = match text.strip_prefix("~/") {
        Some(rest) => user_home()?.join(rest),
        None => PathBuf::from(text),
    };
    path.is_absolute().then_some(path)
}

/// Whether the platform is already continuing because of a hook of a close: only the boolean `true` says it.
fn continuing(kept: &Map<String, Value>) -> bool {
    kept.get("stop_hook_active") == Some(&Value::Bool(true))
}

/// Whether the close is the one of a subagent: only an `agent_id` that is a text that is not empty says it.
fn of_a_subagent(kept: &Map<String, Value>) -> bool {
    matches!(kept.get("agent_id"), Some(Value::String(id)) if !id.is_empty())
}

/// The agent that writes in Kioku: the one that is registered in the house and is not a worker, with the open database.
/// `None` when the database cannot be opened, the agent is not registered or it is a worker.
pub(crate) fn writer(name: &str) -> Option<(Store, AgentInfo)> {
    let (_, store) = open_store().ok()?;
    let agent = store.agent(name).ok()?;
    (agent.kind != AgentKind::Worker).then_some((store, agent))
}

/// The text of the notice, or `None` when there is nothing to bounce. The cheap things are asked first, and the
/// database is opened only when the record shows work that could count.
fn decide(fields: &Fields, reader: Reader) -> Option<String> {
    if continuing(&fields.own) || of_a_subagent(&fields.own) {
        return None;
    }
    let record = record_path(fields.own.get("transcript_path")?)?;
    let name = declared_agent().ok()??;
    let dir = fields.dir.clone().or_else(|| current_dir().ok());
    let span = reader(&record, dir.as_deref(), &|variable| {
        std::env::var(variable).ok()
    })?;
    bounce(&span, &name)
}

/// The notice for the work of a turn, for the agent `name`, or `None` when there is nothing to bounce: a commit or two
/// written files count, the database is opened only then, and only the changes in the drawers of a writer that were not
/// already bounced in the step are said. It is the same for every platform that closes a turn.
pub(crate) fn bounce(span: &Span, name: &str) -> Option<String> {
    if span.commits.is_empty() && span.writes.len() < 2 {
        return None;
    }
    let (store, agent) = writer(name)?;
    let roots = Roots::load(&store, &agent).ok()?;
    let found = plan(changes(span, &roots), &span.bounced)?;
    Some(notice(&found))
}

/// The answer of the moment: `{}`, or only `hookSpecificOutput` with the event and the notice. Nothing else is ever
/// said, and a failure of any kind is `{}`.
pub(crate) fn answer(moment: &Moment, outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Delivered(text) => serde_json::json!({
            "hookSpecificOutput": { "hookEventName": moment.event, "additionalContext": text }
        }),
        _ => Value::Object(Map::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Platform, serve, silence_panics};
    use crate::hook_input::FieldNames;
    use crate::hook_own::Own;
    use crate::test_child::{is_child, rerun};

    fn row() -> Moment {
        Moment {
            name: "stop",
            event: "Stop",
            inner: &[],
            input_cap: 1,
            default_deadline: 5,
            hook_timeout: 10,
            answer,
            own: Some(Own {
                fields: KEEPS,
                work,
            }),
        }
    }

    // the answer has only the event and the notice when there is one, and is an empty object for anything else.
    #[test]
    fn the_answer_is_an_empty_object_or_only_the_event_and_the_notice() {
        let moment = row();
        let said = answer(&moment, &Outcome::Delivered("text".to_owned()));
        assert_eq!(
            said,
            serde_json::json!({"hookSpecificOutput": {"hookEventName": "Stop", "additionalContext": "text"}})
        );
        for outcome in [
            Outcome::NoAnswer("x".to_owned()),
            Outcome::TooLate(5),
            Outcome::Failed {
                code: 2,
                line: "x".to_owned(),
            },
            Outcome::HookFailed,
            quiet(),
        ] {
            assert_eq!(answer(&moment, &outcome).to_string(), "{}");
        }
    }

    // a close with nothing to say is an answer that the work made, and not a failure with status 0: with no record to
    // read the work is quiet, and its answer is `{}`.
    #[test]
    fn a_quiet_close_is_an_answer_made_and_not_a_failure() {
        let moment = row();
        let fields = Fields::default();
        let given = Work {
            moment: &moment,
            fields: &fields,
            stage: crate::hook::inside,
            ends: std::time::Instant::now(),
            seconds: 5,
        };
        let outcome = work(&given);
        assert_eq!(outcome, Outcome::Made(Value::Object(Map::new())));
        assert_eq!(answer(&moment, &outcome).to_string(), "{}");
    }

    // only the boolean true and a text that is not empty say that the close continues or is of a subagent.
    #[test]
    fn only_the_exact_forms_of_the_flags_count() {
        let kept = |value: serde_json::Value| value.as_object().cloned().unwrap_or_default();
        assert!(continuing(&kept(
            serde_json::json!({"stop_hook_active": true})
        )));
        for bad in [
            serde_json::json!({"stop_hook_active": false}),
            serde_json::json!({"stop_hook_active": "true"}),
            serde_json::json!({"stop_hook_active": 1}),
            serde_json::json!({"stop_hook_active": null}),
            serde_json::json!({}),
        ] {
            assert!(!continuing(&kept(bad)));
        }
        assert!(of_a_subagent(&kept(serde_json::json!({"agent_id": "a1"}))));
        for bad in [
            serde_json::json!({"agent_id": ""}),
            serde_json::json!({"agent_id": 5}),
            serde_json::json!({"agent_id": null}),
            serde_json::json!({"agent_id": ["a"]}),
            serde_json::json!({}),
        ] {
            assert!(!of_a_subagent(&kept(bad)));
        }
    }

    // the record is a text that is an absolute path; `~/` is the user home of the environment, and a relative one,
    // an empty one and anything that is not a text are not a record.
    #[test]
    fn the_record_is_an_absolute_path_or_one_that_begins_with_a_tilde() {
        let path = |value: Value| record_path(&value);
        let abs = if cfg!(windows) {
            r"C:\a\b.jsonl"
        } else {
            "/a/b.jsonl"
        };
        assert_eq!(path(Value::from(abs)), Some(PathBuf::from(abs)));
        for bad in [
            Value::from("rel.jsonl"),
            Value::from("./rel.jsonl"),
            Value::from(""),
            Value::from("~"),
            Value::from("~x/a"),
            Value::Null,
            Value::from(5),
            Value::Bool(true),
        ] {
            assert_eq!(record_path(&bad), None, "{bad}");
        }
    }

    fn boom(_: &Work<'_>) -> Outcome {
        panic!("this must not be written");
    }

    static BOOM_ROW: Moment = Moment {
        name: "stop",
        event: "Stop",
        inner: &[],
        input_cap: 4096,
        default_deadline: 5,
        hook_timeout: 10,
        answer,
        own: Some(Own {
            fields: KEEPS,
            work: boom,
        }),
    };

    static BOOM_PLATFORM: Platform = Platform {
        name: "claude-code",
        fields: FieldNames {
            dir: "cwd",
            session: "session_id",
        },
        moments: &[],
    };

    // a panic inside the work writes nothing on the errors and the answer is `{}` with status 0: the test program runs
    // again as a child whose work falls on purpose.
    #[test]
    fn a_panic_inside_the_work_is_an_empty_object_and_writes_nothing() {
        let name =
            "hook_stop::tests::a_panic_inside_the_work_is_an_empty_object_and_writes_nothing";
        if !is_child() {
            let done = rerun(name, &[]);
            assert!(done.status.success(), "{done:?}");
            assert!(
                done.stderr.is_empty(),
                "{:?}",
                String::from_utf8_lossy(&done.stderr)
            );
            let said = String::from_utf8_lossy(&done.stdout);
            assert!(said.contains("... {}\n"), "{said}");
            return;
        }
        silence_panics();
        serve(
            &BOOM_PLATFORM,
            &BOOM_ROW,
            crate::hook::inside,
            Box::new(std::io::empty()),
            &mut std::io::stdout(),
        )
        .expect("the answer is written");
    }

    // the folder and the environment of the process are the same after the moment as before, even though the input gives
    // another folder: the program runs again as a child that has a house of its own.
    #[test]
    fn the_folder_and_the_environment_of_the_process_are_not_touched() {
        let name =
            "hook_stop::tests::the_folder_and_the_environment_of_the_process_are_not_touched";
        let root = std::env::var_os("KIOKU_TEST_ROOT").map_or_else(
            || std::env::temp_dir().join(format!("kioku-untouched-{}", std::process::id())),
            PathBuf::from,
        );
        if !is_child() {
            let house = root.join("house");
            std::fs::create_dir_all(&house).expect("a house folder");
            std::fs::create_dir_all(root.join("elsewhere")).expect("another folder");
            let place = house.display().to_string();
            let user = root.display().to_string();
            let done = rerun(
                name,
                &[
                    ("KIOKU_HOME", place.as_str()),
                    ("KIOKU_AGENT", "pat"),
                    ("HOME", user.as_str()),
                    ("KIOKU_TEST_ROOT", user.as_str()),
                ],
            );
            std::fs::remove_dir_all(&root).ok();
            assert!(done.status.success(), "{done:?}");
            assert!(
                done.stderr.is_empty(),
                "{:?}",
                String::from_utf8_lossy(&done.stderr)
            );
            assert!(
                String::from_utf8_lossy(&done.stdout).contains("UNTOUCHED OK"),
                "{done:?}"
            );
            return;
        }
        let made = crate::hook::inside(&["admin", "init", "--owner", "pat"]);
        assert_eq!(made.code, 0, "{made:?}");
        let house = root.join("house");
        let line = |path: &str| {
            serde_json::json!({"type": "assistant", "cwd": house.display().to_string(), "message": {"role": "assistant", "content": [{"type": "tool_use", "id": path, "name": "Write", "input": {"file_path": house.join(path).display().to_string()}}]}}).to_string()
        };
        let record = root.join("record.jsonl");
        std::fs::write(&record, format!("{}\n{}\n", line("a.md"), line("b.md"))).expect("a record");
        let input = serde_json::json!({"transcript_path": record.display().to_string(), "cwd": root.join("elsewhere").display().to_string()});
        let snapshot = || {
            let mut vars: Vec<_> = std::env::vars_os().collect();
            vars.sort();
            (std::env::current_dir().expect("a folder"), vars)
        };
        let before = snapshot();
        let moment = crate::hook_claude_code::PLATFORM
            .moments
            .iter()
            .find(|moment| moment.name == "stop")
            .expect("the moment");
        let mut out = Vec::new();
        serve(
            &crate::hook_claude_code::PLATFORM,
            moment,
            crate::hook::inside,
            Box::new(std::io::Cursor::new(input.to_string().into_bytes())),
            &mut out,
        )
        .expect("the answer is written");
        assert!(
            String::from_utf8_lossy(&out).contains("hookSpecificOutput"),
            "it must have bounced"
        );
        assert_eq!(snapshot(), before);
        println!("UNTOUCHED OK");
    }
}
