//! The settings of `OpenCode`: `OpenCode` loads plugins, so the hook is a plugin of one file that runs `kioku hook opencode
//! <moment>` for the opening, after a compact, for the reminder and when a session is deleted. The wait of each run is
//! the `timeout` of the row of its moment.
//!
//! `OpenCode` 1.x reads MCP servers under `mcp.<name>` and loads direct plugin files at `plugins/kioku.js`.
//! `OpenCode` 2.x reads MCP servers under `mcp.servers.<name>` and loads plugin folders at `plugins/kioku/index.js`.

use crate::admin_hookup::{
    Block, NO_MCP_NOTE, Setup, Shown, add_note, ascii_escaped, json_block, timeout,
};
use crate::failure::Failure;
use crate::hook_claude_code::NO_ANSWER;
use crate::install_file::{Body, Target, Want};
use crate::install_other::Watch;
use crate::install_paper;
use crate::install_plan::{Built, Folders, odd, server_line, server_of, strings, target};
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The platform in the words of the command line.
const NAME: &str = "opencode";
/// The text of the V2 plugin, with a mark where each constant goes.
const TEMPLATE: &str = include_str!("hookup_opencode_plugin.js");
/// The text of the V1 plugin, with a mark where each constant goes.
const TEMPLATE_V1: &str = include_str!("hookup_opencode_plugin_v1.js");
/// How long `opencode --version` may take before Kioku stops waiting.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
/// Maximum bytes read from `opencode --version`.
const MAX_VERSION_BYTES: u64 = 1024;

/// Stop cause when `opencode --version` fails, times out, or prints no readable version.
pub(crate) const UNKNOWN_VERSION_STOP: &str =
    "cannot be written because the version of OpenCode could not be read";
/// Stop cause when `opencode --version` answers a major version outside 1.x and 2.x.
pub(crate) const UNSUPPORTED_VERSION_STOP: &str =
    "cannot be written because this version of OpenCode is not supported";

/// First 1.x minor/patch with both `experimental.chat.system.transform` and `shell.env` (checked in the binary).
const V1_PLUGIN_MIN: (u64, u64) = (1, 50);

/// The release line of `OpenCode` that a setting is built for.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum OpenCodeLine {
    /// `OpenCode` 1.x below 1.1.50: `mcp.<name>` and rules only (no `shell.env` hook in the binary).
    V1Early,
    /// `OpenCode` 1.1.50+: `mcp.<name>`, rules, and V1 plugin at `plugins/kioku.js`.
    V1,
    /// `OpenCode` 2.x: `mcp.servers.<name>`, rules, and V2 plugin at `plugins/kioku/index.js`.
    #[default]
    V2,
    /// A readable version outside 1.x and 2.x (such as 0.x or 3.x), whose settings shape Kioku does not know.
    Unsupported,
    /// The version could not be read (the command failed, timed out, or printed unreadable output).
    Unknown,
}

impl OpenCodeLine {
    pub(crate) const fn is_v1(self) -> bool {
        matches!(self, Self::V1Early | Self::V1)
    }
    pub(crate) const fn supports_plugin(self) -> bool {
        matches!(self, Self::V1 | Self::V2)
    }
}

/// Parses the output of `opencode --version` (`1.19.6`, `opencode v2.4.4`, `v2.6.4`, ...).
pub(crate) fn parse_version(output: &str) -> OpenCodeLine {
    parse_parts(output).unwrap_or(OpenCodeLine::Unknown)
}

fn parse_parts(output: &str) -> Option<OpenCodeLine> {
    let token = output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())?
        .split_whitespace()
        .last()?;
    let raw = token.strip_prefix(['v', 'V']).unwrap_or(token);
    let mut parts = raw.split('.');
    let (major, minor) = (
        parts.next()?.parse::<u64>().ok()?,
        parts.next()?.parse::<u64>().ok()?,
    );
    let patch = parts
        .next()
        .map_or(Ok(0), |p| {
            p.split(['-', '+']).next().unwrap_or_default().parse()
        })
        .ok()?;
    Some(match major {
        1 if (minor, patch) >= V1_PLUGIN_MIN => OpenCodeLine::V1,
        1 => OpenCodeLine::V1Early,
        2 => OpenCodeLine::V2,
        _ => OpenCodeLine::Unsupported,
    })
}

/// Runs `program --version` with a short timeout and returns its `OpenCode` release line.
pub(crate) fn probe_version(program: &Path) -> OpenCodeLine {
    let Ok(mut child) = Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return OpenCodeLine::Unknown;
    };
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < PROBE_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                child.kill().ok();
                child.wait().ok();
                return OpenCodeLine::Unknown;
            }
        }
    };
    let mut bytes = Vec::new();
    let read_ok = status.success()
        && child
            .stdout
            .take()
            .is_some_and(|s| s.take(MAX_VERSION_BYTES).read_to_end(&mut bytes).is_ok());
    if !read_ok {
        return OpenCodeLine::Unknown;
    }
    std::str::from_utf8(&bytes).map_or(OpenCodeLine::Unknown, parse_version)
}

/// A text as a literal of JavaScript, which is also one of JSON, in ASCII; `null` for none.
fn literal(text: Option<&str>) -> Result<String, Failure> {
    serde_json::to_string(&text)
        .map(|written| ascii_escaped(&written))
        .map_err(|error| Failure::refused(format!("cannot write the plugin: {error}")))
}

/// The wait of the plugin for a moment, in milliseconds: the `timeout` of the row of the moment.
fn wait(moment: &str) -> Result<String, Failure> {
    Ok(timeout(NAME, moment)?.saturating_mul(1000).to_string())
}

/// The plugin: the executable, the agent, the house (`null` when it is not written), the wait of each moment and the
/// text of the opening that failed, as constants at the top, and the same lines for every house.
pub(crate) fn plugin(setup: &Setup<'_>) -> Result<String, Failure> {
    let template = if setup.opencode.is_v1() {
        TEMPLATE_V1
    } else {
        TEMPLATE
    };
    Ok(template
        .replace("@EXE@", &literal(Some(setup.exe))?)
        .replace("@AGENT@", &literal(Some(setup.agent))?)
        .replace("@HOME@", &literal(setup.home)?)
        .replace("@WAIT@", &wait("session-start")?)
        .replace("@WAIT_COMPACT@", &wait("session-compact")?)
        .replace("@WAIT_END@", &wait("session-end")?)
        .replace("@WAIT_REMINDER@", &wait("reminder")?)
        .replace("@MISSING@", &literal(Some(NO_ANSWER))?))
}

/// What `OpenCode` needs: the block `plugin`, the block `mcp` when the program for assistants is there, and the notes.
pub(crate) fn show(setup: &Setup<'_>) -> Result<Shown, Failure> {
    let plugin_place = if setup.opencode.is_v1() {
        "kioku.js in .opencode/plugins/ of a project or in ~/.config/opencode/plugins/ for every project"
    } else {
        "kioku/index.js, a folder named kioku with this file inside, in .opencode/plugins/ of a project or in ~/.config/opencode/plugins/ for every project"
    };
    let mut shown = Shown {
        blocks: vec![Block {
            name: "plugin",
            place: plugin_place,
            body: plugin(setup)?,
        }],
        notes: vec![
            add_note("the mcp block to the key mcp of opencode.jsonc and keep the plugin in its own folder kioku"),
            "measured with OpenCode 2.4.2: the plugin loads as the folder kioku with index.js, as the single file kioku.js and from the global folder, without Plugin.define".to_owned(),
            "measured with OpenCode 2.4.2: one instance of the plugin runs for each project, and each session receives the drawer of its project".to_owned(),
            "KIOKU_SESSION is set in the terminal of OpenCode only when the hook of its terminal gives the session; this is not measured with OpenCode".to_owned(),
            "not measured with OpenCode: session-compact after a compact, session-end when a session is deleted, and the reminder of work written without Kioku".to_owned(),
        ],
    };
    match setup.mcp {
        None => shown.notes.push(NO_MCP_NOTE.to_owned()),
        Some(command) => {
            let entry = json!({
                "type": "local",
                "command": [command],
                "environment": setup.environment(),
            });
            let value = if setup.opencode.is_v1() {
                json!({ "mcp": { "kioku": entry } })
            } else {
                json!({ "mcp": { "servers": { "kioku": entry } } })
            };
            shown.blocks.push(json_block("mcp", "opencode.jsonc in the root of the project, or ~/.config/opencode/opencode.jsonc for every project", &value)?);
        }
    }
    Ok(shown)
}

/// Chooses the `OpenCode` config file (`opencode.jsonc` when only it exists, otherwise `opencode.json`) and notes if both exist.
fn config_file(dir: &Path) -> (std::path::PathBuf, bool) {
    let (json, jsonc) = (dir.join("opencode.json"), dir.join("opencode.jsonc"));
    let both = json.exists() && jsonc.exists();
    let path = if jsonc.exists() && !json.exists() {
        jsonc
    } else {
        json
    };
    (path, both)
}

/// Builds the installer plan for `OpenCode` according to `setup.opencode`.
pub(crate) fn plan(shown: &Shown, setup: &Setup<'_>, folders: &Folders) -> Result<Built, Failure> {
    let dir = &folders.opencode;
    let (path, both) = config_file(dir);
    if let Some(cause) = match setup.opencode {
        OpenCodeLine::Unknown => Some(UNKNOWN_VERSION_STOP),
        OpenCodeLine::Unsupported => Some(UNSUPPORTED_VERSION_STOP),
        _ => None,
    } {
        let mut file = target(
            path,
            Body::Json(Vec::new()),
            false,
            Vec::new(),
            Watch::Nothing,
        );
        file.stop = Some(cause.to_owned());
        return Ok(Built {
            files: vec![file],
            server: None,
        });
    }
    let is_v1 = setup.opencode.is_v1();
    let mut files: Vec<Target> = Vec::new();
    if setup.hooks && setup.opencode.supports_plugin() {
        let plugin = shown
            .blocks
            .iter()
            .find(|block| block.name == "plugin")
            .ok_or_else(|| odd("plugin"))?;
        let place = if is_v1 {
            dir.join("plugins").join("kioku.js")
        } else {
            dir.join("plugins").join("kioku").join("index.js")
        };
        files.push(target(
            place,
            Body::text(plugin.body.clone()),
            false,
            Vec::new(),
            Watch::Nothing,
        ));
    }
    let rules = dir.join("kioku-rules.md");
    let (mut wants, mut lines) = (Vec::new(), Vec::new());
    let (server_path, place): (&[&str], Vec<String>) = if is_v1 {
        (&["mcp", "kioku"], strings(&["mcp"]))
    } else {
        (&["mcp", "servers", "kioku"], strings(&["mcp", "servers"]))
    };
    if let Some(server) = server_of(shown, server_path)? {
        lines.push(server_line(&server));
        wants.push(Want::Keys {
            place: place.clone(),
            pairs: vec![("kioku".to_owned(), server)],
        });
    }
    wants.push(Want::Items {
        place: strings(&["instructions"]),
        items: vec![Value::String(crate::hookup_trust::seen(&rules))],
    });
    let mut file = target(path, Body::Json(wants), false, lines, Watch::Servers(place));
    if both {
        file.stop = Some("and opencode.jsonc both exist; OpenCode merges them, and which one to edit is the owner's call".to_owned());
    }
    let text = install_paper::text(setup.agent, setup.exe, setup.mcp.is_some());
    files.push(target(
        rules,
        Body::text(text),
        false,
        Vec::new(),
        Watch::Nothing,
    ));
    files.push(file);
    Ok(Built {
        files,
        server: None,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        OpenCodeLine, UNKNOWN_VERSION_STOP, UNSUPPORTED_VERSION_STOP, parse_version, plan, show,
    };
    use crate::admin_hookup::Setup;
    use crate::install_file::{Body, Want};
    use crate::install_plan::Folders;

    #[test]
    fn parse_version_distinguishes_v1_v2_unsupported_and_unknown() {
        assert_eq!(parse_version("1.19.6\n"), OpenCodeLine::V1);
        assert_eq!(parse_version("1.1.50\n"), OpenCodeLine::V1);
        assert_eq!(parse_version("1.2.0\n"), OpenCodeLine::V1);
        assert_eq!(parse_version("v1.18.28\n"), OpenCodeLine::V1);
        assert_eq!(parse_version("1.1.49\n"), OpenCodeLine::V1Early);
        assert_eq!(parse_version("1.1.4\n"), OpenCodeLine::V1Early);
        assert_eq!(parse_version("1.0.154\n"), OpenCodeLine::V1Early);
        assert_eq!(parse_version("opencode v2.4.4\n"), OpenCodeLine::V2);
        assert_eq!(parse_version("2.6.4\n"), OpenCodeLine::V2);
        assert_eq!(parse_version("v2.0.0-beta.1\n"), OpenCodeLine::V2);
        assert_eq!(parse_version("0.15.2\n"), OpenCodeLine::Unsupported);
        assert_eq!(
            parse_version("opencode v3.0.0\n"),
            OpenCodeLine::Unsupported
        );
        assert_eq!(parse_version(""), OpenCodeLine::Unknown);
        assert_eq!(parse_version("not a version\n"), OpenCodeLine::Unknown);
        assert_eq!(parse_version("opencode v2\n"), OpenCodeLine::Unknown);
    }

    #[cfg(unix)]
    #[test]
    fn probe_version_reads_fake_opencode_scripts() {
        use super::probe_version;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("kioku-oc-probe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let run = |name: &str, body: &str| -> OpenCodeLine {
            let path = dir.join(name);
            std::fs::write(&path, body).expect("write");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            probe_version(&path)
        };
        assert_eq!(run("v1", "#!/bin/sh\necho 1.19.6\n"), OpenCodeLine::V1);
        assert_eq!(
            run("v2", "#!/bin/sh\necho 'opencode v2.4.4'\n"),
            OpenCodeLine::V2
        );
        assert_eq!(
            run("v0", "#!/bin/sh\necho 0.14.0\n"),
            OpenCodeLine::Unsupported
        );
        assert_eq!(run("fail", "#!/bin/sh\nexit 1\n"), OpenCodeLine::Unknown);
        assert_eq!(
            run("junk", "#!/bin/sh\necho hello\n"),
            OpenCodeLine::Unknown
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn plan_matches_each_opencode_release_line() {
        let folders = Folders {
            claude: "/u/.claude".into(),
            claude_given: None,
            gemini: "/u/.gemini/config".into(),
            opencode: "/u/.config/opencode".into(),
            user: "/u".into(),
            app_data: None,
            cwd: "/".into(),
        };
        let make = |opencode: OpenCodeLine, hooks: bool| {
            let setup = Setup {
                agent: "assistant",
                home: None,
                exe: "/x/kioku",
                mcp: Some("/x/kioku-mcp"),
                hooks,
                opencode,
            };
            let shown = show(&setup).expect("show");
            plan(&shown, &setup, &folders).expect("plan")
        };

        let v1 = make(OpenCodeLine::V1, true);
        assert!(
            !v1.files.iter().any(|t| t.path.ends_with("index.js")),
            "V1 must not write V2 plugin folder"
        );
        let v1_plugin = v1
            .files
            .iter()
            .find(|t| t.path.ends_with("kioku.js"))
            .expect("V1 plugin kioku.js");
        assert!(matches!(
            &v1_plugin.body,
            Body::File { bytes, .. } if bytes.windows(b"KiokuPlugin".len()).any(|w| w == b"KiokuPlugin")
        ));
        let v1_no_hooks = make(OpenCodeLine::V1, false);
        assert!(!v1_no_hooks.files.iter().any(|t| t.path.ends_with(".js")));
        let v1_early = make(OpenCodeLine::V1Early, true);
        assert!(!v1_early.files.iter().any(|t| t.path.ends_with(".js")));
        assert!(
            v1_early
                .files
                .iter()
                .any(|t| t.path.ends_with("opencode.json"))
        );
        let v1_cfg = v1
            .files
            .iter()
            .find(|t| t.path.ends_with("opencode.json"))
            .expect("opencode.json");
        assert!(matches!(
            &v1_cfg.body,
            Body::Json(wants) if wants.iter().any(|w| matches!(w, Want::Keys { place, .. } if place == &["mcp"]))
        ));

        let v2 = make(OpenCodeLine::V2, true);
        assert!(v2.files.iter().any(|t| t.path.ends_with("index.js")));
        let v2_cfg = v2
            .files
            .iter()
            .find(|t| t.path.ends_with("opencode.json"))
            .expect("opencode.json");
        assert!(matches!(
            &v2_cfg.body,
            Body::Json(wants) if wants.iter().any(|w| matches!(w, Want::Keys { place, .. } if place == &["mcp", "servers"]))
        ));

        let unknown = make(OpenCodeLine::Unknown, false);
        assert_eq!(unknown.files.len(), 1);
        assert_eq!(unknown.files[0].stop.as_deref(), Some(UNKNOWN_VERSION_STOP));

        let unsupported = make(OpenCodeLine::Unsupported, false);
        assert_eq!(unsupported.files.len(), 1);
        assert_eq!(
            unsupported.files[0].stop.as_deref(),
            Some(UNSUPPORTED_VERSION_STOP)
        );
    }
}
