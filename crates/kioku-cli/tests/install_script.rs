//! The install line: `install.sh` puts both programs and then runs `kioku setup` itself, so that one line is the whole
//! install. Each test runs the real script the way the line does, through a pipe, against a package in a folder of the
//! machine whose `kioku` is a stub that writes down how it was called. Nothing is downloaded from the network.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fmt::Write as _;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The `kioku` of the package: it writes its words, its folder and whether its input holds a line, says what `setup`
/// says first, and ends with the status the test asks for.
const STUB: &str = "#!/bin/sh
{
    echo \"words: $*\"
    echo \"folder: $(pwd)\"
    if read -r line; then echo \"input: $line\"; else echo 'input: closed'; fi
} > \"$KIOKU_TEST_LOG\"
echo 'Kioku is set up.'
exit \"${KIOKU_TEST_STATUS:-0}\"
";

fn script(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(name)
}

/// The name of the package that `install.sh` picks on the machine of the test.
fn package() -> &'static str {
    if cfg!(target_os = "macos") {
        "kioku-macos-universal.tar.gz"
    } else if cfg!(target_arch = "aarch64") {
        "kioku-linux-aarch64.tar.gz"
    } else {
        "kioku-linux-x86_64.tar.gz"
    }
}

fn program(path: &Path, content: &str) -> TestResult {
    std::fs::write(path, content)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// A folder that holds the package, with the stub inside, and its `checksums.txt`.
fn release(root: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let (inside, folder) = (root.join("inside"), root.join("release"));
    std::fs::create_dir_all(&inside)?;
    std::fs::create_dir_all(&folder)?;
    program(&inside.join("kioku"), STUB)?;
    program(&inside.join("kioku-mcp"), "#!/bin/sh\nexit 0\n")?;
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(folder.join(package()))
        .arg("-C")
        .arg(&inside)
        .args(["kioku", "kioku-mcp"])
        .status()?;
    assert!(packed.success(), "tar");
    let mut sum = String::new();
    for byte in Sha256::digest(std::fs::read(folder.join(package()))?) {
        write!(sum, "{byte:02x}")?;
    }
    std::fs::write(
        folder.join("checksums.txt"),
        format!("{sum}  {}\n", package()),
    )?;
    Ok(folder)
}

/// What a run of the line left: its status, what it said, and what the stub wrote down, when it ran.
struct Ran {
    code: Option<i32>,
    said: String,
    log: Option<String>,
    bin: PathBuf,
    home: PathBuf,
}

/// Runs `install.sh` through a pipe, as `curl ... | sh` does, with the variables of `vars`.
fn run(sandbox: &Sandbox, vars: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
    let root = sandbox.root();
    let (bin, home, log) = (root.join("bin"), sandbox.user_home(), root.join("log"));
    let folder = release(root)?;
    let mut child = Command::new("sh")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", &home)
        .env("TMPDIR", root)
        .env("KIOKU_DOWNLOAD_URL", format!("file://{}", folder.display()))
        .env("KIOKU_INSTALL_DIR", &bin)
        .env("KIOKU_TEST_LOG", &log)
        .envs(vars.iter().copied())
        .current_dir(sandbox.outside())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let text = std::fs::read(script("install.sh"))?;
    child.stdin.take().ok_or("no input")?.write_all(&text)?;
    let out = child.wait_with_output()?;
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(Ran {
        code: out.status.code(),
        said,
        log: std::fs::read_to_string(&log).ok(),
        bin,
        home,
    })
}

// one line puts both programs and runs `kioku setup` from the home folder, with its input closed, so that it cannot take
// the rest of the script that comes through the pipe; what setup says comes after what the installer says.
#[test]
fn the_line_puts_the_programs_and_sets_kioku_up() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ran = run(&sandbox, &[])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(ran.bin.join("kioku").is_file() && ran.bin.join("kioku-mcp").is_file());
    let log = ran.log.ok_or("setup did not run")?;
    let expected = format!(
        "words: setup\nfolder: {}\ninput: closed\n",
        ran.home.display()
    );
    assert_eq!(log, expected, "{}", ran.said);
    let installed = ran.said.find("installed kioku and kioku-mcp in");
    let set_up = ran.said.find("\nKioku is set up.\n");
    assert!(installed.is_some() && installed < set_up, "{}", ran.said);
    Ok(())
}

// when the folder of the programs is not in PATH, the last line says so and gives the full path to write.
#[test]
fn a_folder_out_of_path_is_said_after_the_text_of_setup() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ran = run(&sandbox, &[])?;
    let last = ran.said.trim_end().lines().last().unwrap_or_default();
    let expected = format!(
        "kioku install: {bin} is not in PATH; add it there, or write {bin}/kioku where the text says kioku",
        bin = ran.bin.display()
    );
    assert_eq!(last, expected, "{}", ran.said);
    Ok(())
}

// the line ends with the status of setup: a tool that was left as it was is not hidden behind a 0.
#[test]
fn the_status_of_setup_is_the_status_of_the_line() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ran = run(&sandbox, &[("KIOKU_TEST_STATUS", "1")])?;
    assert_eq!(ran.code, Some(1), "{}", ran.said);
    assert!(ran.bin.join("kioku").is_file(), "{}", ran.said);
    Ok(())
}

// with KIOKU_NO_SETUP the line only puts the programs, and its last line gives the command that sets Kioku up.
#[test]
fn with_no_setup_the_line_only_puts_the_programs() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ran = run(&sandbox, &[("KIOKU_NO_SETUP", "1")])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(
        ran.bin.join("kioku").is_file() && ran.log.is_none(),
        "{}",
        ran.said
    );
    let last = ran.said.trim_end().lines().last().unwrap_or_default();
    let expected = format!(
        "kioku install: next, to put Kioku in your AI tools: {}/kioku setup",
        ran.bin.display()
    );
    assert_eq!(last, expected, "{}", ran.said);
    Ok(())
}

// the installer of Windows cannot run here: this only holds that it runs setup, from the folder of the user, takes its
// status and knows KIOKU_NO_SETUP, as `install.sh` does.
#[test]
fn the_installer_of_windows_runs_setup_too() -> TestResult {
    let text = std::fs::read_to_string(script("install.ps1"))?;
    for piece in [
        "& $kioku setup",
        "Push-Location -LiteralPath $userFolder",
        "$LASTEXITCODE",
        "$env:KIOKU_NO_SETUP",
    ] {
        assert!(text.contains(piece), "install.ps1 has no {piece}");
    }
    Ok(())
}
