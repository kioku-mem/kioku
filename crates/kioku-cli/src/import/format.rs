//! Shared import types, UTF-8 / BOM file loading, and format detection.

use crate::failure::Failure;
use kioku_core::ImportItem;
use kioku_core::render::escape_line;
use std::io::Read;
use std::path::Path;

/// Maximum input file size accepted by `kioku import` (100 MiB).
const MAX_IMPORT_BYTES: u64 = 100 * 1024 * 1024;

/// Export formats recognized by `kioku import`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SourceFormat {
    /// Native `kioku-import.jsonl` format (`{"kioku_import": 1, "source": "..."}`).
    Kioku,
    /// Engram export (`engram export --all`).
    Engram,
    /// claude-mem export (`scripts/export-memories.ts`).
    ClaudeMem,
    /// `@modelcontextprotocol/server-memory` (`memory.jsonl`).
    McpMemory,
}

impl SourceFormat {
    /// Parses the `--from` option value.
    pub(crate) fn parse(text: &str) -> Result<Self, Failure> {
        match text {
            "kioku" => Ok(Self::Kioku),
            "engram" => Ok(Self::Engram),
            "claude-mem" => Ok(Self::ClaudeMem),
            "mcp-memory" => Ok(Self::McpMemory),
            other => Err(Failure::usage(format!(
                "unknown import format '{}'; supported formats are: engram, claude-mem, mcp-memory, kioku",
                escape_line(other)
            ))),
        }
    }
}

/// Records extracted from an export file, together with skip counts and warnings.
#[derive(Debug, Default)]
pub(crate) struct ParsedImport {
    /// The format that parsed the file.
    pub(crate) format: &'static str,
    /// Total memory records inspected (imported + skipped).
    pub(crate) total_records: usize,
    /// Active records ready for planning/import.
    pub(crate) items: Vec<ImportItem>,
    /// Superseded or archived records skipped.
    pub(crate) skipped_superseded: usize,
    /// Deleted records skipped.
    pub(crate) skipped_deleted: usize,
    /// Summaries skipped (e.g. claude-mem summaries).
    pub(crate) skipped_summaries: usize,
    /// Non-memory records skipped (e.g. sessions or prompts).
    pub(crate) skipped_other: usize,
    /// Extra warnings to show the user.
    pub(crate) warnings: Vec<String>,
}

/// Reads a regular import file as UTF-8 up to `MAX_IMPORT_BYTES`, following symlinks, stripping a leading UTF-8 BOM,
/// and refusing non-regular, oversized, empty, or binary files.
pub(crate) fn read_utf8_file(path: &Path) -> Result<String, Failure> {
    let display = escape_line(&path.display().to_string());
    let pre_meta = std::fs::metadata(path)
        .map_err(|error| Failure::usage(format!("cannot read import file '{display}': {error}")))?;
    if !pre_meta.is_file() {
        return Err(Failure::usage(format!(
            "import file '{display}' is not a regular file"
        )));
    }
    let file = std::fs::File::open(path)
        .map_err(|error| Failure::usage(format!("cannot read import file '{display}': {error}")))?;
    let meta = file
        .metadata()
        .map_err(|error| Failure::usage(format!("cannot read import file '{display}': {error}")))?;
    if !meta.is_file() {
        return Err(Failure::usage(format!(
            "import file '{display}' is not a regular file"
        )));
    }
    if meta.len() > MAX_IMPORT_BYTES {
        return Err(Failure::refused(format!(
            "import file '{display}' exceeds the 100 MiB size limit; split it before importing"
        )));
    }
    let mut bytes = Vec::new();
    file.take(MAX_IMPORT_BYTES.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| Failure::usage(format!("cannot read import file '{display}': {error}")))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_IMPORT_BYTES {
        return Err(Failure::refused(format!(
            "import file '{display}' exceeds the 100 MiB size limit; split it before importing"
        )));
    }
    if bytes.is_empty() {
        return Err(Failure::usage(format!("import file '{display}' is empty")));
    }
    if bytes.contains(&0) {
        return Err(Failure::usage(format!(
            "import file '{display}' appears to be binary (contains NUL bytes); expected UTF-8 JSON or JSONL"
        )));
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        Failure::usage(format!(
            "import file '{display}' is not valid UTF-8; expected UTF-8 JSON or JSONL"
        ))
    })?;
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if stripped.trim().is_empty() {
        return Err(Failure::usage(format!("import file '{display}' is empty")));
    }
    Ok(stripped.to_owned())
}

/// Detects the format from the file text when `--from` was not passed.
pub(crate) fn detect_format(text: &str) -> Result<SourceFormat, Failure> {
    let first_line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if let Ok(obj) = serde_json::from_str::<serde_json::Value>(first_line)
        && let Some(map) = obj.as_object()
    {
        if map.contains_key("kioku_import") {
            return Ok(SourceFormat::Kioku);
        }
        if let Some(kind) = map.get("type").and_then(serde_json::Value::as_str)
            && matches!(kind, "entity" | "relation")
        {
            return Ok(SourceFormat::McpMemory);
        }
    }
    if let Ok(root) = serde_json::from_str::<serde_json::Value>(text)
        && let Some(map) = root.as_object()
    {
        if map.contains_key("observations") && map.contains_key("version") {
            return Ok(SourceFormat::Engram);
        }
        if map.contains_key("observations") {
            return Ok(SourceFormat::ClaudeMem);
        }
    }
    Err(Failure::usage(
        "could not detect the import format; pass --from <engram|claude-mem|mcp-memory|kioku> or check that the file is valid JSON/JSONL",
    ))
}

/// Parses `text` according to `format` while enforcing `max_records`.
pub(crate) fn parse_content(
    format: SourceFormat,
    text: &str,
    max_records: usize,
) -> Result<ParsedImport, Failure> {
    match format {
        SourceFormat::Kioku => crate::import::kioku_jsonl::parse(text, max_records),
        SourceFormat::Engram => crate::import::engram::parse(text, max_records),
        SourceFormat::ClaudeMem => crate::import::claude_mem::parse(text, max_records),
        SourceFormat::McpMemory => crate::import::mcp_memory::parse(text, max_records),
    }
}
