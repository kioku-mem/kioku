//! Check results and how they are printed.

/// Most detail lines printed for one check.
const MAX_DETAILS: usize = 60;

/// How a check ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The check passed.
    Ok,
    /// The check found a problem; the commit is refused.
    Fail,
    /// The check found something worth reading; the commit goes on.
    Warn,
    /// The check did not run.
    Skip,
}

/// The result of one check.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// Short lowercase name made of letters and hyphens.
    pub id: &'static str,
    /// How the check ended.
    pub status: Status,
    /// A few words shown next to the id.
    pub note: String,
    /// What was found, one line each.
    pub details: Vec<String>,
}

impl Outcome {
    fn make(id: &'static str, status: Status, note: &str, details: Vec<String>) -> Self {
        Self {
            id,
            status,
            note: note.to_owned(),
            details,
        }
    }

    /// A check that passed.
    #[must_use]
    pub fn ok(id: &'static str) -> Self {
        Self::make(id, Status::Ok, "", Vec::new())
    }

    /// A check that found problems.
    #[must_use]
    pub fn fail(id: &'static str, details: Vec<String>) -> Self {
        Self::make(id, Status::Fail, "", details)
    }

    /// A check that found something to read.
    #[must_use]
    pub fn warn(id: &'static str, details: Vec<String>) -> Self {
        Self::make(id, Status::Warn, "", details)
    }

    /// A check that did not run, with the reason.
    #[must_use]
    pub fn skip(id: &'static str, note: &str) -> Self {
        Self::make(id, Status::Skip, note, Vec::new())
    }

    /// `ok` when there are no problems, and `FAIL` with all of them otherwise.
    #[must_use]
    pub fn from_problems(id: &'static str, problems: Vec<String>) -> Self {
        Self::ok(id).with_problems(problems)
    }

    /// Adds a line of detail without changing how the check ended.
    #[must_use]
    pub fn with_detail(mut self, line: &str) -> Self {
        self.details.push(line.to_owned());
        self
    }

    /// Adds a few words shown next to the id.
    #[must_use]
    pub fn with_note(mut self, note: &str) -> Self {
        note.clone_into(&mut self.note);
        self
    }

    /// Turns the result into a failure when there are problems to report.
    #[must_use]
    pub fn with_problems(mut self, problems: Vec<String>) -> Self {
        if !problems.is_empty() {
            self.status = Status::Fail;
            self.details.extend(problems);
        }
        self
    }
}

/// Formats one result: a first line `ok id`, `FAIL id`, `warn id` or `skip id`, then the details.
#[must_use]
pub fn render(outcome: &Outcome, color: bool) -> String {
    let (word, code) = match outcome.status {
        Status::Ok => ("ok", "32"),
        Status::Fail => ("FAIL", "31;1"),
        Status::Warn => ("warn", "33"),
        Status::Skip => ("skip", "2"),
    };
    let label = if color {
        format!("\u{1b}[{code}m{word}\u{1b}[0m")
    } else {
        word.to_owned()
    };
    let note = if outcome.note.is_empty() {
        String::new()
    } else {
        format!(" ({})", outcome.note)
    };
    let mut lines = vec![format!("{label} {}{note}", outcome.id)];
    lines.extend(
        outcome
            .details
            .iter()
            .take(MAX_DETAILS)
            .map(|detail| format!("    {detail}")),
    );
    let hidden = outcome.details.len().saturating_sub(MAX_DETAILS);
    if hidden > 0 {
        lines.push(format!("    ... and {hidden} more"));
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// The exit status of a run: 1 when any check failed, else 0.
#[must_use]
pub fn exit_code(outcomes: &[Outcome]) -> u8 {
    u8::from(outcomes.iter().any(|o| o.status == Status::Fail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_status_starts_the_line_with_its_word() {
        assert_eq!(render(&Outcome::ok("format"), false), "ok format\n");
        assert!(render(&Outcome::fail("size", vec![]), false).starts_with("FAIL size\n"));
        assert!(render(&Outcome::warn("outdated", vec![]), false).starts_with("warn outdated\n"));
        assert!(render(&Outcome::skip("deny", "why"), false).starts_with("skip deny (why)\n"));
    }

    #[test]
    fn details_are_indented_under_the_line() {
        let text = render(&Outcome::fail("size", vec!["a.rs: too long".into()]), false);
        assert_eq!(text, "FAIL size\n    a.rs: too long\n");
    }

    #[test]
    fn no_colors_unless_asked() {
        assert!(!render(&Outcome::fail("x", vec![]), false).contains('\u{1b}'));
        assert!(render(&Outcome::fail("x", vec![]), true).contains('\u{1b}'));
    }

    #[test]
    fn long_detail_lists_are_cut() {
        let details = (0..100).map(|n| n.to_string()).collect();
        let text = render(&Outcome::fail("x", details), false);
        assert!(text.contains("... and 40 more"));
    }

    #[test]
    fn exit_code_is_1_only_when_something_failed() {
        let ok = Outcome::ok("a");
        let warn = Outcome::warn("b", vec![]);
        let fail = Outcome::fail("c", vec![]);
        assert_eq!(exit_code(&[ok.clone(), warn.clone()]), 0);
        assert_eq!(exit_code(&[ok, warn, fail]), 1);
    }

    #[test]
    fn from_problems_passes_only_without_problems() {
        assert_eq!(Outcome::from_problems("x", vec![]).status, Status::Ok);
        assert_eq!(
            Outcome::from_problems("x", vec!["y".into()]).status,
            Status::Fail
        );
        let noted = Outcome::ok("x").with_detail("note");
        assert_eq!((noted.status, noted.details.len()), (Status::Ok, 1));
    }

    #[test]
    fn problems_turn_a_pass_into_a_failure() {
        let outcome = Outcome::ok("deny").with_problems(vec!["x".into()]);
        assert_eq!(outcome.status, Status::Fail);
        assert_eq!(Outcome::ok("deny").with_problems(vec![]).status, Status::Ok);
    }
}
