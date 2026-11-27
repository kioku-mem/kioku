//! Command-line logic of Kioku, kept apart from the entry point so it can be tested.

use std::ffi::OsString;
use std::io::Write;

/// Exit status for a successful run.
const SUCCESS: u8 = 0;
/// Exit status when the output could not be written.
const IO_ERROR: u8 = 1;
/// Exit status for a command line that is not understood.
const USAGE: u8 = 2;

/// Runs the command line and returns the process exit status.
///
/// Only `--version` is understood. Anything else is reported on `err` with status 2.
pub fn run(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let written = match args {
        [only] if only == "--version" => {
            writeln!(out, "kioku {}", kioku_core::version()).map(|()| SUCCESS)
        }
        [] => writeln!(err, "kioku: missing argument; try `kioku --version`").map(|()| USAGE),
        [first, ..] => writeln!(
            err,
            "kioku: unsupported argument `{}`; only `--version` is understood",
            first.to_string_lossy()
        )
        .map(|()| USAGE),
    };
    written.unwrap_or(IO_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(args: &[&str]) -> (u8, String, String) {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(&args, &mut out, &mut err);
        (
            status,
            String::from_utf8_lossy(&out).into_owned(),
            String::from_utf8_lossy(&err).into_owned(),
        )
    }

    #[test]
    fn version_goes_to_the_output() {
        let (status, out, err) = call(&["--version"]);
        assert_eq!(status, 0);
        assert_eq!(out, format!("kioku {}\n", kioku_core::version()));
        assert_eq!(err, "");
    }

    #[test]
    fn anything_else_goes_to_the_error_output() {
        for args in [&[][..], &["x"][..], &["--version", "x"][..]] {
            let (status, out, err) = call(args);
            assert_eq!(status, 2);
            assert_eq!(out, "");
            assert!(err.starts_with("kioku: "));
        }
    }

    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("closed"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_closed_output_gives_status_1() {
        let args = [OsString::from("--version")];
        assert_eq!(run(&args, &mut Broken, &mut Broken), 1);
    }
}
