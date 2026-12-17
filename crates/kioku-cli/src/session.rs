//! What the command knows from its surroundings: the house, who calls and where.

use crate::failure::Failure;
use kioku_core::{Store, home};
use std::cell::RefCell;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The environment variable that names the house.
pub const HOME_VAR: &str = "KIOKU_HOME";
/// The environment variable that says who calls.
pub const AGENT_VAR: &str = "KIOKU_AGENT";
/// The environment variable with the job a jot belongs to.
pub const JOB_VAR: &str = "KIOKU_JOB";
/// The environment variable with the session of the caller.
pub const SESSION_VAR: &str = "KIOKU_SESSION";

/// What a call gives that the process does not: the folder it works in and its session, as a hook receives them from
/// a platform. A call lives on one thread, and neither the folder of the process nor its environment change with it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Call {
    /// The folder the call works in; the folder of the process when it is `None`.
    pub(crate) dir: Option<PathBuf>,
    /// The session of the call, already checked to be a session name; the environment gives it when it is `None`.
    pub(crate) session: Option<String>,
}

/// Who calls and where the house is, when the command line of `kioku hook` says them. They win over `KIOKU_AGENT` and
/// `KIOKU_HOME` for the whole process, as an assignment in front of the command did, so a setting starts the program
/// with words and no variable.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Given {
    pub(crate) agent: Option<String>,
    pub(crate) home: Option<String>,
}

static GIVEN: OnceLock<Given> = OnceLock::new();

/// Keeps what the command line gave, once for the process.
pub(crate) fn give(given: Given) {
    GIVEN.set(given).ok();
}

/// The value of `name` that the command line gave, or else the one of the environment.
fn given_or_environment(pick: fn(&Given) -> Option<&String>, name: &str) -> Option<OsString> {
    GIVEN
        .get()
        .and_then(pick)
        .map(OsString::from)
        .or_else(|| std::env::var_os(name))
}

/// The house as it was given: on the command line of the hook or in `KIOKU_HOME`.
pub(crate) fn given_home() -> Option<OsString> {
    given_or_environment(|given| given.home.as_ref(), HOME_VAR)
}

const NO_CALL: Call = Call {
    dir: None,
    session: None,
};

thread_local! {
    static CALL: RefCell<Call> = const { RefCell::new(NO_CALL) };
}

/// Puts back what the thread had when the call ends, also when it ends in a panic.
struct Restore(Call);

impl Drop for Restore {
    fn drop(&mut self) {
        let before = std::mem::take(&mut self.0);
        CALL.try_with(|slot| *slot.borrow_mut() = before).ok();
    }
}

/// Runs `work` on this thread with `call` as what the call gives, and puts back what was there before.
pub(crate) fn within<T>(call: Call, work: impl FnOnce() -> T) -> T {
    let before = CALL.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), call));
    let _restore = Restore(before);
    work()
}

fn call_dir() -> Option<PathBuf> {
    CALL.with(|slot| slot.borrow().dir.clone())
}

fn call_session() -> Option<String> {
    CALL.with(|slot| slot.borrow().session.clone())
}

/// The session as it is given: the one of the call and, when the call has none, the one of the environment; with
/// neither, the one that Claude Code gives. Every read of the session goes through here.
fn given_session() -> Option<OsString> {
    choose_session(call_session(), std::env::var_os(SESSION_VAR))
        .filter(|value| !value.is_empty())
        .or_else(|| crate::session_process::of_claude_code().map(OsString::from))
}

/// The session that the input of a hook gave, when it is a session name and the input gave its folder too.
pub(crate) fn session_of_the_call() -> Option<String> {
    call_dir().and(call_session())
}

fn choose_session(call: Option<String>, environment: Option<OsString>) -> Option<OsString> {
    call.map(OsString::from).or(environment)
}

/// The session the caller gave; `None` when there is none, it is empty or it is not a session name. A call gives it
/// first, the launcher in `KIOKU_SESSION` after, and Claude Code last (see `session_process`).
#[must_use]
pub fn declared_session() -> Option<String> {
    session_from(given_session())
}

fn session_from(value: Option<OsString>) -> Option<String> {
    value
        .and_then(|text| text.into_string().ok())
        .filter(|text| kioku_core::task_session::is_session(text))
}

/// The session, required.
///
/// # Errors
/// Returns a usage failure that names `KIOKU_SESSION` and says who gives it, when there is no session or it is not a
/// session name.
pub fn required_session() -> Result<String, Failure> {
    required_from(given_session())
}

fn required_from(given: Option<OsString>) -> Result<String, Failure> {
    let given = given.filter(|value| !value.is_empty());
    match given {
        None => Err(Failure::usage(format!(
            "{SESSION_VAR} is not set; whoever launches the program gives the session in it, and the program does not guess it"
        ))),
        Some(value) => session_from(Some(value)).ok_or_else(|| {
            Failure::usage(format!(
                "{SESSION_VAR} is not a session name: use 1 to 128 letters, digits, - and _; whoever launches the program gives it"
            ))
        }),
    }
}

/// The job the launcher gave, as text; `None` when the variable is not set or is empty. Whether it is a job label
/// is for the library to say.
#[must_use]
pub fn declared_job() -> Option<String> {
    job_from(std::env::var_os(JOB_VAR))
}

fn job_from(value: Option<OsString>) -> Option<String> {
    value
        .map(|text| text.to_string_lossy().into_owned())
        .filter(|text| !text.is_empty())
}

/// The caller as the launcher declared it: on the command line of the hook or in `KIOKU_AGENT`.
///
/// # Errors
/// Returns a usage failure when the variable is empty or is not UTF-8.
pub fn declared_agent() -> Result<Option<String>, Failure> {
    match given_or_environment(|given| given.agent.as_ref(), AGENT_VAR) {
        None => Ok(None),
        Some(value) => agent_from(value).map(Some),
    }
}

fn agent_from(value: OsString) -> Result<String, Failure> {
    let text = value
        .into_string()
        .map_err(|_| Failure::usage(format!("{AGENT_VAR} is not valid UTF-8")))?;
    if text.is_empty() {
        return Err(Failure::usage(format!(
            "{AGENT_VAR} is empty; the launcher must say who is calling"
        )));
    }
    Ok(text)
}

/// The caller, required.
///
/// # Errors
/// Returns a usage failure that names `KIOKU_AGENT` when the variable is not set.
pub fn required_agent() -> Result<String, Failure> {
    declared_agent()?.ok_or_else(|| {
        Failure::usage(format!(
            "{AGENT_VAR} is not set; the launcher must say who is calling"
        ))
    })
}

/// The folder the command runs in: the one of the call and, when the call has none, the one of the process.
///
/// # Errors
/// Returns a failure when the folder cannot be read.
pub fn current_dir() -> Result<PathBuf, Failure> {
    if let Some(dir) = call_dir() {
        return Ok(dir);
    }
    std::env::current_dir()
        .map_err(|error| Failure::no_home(format!("cannot read the current folder: {error}")))
}

/// The house, from the command line of the hook, from `KIOKU_HOME` or from the folders above the current one.
///
/// # Errors
/// Returns a failure that names `KIOKU_HOME` when there is no house.
pub fn locate_home() -> Result<PathBuf, Failure> {
    let cwd = current_dir()?;
    Ok(home::locate(given_home().as_deref(), &cwd)?)
}

/// Opens the database of the house.
///
/// # Errors
/// Returns a failure when there is no house or its database cannot be used.
pub fn open_store() -> Result<(PathBuf, Store), Failure> {
    let home = locate_home()?;
    let store = Store::open(&home)?;
    Ok((home, store))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_is_what_the_launcher_gave_when_it_is_a_name() {
        assert_eq!(session_from(None), None);
        assert_eq!(session_from(Some(OsString::new())), None);
        assert_eq!(session_from(Some(OsString::from("a b"))), None);
        assert_eq!(session_from(Some(OsString::from("../x"))), None);
        assert_eq!(
            session_from(Some(OsString::from("run-1_a"))),
            Some("run-1_a".to_owned())
        );
    }

    // the session of the call is given before the one of the environment, and the environment is the fallback.
    #[test]
    fn the_session_of_the_call_comes_before_the_one_of_the_environment() {
        let text = |value: &str| Some(OsString::from(value));
        assert_eq!(
            choose_session(Some("call".to_owned()), text("env")),
            text("call")
        );
        assert_eq!(choose_session(None, text("env")), text("env"));
        assert_eq!(choose_session(Some("call".to_owned()), None), text("call"));
        assert_eq!(choose_session(None, None), None);
    }

    // a session that is required is refused with the words of always when there is none or it is not a name.
    #[test]
    fn a_required_session_is_refused_when_it_is_missing_or_bad() {
        let missing = required_from(None).err().map(|failure| failure.message);
        assert!(missing.is_some_and(|text| text.contains("is not set")));
        let empty = required_from(Some(OsString::new()))
            .err()
            .map(|failure| failure.message);
        assert!(empty.is_some_and(|text| text.contains("is not set")));
        let bad = required_from(Some(OsString::from("a b")))
            .err()
            .map(|failure| failure.message);
        assert!(bad.is_some_and(|text| text.contains("is not a session name")));
        assert_eq!(
            required_from(Some(OsString::from("run-1"))).ok().as_deref(),
            Some("run-1")
        );
    }

    // the four functions read the call before the process, with the process folder and its environment left as they
    // are: this runs in a child process whose environment has a session and no house.
    #[test]
    fn the_four_functions_read_the_call_first() {
        let name = "session::tests::the_four_functions_read_the_call_first";
        if !crate::test_child::is_child() {
            for env in [vec![(SESSION_VAR, "from-env")], Vec::new()] {
                let out = crate::test_child::rerun(name, &env);
                assert!(out.status.success(), "{env:?}: {out:?}");
            }
            return;
        }
        let house = std::env::temp_dir().join(format!("kioku-call-{}", std::process::id()));
        let inside = house.join("a").join("b");
        std::fs::create_dir_all(house.join(".kioku")).unwrap();
        std::fs::create_dir_all(&inside).unwrap();
        let process_dir = std::env::current_dir().unwrap();
        let env = std::env::var(SESSION_VAR).ok();
        assert_eq!(declared_session(), env);
        assert_eq!(required_session().ok(), env);
        assert_eq!(current_dir().unwrap(), process_dir);
        let call = Call {
            dir: Some(inside.clone()),
            session: Some("from-call".to_owned()),
        };
        within(call, || {
            assert_eq!(declared_session().as_deref(), Some("from-call"));
            assert_eq!(required_session().ok().as_deref(), Some("from-call"));
            assert_eq!(current_dir().unwrap(), inside);
            assert_eq!(locate_home().unwrap(), house);
        });
        let only_dir = Call {
            dir: Some(inside.clone()),
            session: None,
        };
        within(only_dir, || {
            assert_eq!(declared_session(), env);
            assert_eq!(required_session().ok(), env);
        });
        assert_eq!(current_dir().unwrap(), process_dir);
        assert_eq!(std::env::current_dir().unwrap(), process_dir);
        assert_eq!(std::env::var(SESSION_VAR).ok(), env);
        std::fs::remove_dir_all(&house).ok();
    }

    // two calls at once in the same process do not mix, and what a call gave is gone when it ends, also by a panic.
    #[test]
    fn two_calls_at_once_do_not_mix_and_end_cleanly() {
        let seen = |dir: &str, session: &str| {
            let call = Call {
                dir: Some(PathBuf::from(dir)),
                session: Some(session.to_owned()),
            };
            std::thread::spawn(move || {
                within(call, || {
                    let mut found = Vec::new();
                    for _ in 0..200 {
                        std::thread::yield_now();
                        found.push((current_dir().ok(), declared_session()));
                    }
                    found
                })
            })
        };
        let (first, second) = (seen("/one", "uno"), seen("/two", "dos"));
        for (dir, session) in first.join().unwrap() {
            assert_eq!(
                (dir, session),
                (Some(PathBuf::from("/one")), Some("uno".to_owned()))
            );
        }
        for (dir, session) in second.join().unwrap() {
            assert_eq!(
                (dir, session),
                (Some(PathBuf::from("/two")), Some("dos".to_owned()))
            );
        }
        let call = Call {
            dir: Some(PathBuf::from("/gone")),
            session: Some("gone".to_owned()),
        };
        let ended = std::panic::catch_unwind(|| within(call, || std::panic::panic_any("stop")));
        assert!(ended.is_err());
        assert_eq!(call_dir(), None);
        assert_eq!(call_session(), None);
    }

    #[test]
    fn the_job_is_what_the_launcher_gave_unless_it_is_not_set_or_empty() {
        assert_eq!(job_from(None), None);
        assert_eq!(job_from(Some(OsString::new())), None);
        assert_eq!(
            job_from(Some(OsString::from("night-run"))),
            Some("night-run".to_owned())
        );
        assert_eq!(
            job_from(Some(OsString::from("Bad Job!"))),
            Some("Bad Job!".to_owned())
        );
    }
}
