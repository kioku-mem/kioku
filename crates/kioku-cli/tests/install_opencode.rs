//! `kioku admin install` probes `opencode --version` when the `opencode` program is present: 1.1.50+ gets `mcp.kioku`
//! and `plugins/kioku.js`, older 1.x (below 1.1.50) gets `mcp.kioku` and rules without a plugin, 2.x gets
//! `mcp.servers.kioku` and `plugins/kioku/index.js`, and an unreadable or unsupported version is refused before anything
//! is written.
#![cfg(unix)]

#[path = "support/harness.rs"]
mod harness;
#[path = "support/hookup.rs"]
mod hookup;
#[path = "support/machine.rs"]
mod machine;

use harness::TestResult;
use machine::{Machine, put};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn fake_opencode(dir: &Path, body: &str) -> TestResult {
    let path = dir.join("opencode");
    put(&path, body.as_bytes())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

// `kioku admin install` on OpenCode 1.1.50+ previews and writes `mcp.kioku`, `kioku-rules.md`, and `plugins/kioku.js`,
// and `kioku admin uninstall --yes` removes them cleanly.
#[test]
fn admin_install_writes_v1_shape_for_opencode_1x() -> TestResult {
    for version in ["1.19.6", "1.1.50"] {
        let machine = Machine::new(&["opencode"])?;
        fake_opencode(
            &machine.bin,
            &format!(
                "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '{version}'; exit 0; }}\necho started > \"$HOME/started\"\n"
            ),
        )?;
        let preview = machine.install(&["--agent", "bo"])?;
        assert_eq!(preview.code, 0, "{version}: {preview:?}");
        assert!(
            preview.stdout.contains("plugins/kioku.js | would create"),
            "{version}: {preview:?}"
        );
        assert!(
            !preview.stdout.contains("plugins/kioku/index.js"),
            "{version}: {preview:?}"
        );
        assert!(!machine.user().join("started").exists(), "{version}");

        let write = machine.install(&["--agent", "bo", "--yes"])?;
        assert_eq!(write.code, 0, "{version}: {write:?}");
        let dir = machine.user().join(".config/opencode");
        assert!(dir.join("plugins/kioku.js").is_file(), "{version}");
        assert!(!dir.join("plugins/kioku").exists(), "{version}");
        let plugin = std::fs::read_to_string(dir.join("plugins/kioku.js"))?;
        assert!(plugin.contains("export const KiokuPlugin"), "{version}");
        for hook in [
            "\"experimental.session.compacting\"",
            "\"tool.execute.after\"",
            "\"shell.env\"",
        ] {
            assert!(plugin.contains(hook), "{version}: {hook}");
        }
        let config = read_json(&dir.join("opencode.json"))?;
        assert!(
            config.pointer("/mcp/kioku/command").is_some(),
            "{version}: {config}"
        );
        assert!(
            config.pointer("/mcp/servers").is_none(),
            "{version}: {config}"
        );

        let uninstall = machine.uninstall(&["--yes"])?;
        assert_eq!(uninstall.code, 0, "{version}: {uninstall:?}");
        assert!(!dir.join("plugins/kioku.js").exists(), "{version}");
        assert!(!dir.join("opencode.json").exists(), "{version}");
        assert!(!dir.join("kioku-rules.md").exists(), "{version}");
    }
    Ok(())
}

// `kioku admin install` on OpenCode 1.x before 1.1.50 writes `mcp.kioku` and `kioku-rules.md` without a plugin, and
// `kioku admin uninstall --yes` removes them cleanly.
#[test]
fn admin_install_skips_plugin_for_opencode_before_1_1_50() -> TestResult {
    for version in ["1.1.4", "1.1.49"] {
        let machine = Machine::new(&["opencode"])?;
        fake_opencode(
            &machine.bin,
            &format!(
                "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '{version}'; exit 0; }}\necho started > \"$HOME/started\"\n"
            ),
        )?;
        let preview = machine.install(&["--agent", "bo"])?;
        assert_eq!(preview.code, 0, "{version}: {preview:?}");
        assert!(
            !preview.stdout.contains("plugins/"),
            "{version}: {preview:?}"
        );
        assert!(
            preview.stdout.contains("opencode.json | would create"),
            "{version}: {preview:?}"
        );

        let write = machine.install(&["--agent", "bo", "--yes"])?;
        assert_eq!(write.code, 0, "{version}: {write:?}");
        let dir = machine.user().join(".config/opencode");
        assert!(!dir.join("plugins").exists(), "{version}");
        assert!(dir.join("kioku-rules.md").is_file(), "{version}");
        let config = read_json(&dir.join("opencode.json"))?;
        assert!(
            config.pointer("/mcp/kioku/command").is_some(),
            "{version}: {config}"
        );
        assert!(
            config.pointer("/mcp/servers").is_none(),
            "{version}: {config}"
        );

        let uninstall = machine.uninstall(&["--yes"])?;
        assert_eq!(uninstall.code, 0, "{version}: {uninstall:?}");
        assert!(!dir.join("opencode.json").exists(), "{version}");
        assert!(!dir.join("kioku-rules.md").exists(), "{version}");
    }
    Ok(())
}

// `kioku admin install` refuses without writing anything when `opencode --version` fails, prints unreadable output,
// or answers a major version outside 1.x and 2.x.
#[test]
fn admin_install_refuses_unknown_or_unsupported_opencode_without_writing() -> TestResult {
    let cases = [
        (
            "fails",
            "#!/bin/sh\nexit 1\n",
            "cannot be written because the version of OpenCode could not be read",
        ),
        (
            "garbage",
            "#!/bin/sh\necho 'not-a-version'\n",
            "cannot be written because the version of OpenCode could not be read",
        ),
        (
            "v0",
            "#!/bin/sh\necho '0.15.0'\n",
            "cannot be written because this version of OpenCode is not supported",
        ),
        (
            "v3",
            "#!/bin/sh\necho 'opencode v3.0.0'\n",
            "cannot be written because this version of OpenCode is not supported",
        ),
    ];
    for (label, script, expected) in cases {
        let machine = Machine::new(&["agy", "opencode"])?;
        fake_opencode(&machine.bin, script)?;
        for extra in [vec!["--agent", "bo"], vec!["--agent", "bo", "--yes"]] {
            let out = machine.install(&extra)?;
            assert_eq!(out.code, 1, "{label} {extra:?}: {out:?}");
            assert!(out.stderr.contains(expected), "{label} {extra:?}: {out:?}");
            assert!(
                !machine.user().join(".config/opencode").exists(),
                "{label} {extra:?}: must not create OpenCode settings"
            );
            assert!(
                !machine.user().join(".gemini").exists(),
                "{label} {extra:?}: refusal must leave every tool untouched"
            );
        }
    }
    Ok(())
}
