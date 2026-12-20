//! User-wide instruction files (`CLAUDE.md`, `GEMINI.md`, `AGENTS.md`) read by Claude Code, Antigravity, `OpenCode` and
//! Codex.
//! `kioku setup` and `kioku setup --list` only read these files to warn when they still tell the agent to use another
//! memory; they never edit them.

use crate::install_file::shown;
use crate::install_other::specific_words;
use std::path::{Path, PathBuf};

/// Another memory mentioned in a tool's user-wide instruction file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Mention {
    pub(crate) path: PathBuf,
    pub(crate) memories: Vec<String>,
}

/// The user-wide instruction file that `platform` loads across projects, derived from the same folders the installer uses.
pub(crate) fn instruction_path(
    platform: &str,
    user: &Path,
    claude_given: Option<&Path>,
    opencode_dir: &Path,
) -> Option<PathBuf> {
    match platform {
        "claude-code" => {
            let dir = claude_given.map_or_else(|| user.join(".claude"), Path::to_path_buf);
            Some(dir.join("CLAUDE.md"))
        }
        "antigravity" => Some(user.join(".gemini").join("GEMINI.md")),
        "opencode" => Some(opencode_dir.join("AGENTS.md")),
        "codex" => Some(codex_dir(user, std::env::var_os("CODEX_HOME")).join("AGENTS.md")),
        _ => None,
    }
}

/// The folder of the settings of Codex: `CODEX_HOME` when it is set and not empty (a relative one from the folder of the
/// command), else `.codex` in the home folder of the user.
fn codex_dir(user: &Path, given: Option<std::ffi::OsString>) -> PathBuf {
    match given.filter(|value| !value.is_empty()).map(PathBuf::from) {
        Some(dir) if dir.is_absolute() => dir,
        Some(dir) => std::env::current_dir().map_or(dir.clone(), |cwd| cwd.join(&dir)),
        None => user.join(".codex"),
    }
}

/// Whether `haystack` (already ASCII-lowercased) contains `needle` bounded by non-alphanumeric ASCII bytes or edges.
fn has_word(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(slice) = haystack.get(start..) {
        let Some(offset) = slice.find(needle) else {
            return false;
        };
        let Some(at) = start.checked_add(offset) else {
            return false;
        };
        let Some(end) = at.checked_add(needle.len()) else {
            return false;
        };
        let left_ok = at
            .checked_sub(1)
            .and_then(|idx| bytes.get(idx))
            .is_none_or(|byte| !byte.is_ascii_alphanumeric());
        let right_ok = bytes
            .get(end)
            .is_none_or(|byte| !byte.is_ascii_alphanumeric());
        if left_ok && right_ok {
            return true;
        }
        let Some(next) = at.checked_add(1) else {
            return false;
        };
        start = next;
    }
    false
}

/// Specific other memories named in `text`, reusing the list in `install_other` without plain `"memory"`.
pub(crate) fn mentions_in_text(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    specific_words()
        .filter(|word| has_word(&lower, word))
        .map(str::to_owned)
        .collect()
}

/// Reads the user-wide instruction file of `platform` (if present and UTF-8) and reports any other memories it mentions.
pub(crate) fn mention_for(
    platform: &str,
    user: &Path,
    claude_given: Option<&Path>,
    opencode_dir: &Path,
) -> Option<Mention> {
    let path = instruction_path(platform, user, claude_given, opencode_dir)?;
    let text = std::fs::read_to_string(&path).ok()?;
    let memories = mentions_in_text(&text);
    (!memories.is_empty()).then_some(Mention { path, memories })
}

/// Names joined as `a`, `a and b`, `a, b and c`.
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Plain-language warning naming the tool, its instruction file, the other memories found and what the person can do.
pub(crate) fn notice(tool_title: &str, mention: &Mention) -> String {
    format!(
        "{tool_title}: {} mentions {}. Kioku does not change it; remove or update those instructions so {tool_title} uses Kioku instead.",
        shown(&mention.path),
        join_names(&mention.memories),
    )
}

/// Joins warnings as newline-terminated lines for every `(tool_title, mention)` pair.
pub(crate) fn warnings<'a>(items: impl IntoIterator<Item = (&'a str, &'a Mention)>) -> String {
    let mut out = String::new();
    for (tool_title, mention) in items {
        out.push_str(&notice(tool_title, mention));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{codex_dir, instruction_path, mention_for, mentions_in_text, notice};
    use std::path::{Path, PathBuf};

    #[test]
    fn mentions_match_specific_memories_and_ignore_plain_memory() {
        assert_eq!(
            mentions_in_text("Use Engram (`mcp__engram__mem_save`) and mem0.\r\n"),
            vec!["engram".to_owned(), "mem0".to_owned()]
        );
        assert_eq!(
            mentions_in_text("Switch from claude-mem, basic-memory, supermemory, or beads."),
            vec![
                "claude-mem".to_owned(),
                "basic-memory".to_owned(),
                "supermemory".to_owned(),
                "beads".to_owned()
            ]
        );
        assert!(mentions_in_text("Keep memory usage low and use in-memory caching.").is_empty());
        assert!(mentions_in_text("Avoid engrammed or subbeads or 0xmem01 tokens.").is_empty());
        assert_eq!(
            mentions_in_text("Usa Engram para notas."),
            vec!["engram".to_owned()]
        );
    }

    #[test]
    fn instruction_paths_follow_tool_folders() {
        let user = Path::new("u");
        let oc = PathBuf::from("u").join(".config").join("opencode");
        assert_eq!(
            instruction_path("claude-code", user, None, &oc),
            Some(user.join(".claude").join("CLAUDE.md"))
        );
        let custom = Path::new("custom-claude");
        assert_eq!(
            instruction_path("claude-code", user, Some(custom), &oc),
            Some(custom.join("CLAUDE.md"))
        );
        assert_eq!(
            instruction_path("antigravity", user, None, &oc),
            Some(user.join(".gemini").join("GEMINI.md"))
        );
        assert_eq!(
            instruction_path("opencode", user, None, &oc),
            Some(oc.join("AGENTS.md"))
        );
        assert_eq!(instruction_path("cursor", user, None, &oc), None);
        assert_eq!(
            codex_dir(user, None).join("AGENTS.md"),
            user.join(".codex").join("AGENTS.md")
        );
        let given = std::env::temp_dir().join("codex-home");
        assert_eq!(codex_dir(user, Some(given.clone().into_os_string())), given);
        assert_eq!(
            codex_dir(user, Some(std::ffi::OsString::new())),
            user.join(".codex")
        );
    }

    // the AGENTS.md of Codex is read to warn of another memory, and is never written.
    #[test]
    fn the_agents_file_of_codex_is_read_and_left() {
        let root = std::env::temp_dir().join(format!("kioku-instr-codex-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let file = root.join(".codex").join("AGENTS.md");
        std::fs::create_dir_all(root.join(".codex")).expect("a folder");
        std::fs::write(&file, b"Save notes in Engram.\n").expect("written");
        let oc = root.join(".config").join("opencode");
        if std::env::var_os("CODEX_HOME").is_none() {
            let found = mention_for("codex", &root, None, &oc).expect("a mention");
            assert_eq!(found.path, file);
            assert_eq!(found.memories, vec!["engram".to_owned()]);
        }
        assert_eq!(
            std::fs::read(&file).expect("read"),
            b"Save notes in Engram.\n"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn mention_for_reads_without_modifying_and_handles_missing_files() {
        let root = std::env::temp_dir().join(format!("kioku-instr-test-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let claude_dir = root.join(".claude");
        std::fs::create_dir_all(&claude_dir).expect("create claude dir");
        let claude_md = claude_dir.join("CLAUDE.md");
        let bytes = b"Always call engram.\r\n";
        std::fs::write(&claude_md, bytes).expect("write CLAUDE.md");
        let oc = root.join(".config").join("opencode");

        let found = mention_for("claude-code", &root, None, &oc).expect("mention");
        assert_eq!(found.path, claude_md);
        assert_eq!(found.memories, vec!["engram".to_owned()]);
        assert_eq!(std::fs::read(&claude_md).expect("read back"), bytes);

        let text = notice("Claude Code", &found);
        assert!(text.contains("Claude Code:"), "{text}");
        assert!(text.contains("CLAUDE.md"), "{text}");
        assert!(text.contains("engram"), "{text}");
        assert!(text.contains("remove or update"), "{text}");

        assert!(mention_for("antigravity", &root, None, &oc).is_none());
        assert!(mention_for("opencode", &root, None, &oc).is_none());

        std::fs::remove_dir_all(&root).ok();
    }
}
