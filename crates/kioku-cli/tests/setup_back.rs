//! `kioku setup --list` says where the memory is and each setting that Kioku changed, with its copy, or before anything is
//! set up the plan of what it would change; `kioku setup --undo` takes Kioku out of every tool and says it in plain words.
//! Each test starts the executable from outside, with a throwaway home folder and stub programs.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;
#[path = "support/setup.rs"]
mod setup;

use harness::TestResult;
use machine::{SETTINGS, put};
use setup::{Computer, USER};

const UNDONE: &str = "Kioku is taken out of your tools.

Claude Code: disconnected. Its own memory is on again.
Cursor: disconnected.

Your memory is kept, with everything it saved, and so are the copies of your settings.
kioku setup --list says where they are, if you want to delete them by hand.
";

const NOT_SET_UP: &str = "Kioku is not set up in any tool. Nothing changed.\n";

const LEFT: &str = "Kioku is taken out of your tools.

Claude Code: disconnected. Its own memory is on again.
Cursor: disconnected, except one setting you changed by hand; it was left as it is. kioku setup --list says which.

Your memory is kept, with everything it saved, and so are the copies of your settings.
kioku setup --list says where they are, if you want to delete them by hand.
";

const NOT_REMOVED: &str = "Kioku is taken out of your tools.

Claude Code: disconnected. Its own memory is on again.

Claude Code did not take out its Kioku server. To take it out: claude mcp remove kioku --scope user

Your memory is kept, with everything it saved, and so are the copies of your settings.
kioku setup --list says where they are, if you want to delete them by hand.
";

/// A `claude` that ends well, and that fails when it is asked to take a server out.
const KEEPS_SERVER: &str =
    "#!/bin/sh\n[ \"$2\" = remove ] && { echo 'no server named kioku' >&2; exit 1; }\nexit 0\n";

// the undo takes out what setup put, gives back the own memory of Claude Code and keeps the memory; said again, nothing.
#[test]
fn undo_takes_kioku_out_of_every_tool() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    put(&computer.user().join(SETTINGS), b"{\"theme\": \"dark\"}\n")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let out = computer.run(&["setup", "--undo"])?;
    assert_eq!((out.code, out.stdout.as_str()), (0, UNDONE), "{out:?}");
    let settings = std::fs::read_to_string(computer.user().join(SETTINGS))?;
    assert_eq!(settings, "{\"theme\": \"dark\"}\n");
    assert!(!computer.user().join(".cursor/mcp.json").exists());
    assert!(computer.user().join(".kioku").is_dir());
    let again = computer.run(&["setup", "--undo"])?;
    assert_eq!(
        (again.code, again.stdout.as_str()),
        (0, NOT_SET_UP),
        "{again:?}"
    );
    assert!(!computer.started());
    Ok(())
}

// the settings of Claude Code are a link to a file kept in another folder, and the file already has a hook of the user:
// setup writes where the link leads, and the undo gives that file back byte for byte with the link still in its place.
#[test]
fn undo_gives_back_a_linked_file_that_had_a_hook_of_the_user() -> TestResult {
    const MINE: &[u8] =
        b"{\n\t\"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo done\"}]}]}\n}";
    let computer = Computer::new(&["claude"])?;
    let real = computer.user().join("dotfiles/settings.json");
    let link = computer.user().join(SETTINGS);
    put(&real, MINE)?;
    put(&link, b"")?;
    std::fs::remove_file(&link)?;
    std::os::unix::fs::symlink(&real, &link)?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let written = std::fs::read_to_string(&real)?;
    assert!(written.contains("echo done"), "{written}");
    assert_ne!(written.as_bytes(), MINE);
    let out = computer.run(&["setup", "--undo"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(std::fs::read(&real)?, MINE);
    assert!(std::fs::symlink_metadata(&link)?.is_symlink());
    assert_eq!(std::fs::read_link(&link)?, real);
    Ok(())
}

// a setting of Kioku that was changed by hand stays, its line says so, and the undo ends with status 1.
#[test]
fn undo_leaves_a_setting_changed_by_hand() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let servers = computer.user().join(".cursor/mcp.json");
    let changed = r#"{"mcpServers": {"kioku": {"command": "elsewhere"}}}"#;
    put(&servers, changed.as_bytes())?;
    let out = computer.run(&["setup", "--undo"])?;
    assert_eq!((out.code, out.stdout.as_str()), (1, LEFT), "{out:?}");
    assert_eq!(std::fs::read_to_string(&servers)?, changed);
    let list = computer.run(&["setup", "--list"])?;
    let line = format!(
        "  file {} | key mcpServers.kioku (changed by hand) | created",
        servers.display()
    );
    assert!(list.stdout.lines().any(|said| said == line), "{list:?}");
    Ok(())
}

// when Claude Code does not take its server out, the line gives the command that does it, and the undo ends with status 1.
#[test]
fn undo_says_how_to_take_out_a_server_that_stayed() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    put(&computer.bin.join("claude"), KEEPS_SERVER.as_bytes())?;
    let out = computer.run(&["setup", "--undo"])?;
    assert_eq!((out.code, out.stdout.as_str()), (1, NOT_REMOVED), "{out:?}");
    Ok(())
}

// after setup, the list says where the memory is, how each tool reaches it, and each change with its copy.
#[test]
fn list_names_every_change() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    computer.folder(".cursor")?;
    let settings = computer.user().join(SETTINGS);
    put(&settings, b"{}\n")?;
    assert_eq!(computer.run(&["setup"])?.code, 0);
    let out = computer.run(&["setup", "--list"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let user = computer.user();
    let home = std::fs::canonicalize(&user)?;
    let state = user.join(".config/kioku");
    let lines: Vec<&str> = out.stdout.lines().collect();
    let first = format!(
        "memory | {}/.kioku | owner {USER} | agent assistant",
        home.display()
    );
    assert_eq!(lines.first().copied(), Some(first.as_str()), "{out:?}");
    let claude = if cfg!(any(target_os = "linux", target_os = "macos")) {
        "claude-code | level 2, works on its own"
    } else {
        "claude-code | level 1, works when asked"
    };
    let wanted = [
        format!("state {} | manifest install.json", state.display()),
        format!("copies {}/backups", state.display()),
        claude.to_owned(),
        "cursor | level 1, works when asked".to_owned(),
        format!(
            "  file {}/.cursor/mcp.json | key mcpServers.kioku | created",
            user.display()
        ),
        "  command claude mcp add-json kioku --scope user | ran".to_owned(),
    ];
    for line in &wanted {
        assert!(lines.contains(&line.as_str()), "{line}\n{out:?}");
    }
    let file = format!("  file {} | ", settings.display());
    let found = lines.iter().find(|line| line.starts_with(&file));
    let found = found.ok_or("no line of the settings of Claude Code")?;
    let changes = "key env.KIOKU_AGENT | autoMemoryEnabled false, was not set | copy ";
    assert!(found.contains(changes), "{found}");
    assert_eq!(
        found.contains(" | hooks +7 groups | "),
        cfg!(any(target_os = "linux", target_os = "macos")),
        "{found}"
    );
    Ok(())
}

// before anything is set up, the list is the plan of what setup would change, and it writes nothing.
#[test]
fn list_before_setup_is_the_plan() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    let out = computer.run(&["setup", "--list"])?;
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.starts_with("memory | "), "{out:?}");
    assert!(
        out.stdout
            .ends_with("nothing was changed: kioku setup makes these changes\n"),
        "{out:?}"
    );
    assert!(
        out.stdout
            .contains("claude mcp add-json kioku --scope user | would run"),
        "{out:?}"
    );
    assert!(!computer.user().join(".config/kioku").exists());
    assert!(!computer.user().join(".kioku").exists());
    assert!(!computer.user().join(SETTINGS).exists());
    Ok(())
}

// the three ways of setup are one at a time, and none takes a value.
#[test]
fn setup_takes_one_way_at_a_time() -> TestResult {
    let computer = Computer::new(&[])?;
    for args in [
        &["setup", "--list", "--undo"][..],
        &["setup", "--undo", "3"],
    ] {
        let out = computer.run(args)?;
        assert_eq!(out.code, 2, "{args:?} {out:?}");
        assert!(out.stdout.is_empty());
    }
    Ok(())
}

// before setup, --list reports broken, conflicting or read-only settings with their cause and never calls them unchanged.
#[test]
fn list_before_setup_reports_problems_instead_of_unchanged() -> TestResult {
    let computer = Computer::new(&["opencode", "codex"])?;
    let user = computer.user();
    put(&user.join(".cursor/mcp.json"), b"{broken json")?;
    put(&user.join(".config/opencode/opencode.json"), b"{}\n")?;
    put(&user.join(".config/opencode/opencode.jsonc"), b"{}\n")?;
    put(
        &user.join(".codex/config.toml"),
        b"[mcp_servers.kioku]\ncommand = \"old\"\n",
    )?;
    let out = computer.run(&["setup", "--list"])?;
    assert_eq!(out.code, 0, "{out:?}");
    for bad in [
        ".cursor/mcp.json",
        ".config/opencode/opencode.json",
        ".codex/config.toml",
    ] {
        let path = user.join(bad);
        let prefix = format!("file {} | ", path.display());
        let line = out
            .stdout
            .lines()
            .find(|line| line.starts_with(&prefix))
            .ok_or_else(|| format!("missing line for {bad}: {}", out.stdout))?;
        assert!(!line.contains("| unchanged"), "{line}");
        assert!(
            line.contains("| skipped | ") || line.contains("| refused | "),
            "{line}"
        );
    }
    assert!(
        out.stdout
            .contains("plan | update 0 | create 5 | unchanged 0 | run 0 | skipped 3"),
        "{out:?}"
    );
    Ok(())
}

// after admin install configured another house, setup --list reports the owner of that house, not the system user.
#[test]
fn list_reports_the_owner_of_the_manifest_house() -> TestResult {
    let computer = Computer::new(&["claude"])?;
    let house = computer.sandbox.house();
    let house_text = house.display().to_string();
    let install = computer
        .call(&[
            "admin",
            "install",
            "--home",
            &house_text,
            "--owner",
            "pat",
            "--agent",
            "bo",
            "--yes",
        ])
        .run()?;
    assert_eq!(install.code, 0, "{install:?}");
    let out = computer.run(&["setup", "--list"])?;
    assert_eq!(out.code, 0, "{out:?}");
    let first = out.stdout.lines().next().unwrap_or_default();
    assert!(first.contains("owner pat | agent bo"), "{first}");
    assert!(!first.contains(&format!("owner {USER}")), "{first}");

    std::fs::remove_dir_all(house.join(".kioku"))?;
    let missing = computer.run(&["setup", "--list"])?;
    assert_eq!(missing.code, 0, "{missing:?}");
    let first_missing = missing.stdout.lines().next().unwrap_or_default();
    assert!(
        first_missing.contains("owner unknown | agent bo"),
        "{first_missing}"
    );
    Ok(())
}
