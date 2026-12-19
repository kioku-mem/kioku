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

/// A folder that holds `pkg`, with the stub inside, and its `checksums.txt`.
fn release_in(root: &Path, folder: &Path, pkg: &str) -> Result<PathBuf, Box<dyn Error>> {
    let inside = root.join("inside");
    std::fs::create_dir_all(&inside)?;
    std::fs::create_dir_all(folder)?;
    program(&inside.join("kioku"), STUB)?;
    program(&inside.join("kioku-mcp"), "#!/bin/sh\nexit 0\n")?;
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(folder.join(pkg))
        .arg("-C")
        .arg(&inside)
        .args(["kioku", "kioku-mcp"])
        .status()?;
    assert!(packed.success(), "tar");
    let mut sum = String::new();
    for byte in Sha256::digest(std::fs::read(folder.join(pkg))?) {
        write!(sum, "{byte:02x}")?;
    }
    std::fs::write(folder.join("checksums.txt"), format!("{sum}  {pkg}\n"))?;
    Ok(folder.to_path_buf())
}

/// A folder that holds the package, with the stub inside, and its `checksums.txt`.
fn release(root: &Path) -> Result<PathBuf, Box<dyn Error>> {
    release_in(root, &root.join("release"), package())
}

/// What a run of the line left: its status, what it said, and what the stub wrote down, when it ran.
struct Ran {
    code: Option<i32>,
    said: String,
    log: Option<String>,
    bin: PathBuf,
    home: PathBuf,
}

/// Runs `install.sh` through a pipe, as `curl ... | sh` does, with the variables of `vars`. SHELL is empty unless `vars`
/// names one, so that no profile is written: a bash that runs as `sh` fills an unset SHELL in from the user's account.
fn run(sandbox: &Sandbox, vars: &[(&str, &str)]) -> Result<Ran, Box<dyn Error>> {
    run_without(sandbox, vars, &[])
}

/// Runs the line as `run` does, with the variables named in `unset` taken out of its environment.
fn run_without(
    sandbox: &Sandbox,
    vars: &[(&str, &str)],
    unset: &[&str],
) -> Result<Ran, Box<dyn Error>> {
    let root = sandbox.root();
    let (bin, home, log) = (root.join("bin"), sandbox.user_home(), root.join("log"));
    let folder = release(root)?;
    let mut command = Command::new("sh");
    command
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("SHELL", "")
        .env("HOME", &home)
        .env("TMPDIR", root)
        .env("KIOKU_DOWNLOAD_URL", format!("file://{}", folder.display()))
        .env("KIOKU_INSTALL_DIR", &bin)
        .env("KIOKU_TEST_LOG", &log)
        .envs(vars.iter().copied());
    for name in unset {
        command.env_remove(name);
    }
    let mut child = command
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

/// The profile that `install.sh` writes for a shell, under the home folder `home`.
fn profile(home: &Path, shell: &str) -> PathBuf {
    match shell {
        "zsh" => home.join(".zshrc"),
        "fish" => home.join(".config/fish/conf.d/kioku.fish"),
        _ if cfg!(target_os = "macos") => home.join(".bash_profile"),
        _ => home.join(".bashrc"),
    }
}

/// The last line that the line says.
fn last(ran: &Ran) -> &str {
    ran.said.trim_end().lines().last().unwrap_or_default()
}

// when the folder of the programs is not in PATH, the profile of the shell gets one line between the marks of Kioku that
// puts it there, once: a second run finds the marks and writes nothing. The last line says to open a new terminal.
#[test]
fn the_profile_of_the_shell_puts_the_folder_in_path_once() -> TestResult {
    for (shell, line) in [
        ("zsh", "export PATH=\"$HOME/.local/bin:$PATH\""),
        ("bash", "export PATH=\"$HOME/.local/bin:$PATH\""),
        ("fish", "set -gx PATH \"$HOME/.local/bin\" $PATH"),
    ] {
        let sandbox = Sandbox::new()?;
        let bin = sandbox.user_home().join(".local/bin");
        let (login, folder) = (format!("/bin/{shell}"), bin.to_string_lossy().into_owned());
        let vars = [("SHELL", login.as_str()), ("KIOKU_INSTALL_DIR", &folder)];
        let first = run(&sandbox, &vars)?;
        let second = run(&sandbox, &vars)?;
        let written = profile(&first.home, shell);
        let block = format!("\n# kioku-managed begin\n{line}\n# kioku-managed end\n");
        assert_eq!(
            std::fs::read_to_string(&written).ok(),
            Some(block),
            "{shell}: {}",
            second.said
        );
        for (ran, word) in [(&first, "now"), (&second, "already")] {
            let said = format!("{} {word} puts {folder} in PATH", written.display());
            assert!(ran.said.contains(&said), "{shell}: {}", ran.said);
            let expected = format!(
                "kioku install: open a new terminal and kioku works there; in this one, write {folder}/kioku where the text says kioku"
            );
            assert_eq!(last(ran), expected, "{shell}");
        }
        if shell != "fish" {
            let read = Command::new("/bin/sh")
                .args(["-c", ". \"$1\"; printf %s \"$PATH\"", "sh"])
                .arg(&written)
                .env("HOME", &first.home)
                .env("PATH", "/usr/bin")
                .output()?;
            assert_eq!(
                String::from_utf8_lossy(&read.stdout),
                format!("{folder}:/usr/bin"),
                "{shell}"
            );
        }
    }
    Ok(())
}

// the profile is left as it was, and the last line is the one of a folder out of PATH, when KIOKU_NO_PATH is set, when
// the shell is not one the installer knows, and when the profile is not a plain file that can be written.
#[test]
fn the_profile_is_left_as_it_was_when_it_is_not_for_kioku_to_write() -> TestResult {
    for case in ["KIOKU_NO_PATH", "tcsh", "a folder", "read-only"] {
        let sandbox = Sandbox::new()?;
        let zshrc = sandbox.user_home().join(".zshrc");
        let mut vars = vec![("SHELL", "/bin/zsh")];
        match case {
            "KIOKU_NO_PATH" => vars.push(("KIOKU_NO_PATH", "1")),
            "tcsh" => vars = vec![("SHELL", "/bin/tcsh")],
            "a folder" => std::fs::create_dir(&zshrc)?,
            _ => {
                std::fs::write(&zshrc, "# mine\n")?;
                std::fs::set_permissions(&zshrc, std::fs::Permissions::from_mode(0o444))?;
            }
        }
        let ran = run(&sandbox, &vars)?;
        let kept = (case == "read-only").then(|| "# mine\n".to_owned());
        assert_eq!(
            std::fs::read_to_string(&zshrc).ok(),
            kept,
            "{case}: {}",
            ran.said
        );
        let expected = format!(
            "kioku install: {bin} is not in PATH; add it there, or write {bin}/kioku where the text says kioku",
            bin = ran.bin.display()
        );
        assert_eq!(last(&ran), expected, "{case}");
    }
    Ok(())
}

// a profile whose marks of Kioku put another folder in PATH is left as it was, and says so: a new terminal would find
// the other folder, so the last line is the one of a folder out of PATH.
#[test]
fn marks_for_another_folder_leave_the_new_one_out_of_path() -> TestResult {
    let sandbox = Sandbox::new()?;
    let home = sandbox.user_home();
    let (before, after) = (home.join(".local/bin"), home.join("other/bin"));
    for bin in [&before, &after] {
        let folder = bin.to_string_lossy().into_owned();
        let ran = run(
            &sandbox,
            &[("SHELL", "/bin/zsh"), ("KIOKU_INSTALL_DIR", &folder)],
        )?;
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        if bin == &after {
            let zshrc = home.join(".zshrc");
            let block = "\n# kioku-managed begin\nexport PATH=\"$HOME/.local/bin:$PATH\"\n# kioku-managed end\n";
            assert_eq!(std::fs::read_to_string(&zshrc)?, block);
            let said = format!(
                "{} has the lines of Kioku for another folder, and they are left as they are",
                zshrc.display()
            );
            assert!(ran.said.contains(&said), "{}", ran.said);
            let expected = format!(
                "kioku install: {folder} is not in PATH; add it there, or write {folder}/kioku where the text says kioku"
            );
            assert_eq!(last(&ran), expected);
        }
    }
    Ok(())
}

// without HOME there is no profile to write: the line still ends with the status of setup and the last line is the one
// of a folder out of PATH.
#[test]
fn without_home_the_line_says_the_folder_is_out_of_path() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ran = run_without(&sandbox, &[("SHELL", "/bin/zsh")], &["HOME"])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(ran.log.is_some(), "{}", ran.said);
    let expected = format!(
        "kioku install: {bin} is not in PATH; add it there, or write {bin}/kioku where the text says kioku",
        bin = ran.bin.display()
    );
    assert_eq!(last(&ran), expected, "{}", ran.said);
    Ok(())
}

// with the folder of the programs already in PATH, no profile is touched and nothing is said about PATH.
#[test]
fn a_folder_in_path_leaves_the_profile_alone() -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = sandbox.root().join("bin");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let ran = run(&sandbox, &[("SHELL", "/bin/zsh"), ("PATH", &path)])?;
    assert!(!ran.home.join(".zshrc").exists(), "{}", ran.said);
    assert!(!ran.said.contains("PATH"), "{}", ran.said);
    assert_eq!(last(&ran), "Kioku is set up.");
    Ok(())
}

// a relative KIOKU_INSTALL_DIR is made absolute before setup runs and before it is written to the shell profile.
#[test]
fn a_relative_install_dir_runs_setup_and_writes_an_absolute_path() -> TestResult {
    let sandbox = Sandbox::new()?;
    let ran = run(
        &sandbox,
        &[("SHELL", "/bin/bash"), ("KIOKU_INSTALL_DIR", "./mybin")],
    )?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    let expected_bin = sandbox.outside().join("mybin");
    assert!(expected_bin.join("kioku").is_file(), "{}", ran.said);
    assert!(ran.log.is_some(), "setup did not run: {}", ran.said);
    let bash_profile = std::fs::read_to_string(profile(&ran.home, "bash"))?;
    let line = format!("export PATH=\"{}:$PATH\"", expected_bin.display());
    assert!(bash_profile.contains(&line), "{bash_profile}");
    assert!(!bash_profile.contains("./mybin"), "{bash_profile}");
    Ok(())
}

// a trailing slash in KIOKU_INSTALL_DIR or HOME is stripped so PATH matching and messages stay clean.
#[test]
fn a_trailing_slash_in_install_dir_or_home_is_stripped() -> TestResult {
    let sandbox = Sandbox::new()?;
    let bin = sandbox.root().join("bin");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let with_slash = format!("{}/", bin.display());
    let ran = run(
        &sandbox,
        &[
            ("SHELL", "/bin/bash"),
            ("PATH", &path),
            ("KIOKU_INSTALL_DIR", &with_slash),
        ],
    )?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(!profile(&ran.home, "bash").exists(), "{}", ran.said);
    assert!(!ran.said.contains("PATH"), "{}", ran.said);
    assert!(!ran.said.contains("/bin//"), "{}", ran.said);

    let sandbox2 = Sandbox::new()?;
    let home_slash = format!("{}/", sandbox2.user_home().display());
    let ran2 = run_without(
        &sandbox2,
        &[
            ("SHELL", "/bin/bash"),
            ("HOME", &home_slash),
            ("KIOKU_NO_SETUP", "1"),
        ],
        &["KIOKU_INSTALL_DIR"],
    )?;
    assert_eq!(ran2.code, Some(0), "{}", ran2.said);
    assert!(!ran2.said.contains("//.local/bin"), "{}", ran2.said);
    assert!(!ran2.said.contains("//.bash"), "{}", ran2.said);
    let bash_profile = std::fs::read_to_string(profile(&ran2.home, "bash"))?;
    assert!(
        bash_profile.contains("export PATH=\"$HOME/.local/bin:$PATH\""),
        "{bash_profile}"
    );
    Ok(())
}

// another kioku earlier in PATH is reported and the next command uses the full path of the newly installed program.
#[test]
fn an_earlier_kioku_in_path_gets_a_warning() -> TestResult {
    let sandbox = Sandbox::new()?;
    let old = sandbox.root().join("oldbin");
    std::fs::create_dir_all(&old)?;
    let old_kioku = old.join("kioku");
    program(&old_kioku, "#!/bin/sh\necho old\n")?;
    let bin = sandbox.root().join("bin");
    let path = format!(
        "{}:{}:{}",
        old.display(),
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let ran = run(&sandbox, &[("PATH", &path), ("KIOKU_NO_SETUP", "1")])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(
        ran.said.contains(&old_kioku.display().to_string()),
        "{}",
        ran.said
    );
    let expected = format!(
        "kioku install: next, to put Kioku in your AI tools: {}/kioku setup",
        bin.display()
    );
    assert_eq!(last(&ran), expected, "{}", ran.said);
    Ok(())
}

// a newline in KIOKU_INSTALL_DIR is rejected by put_in_path so the shell profile is never split across lines.
#[test]
fn a_newline_in_install_dir_is_not_written_to_the_profile() -> TestResult {
    let sandbox = Sandbox::new()?;
    let weird = format!("{}/dir\nevil", sandbox.user_home().display());
    let ran = run(
        &sandbox,
        &[
            ("SHELL", "/bin/bash"),
            ("KIOKU_INSTALL_DIR", &weird),
            ("KIOKU_NO_SETUP", "1"),
        ],
    )?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(!profile(&ran.home, "bash").exists(), "{}", ran.said);
    assert!(ran.said.contains("is not in PATH"), "{}", ran.said);
    Ok(())
}

// when the shell profile is a symlink, install.sh writes through the link and names the file it leads to.
#[test]
fn a_linked_profile_is_written_through_and_its_target_is_named() -> TestResult {
    let sandbox = Sandbox::new()?;
    let real = sandbox.root().join("dotfiles/bashrc");
    std::fs::create_dir_all(real.parent().ok_or("no parent")?)?;
    std::fs::write(&real, "# mine\n")?;
    let link = profile(&sandbox.user_home(), "bash");
    std::os::unix::fs::symlink(&real, &link)?;
    let ran = run(&sandbox, &[("SHELL", "/bin/bash"), ("KIOKU_NO_SETUP", "1")])?;
    assert_eq!(ran.code, Some(0), "{}", ran.said);
    assert!(std::fs::symlink_metadata(&link)?.is_symlink());
    let written = std::fs::read_to_string(&real)?;
    assert!(written.starts_with("# mine\n"), "{written}");
    assert!(written.contains("export PATH=\""), "{written}");
    let resolved = std::fs::canonicalize(&real)?;
    let expected = format!(
        "kioku install: {} is a link to {}",
        link.display(),
        resolved.display()
    );
    assert!(
        ran.said.lines().any(|line| line == expected),
        "expected {expected:?} in:\n{}",
        ran.said
    );
    Ok(())
}

// on macOS (arm64 and x86_64), install.sh downloads kioku-macos-universal.tar.gz, verifies its SHA-256 sum, runs
// setup, and writes PATH to ~/.bash_profile (or existing ~/.bash_login or ~/.profile) when bash is the login shell.
#[test]
fn on_macos_install_sh_downloads_universal_package_and_writes_login_profiles() -> TestResult {
    for (machine, existing, expected_profile) in [
        ("arm64", None, ".bash_profile"),
        ("x86_64", Some(".bash_login"), ".bash_login"),
        ("arm64", Some(".profile"), ".profile"),
    ] {
        let sandbox = Sandbox::new()?;
        let root = sandbox.root();
        let folder = release_in(
            root,
            &root.join("macos-release"),
            "kioku-macos-universal.tar.gz",
        )?;
        let fakebin = root.join("fakebin");
        std::fs::create_dir_all(&fakebin)?;
        program(
            &fakebin.join("uname"),
            &format!(
                "#!/bin/sh\ncase \"${{1:-}}\" in\n  -s) echo Darwin ;;\n  -m) echo {machine} ;;\n  *) echo Darwin ;;\nesac\n"
            ),
        )?;
        if let Some(name) = existing {
            std::fs::write(sandbox.user_home().join(name), "# existing\n")?;
        }
        let path = format!(
            "{}:{}",
            fakebin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let url = format!("file://{}", folder.display());
        let ran = run(
            &sandbox,
            &[
                ("PATH", &path),
                ("SHELL", "/bin/bash"),
                ("KIOKU_DOWNLOAD_URL", &url),
            ],
        )?;
        assert_eq!(
            ran.code,
            Some(0),
            "{machine}/{expected_profile}: {}",
            ran.said
        );
        assert!(
            ran.said
                .contains("downloading kioku-macos-universal.tar.gz"),
            "{}",
            ran.said
        );
        assert!(ran.bin.join("kioku").is_file() && ran.bin.join("kioku-mcp").is_file());
        assert!(ran.log.is_some(), "setup did not run: {}", ran.said);
        let written = std::fs::read_to_string(ran.home.join(expected_profile))?;
        assert!(written.contains("# kioku-managed begin"), "{written}");
        if existing.is_some() {
            assert!(!ran.home.join(".bash_profile").exists());
        }
    }
    Ok(())
}

// on systems without a release package, install.sh stops before downloading anything and names the supported systems.
#[test]
fn on_unsupported_system_install_sh_stops_before_downloading_anything() -> TestResult {
    let sandbox = Sandbox::new()?;
    let fakebin = sandbox.root().join("fakebin");
    std::fs::create_dir_all(&fakebin)?;
    let tried = sandbox.root().join("download-tried");
    program(
        &fakebin.join("uname"),
        "#!/bin/sh\ncase \"${1:-}\" in\n  -s) echo FreeBSD ;;\n  -m) echo amd64 ;;\n  *) echo FreeBSD ;;\nesac\n",
    )?;
    for downloader in ["curl", "wget"] {
        program(
            &fakebin.join(downloader),
            "#!/bin/sh\necho tried > \"$KIOKU_DOWNLOAD_TRIED\"\nexit 99\n",
        )?;
    }
    let path = format!(
        "{}:{}",
        fakebin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let tried_str = tried.to_string_lossy().into_owned();
    let ran = run(
        &sandbox,
        &[("PATH", &path), ("KIOKU_DOWNLOAD_TRIED", &tried_str)],
    )?;
    assert_eq!(ran.code, Some(1), "{}", ran.said);
    assert_eq!(
        ran.said.trim(),
        "kioku install: there is no package for FreeBSD on amd64: this release ships packages for Linux (x86_64, aarch64) and macOS (arm64, x86_64)"
    );
    assert!(!tried.exists(), "downloader ran: {}", ran.said);
    assert!(!ran.bin.join("kioku").exists(), "{}", ran.said);
    assert!(ran.log.is_none(), "{}", ran.said);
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

// nor can this run here: it only holds that the installer of Windows puts its folder in the Path of the user, as the
// registry keeps it, unless KIOKU_NO_PATH is set, tells the open programs, and says to open a new terminal.
#[test]
fn the_installer_of_windows_puts_its_folder_in_the_path_of_the_user() -> TestResult {
    let text = std::fs::read_to_string(script("install.ps1"))?;
    for piece in [
        "$env:KIOKU_NO_PATH",
        "CurrentUser.OpenSubKey('Environment', $true)",
        "'DoNotExpandEnvironmentNames'",
        "SetEnvironmentVariable($signal, $null, 'User')",
        "open a new terminal and kioku works there; in this one, $Way",
    ] {
        assert!(text.contains(piece), "install.ps1 has no {piece}");
    }
    Ok(())
}
