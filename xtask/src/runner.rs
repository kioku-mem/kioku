//! Running outside programs, so checks can be tested with a double.

use std::io;
use std::path::Path;
use std::process::Command;

/// What a finished program left behind.
#[derive(Clone, Debug)]
pub struct Ran {
    /// Exit status, or `None` when a signal ended the program.
    pub code: Option<i32>,
    /// Standard output followed by standard error.
    pub output: String,
}

impl Ran {
    /// Whether the program exited with status 0.
    #[must_use]
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    /// The last `count` lines of the output.
    #[must_use]
    pub fn tail(&self, count: usize) -> Vec<String> {
        let all: Vec<&str> = self.output.lines().collect();
        let start = all.len().saturating_sub(count);
        all.iter()
            .skip(start)
            .map(|line| (*line).to_owned())
            .collect()
    }
}

/// Something that can run a program in a folder.
pub trait Runner {
    /// Runs `program` with `args` in `dir` and waits for it.
    ///
    /// # Errors
    /// Returns an error when the program cannot be started.
    fn run(&self, program: &str, args: &[&str], dir: &Path) -> io::Result<Ran>;
}

/// Runs real programs.
pub struct SystemRunner;

impl Runner for SystemRunner {
    fn run(&self, program: &str, args: &[&str], dir: &Path) -> io::Result<Ran> {
        let done = Command::new(program).args(args).current_dir(dir).output()?;
        let mut output = String::from_utf8_lossy(&done.stdout).into_owned();
        output.push_str(&String::from_utf8_lossy(&done.stderr));
        Ok(Ran {
            code: done.status.code(),
            output,
        })
    }
}

#[cfg(test)]
pub mod fake {
    //! A runner that answers from a script and remembers what it was asked.

    use super::{Ran, Runner};
    use std::cell::RefCell;
    use std::io;
    use std::path::Path;

    /// `Some((code, output))` answers; `None` means the program cannot be started.
    pub type Answer = Option<(i32, &'static str)>;

    /// A scripted runner.
    pub struct Fake {
        rules: Vec<(&'static str, Answer)>,
        calls: RefCell<Vec<String>>,
    }

    impl Fake {
        /// Each rule applies to the first command line that contains its text; anything else succeeds.
        #[must_use]
        pub fn new(rules: &[(&'static str, Answer)]) -> Self {
            Self {
                rules: rules.to_vec(),
                calls: RefCell::new(Vec::new()),
            }
        }

        /// Every command line asked for, in order.
        #[must_use]
        pub fn calls(&self) -> Vec<String> {
            self.calls.borrow().clone()
        }
    }

    impl Runner for Fake {
        fn run(&self, program: &str, args: &[&str], _dir: &Path) -> io::Result<Ran> {
            let line = format!("{program} {}", args.join(" "));
            self.calls.borrow_mut().push(line.clone());
            for (pattern, answer) in &self.rules {
                if line.contains(pattern) {
                    return match answer {
                        Some((code, output)) => Ok(Ran {
                            code: Some(*code),
                            output: (*output).to_owned(),
                        }),
                        None => Err(io::Error::new(io::ErrorKind::NotFound, "not found")),
                    };
                }
            }
            Ok(Ran {
                code: Some(0),
                output: String::new(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_lines() {
        let ran = Ran {
            code: Some(1),
            output: "a\nb\nc\nd\n".into(),
        };
        assert_eq!(ran.tail(2), vec!["c", "d"]);
        assert_eq!(ran.tail(10).len(), 4);
        assert!(!ran.success());
    }

    #[test]
    fn the_system_runner_runs_a_real_program_and_reports_a_missing_one() {
        let here = Path::new(".");
        let done = SystemRunner.run("git", &["--version"], here).unwrap();
        assert!(done.success());
        assert!(done.output.starts_with("git version"));
        assert!(
            SystemRunner
                .run("kioku-no-such-program", &[], here)
                .is_err()
        );
    }
}
