//! Reader for claude-mem JSON exports (`scripts/export-memories.ts`).

use crate::failure::Failure;
use crate::import::format::ParsedImport;
use crate::install_sha::of_bytes;
use kioku_core::import_date::from_epoch_ms;
use kioku_core::{ImportItem, Kind};
use serde_json::{Map, Value};

/// Upper bound used during parse; `Store::plan_import` enforces the real database clock.
const MAX_PARSE_UTC: &str = "9999-12-31T23:59:59.999Z";

fn map_kind(raw: &str) -> Kind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "decision" => Kind::Decision,
        "bugfix" | "refactor" => Kind::Lesson,
        "feature" | "change" => Kind::Task,
        _ => Kind::Knowledge,
    }
}

fn non_empty_str<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn count_array(map: &Map<String, Value>, key: &str) -> usize {
    map.get(key).and_then(Value::as_array).map_or(0, Vec::len)
}

fn string_list(map: &Map<String, Value>, key: &str) -> Vec<String> {
    match map.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
        Some(Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Vec::new();
            }
            if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(trimmed) {
                return items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            vec![trimmed.to_owned()]
        }
        _ => Vec::new(),
    }
}

/// Builds a stable origin independent of `project` so renaming a project never causes duplicates.
fn observation_origin(obs: &Map<String, Value>) -> String {
    if let Some(id) = obs.get("id").and_then(Value::as_i64).filter(|n| *n > 0) {
        return format!("claude-mem:{id}");
    }
    let seed = format!(
        "{}\0{}\0{}\0{}\0{}",
        non_empty_str(obs, "memory_session_id").unwrap_or_default(),
        obs.get("created_at_epoch")
            .and_then(Value::as_i64)
            .map_or_else(String::new, |n| n.to_string()),
        non_empty_str(obs, "title").unwrap_or_default(),
        non_empty_str(obs, "narrative").unwrap_or_default(),
        non_empty_str(obs, "text").unwrap_or_default(),
    );
    let hex = of_bytes(seed.as_bytes());
    let short = hex.get(..16).unwrap_or(&hex);
    format!("claude-mem:obs-{short}")
}

fn extract_title(obs: &Map<String, Value>, pos: usize) -> Result<String, Failure> {
    if let Some(t) = non_empty_str(obs, "title").or_else(|| non_empty_str(obs, "subtitle")) {
        return Ok(t.to_owned());
    }
    if let Some(raw) = non_empty_str(obs, "narrative").or_else(|| non_empty_str(obs, "text")) {
        let first = raw.lines().map(str::trim).find(|l| !l.is_empty());
        if let Some(line) = first {
            let clipped: String = line.chars().take(120).collect();
            return Ok(clipped);
        }
    }
    Err(Failure::usage(format!(
        "invalid claude-mem export: observation #{pos} has no title, subtitle, narrative, or text"
    )))
}

fn compose_body(obs: &Map<String, Value>, title: &str) -> String {
    let mut sections: Vec<String> = Vec::new();
    if let Some(sub) = non_empty_str(obs, "subtitle")
        && sub != title
    {
        sections.push(sub.to_owned());
    }
    let narrative = non_empty_str(obs, "narrative");
    if let Some(n) = narrative {
        sections.push(n.to_owned());
    }
    if let Some(t) = non_empty_str(obs, "text")
        && narrative != Some(t)
    {
        sections.push(t.to_owned());
    }
    let facts = string_list(obs, "facts");
    if !facts.is_empty() {
        let mut block = String::from("Facts:");
        for fact in facts {
            block.push_str("\n- ");
            block.push_str(&fact);
        }
        sections.push(block);
    }
    let files = string_list(obs, "files_modified");
    if !files.is_empty() {
        sections.push(format!("Files modified: {}", files.join(", ")));
    }
    if sections.is_empty() {
        title.to_owned()
    } else {
        sections.join("\n\n")
    }
}

fn extract_created_at(obs: &Map<String, Value>, pos: usize) -> Result<Option<String>, Failure> {
    if let Some(val) = obs.get("created_at_epoch")
        && !val.is_null()
    {
        let Some(ms) = val.as_i64() else {
            return Err(Failure::usage(format!(
                "invalid claude-mem export: observation #{pos} has non-integer 'created_at_epoch'"
            )));
        };
        let utc = from_epoch_ms(ms, MAX_PARSE_UTC).map_err(|error| {
            Failure::usage(format!(
                "invalid claude-mem export: observation #{pos} created_at_epoch ({ms}) is invalid (expected Unix milliseconds from 2000 onwards): {error}"
            ))
        })?;
        return Ok(Some(utc));
    }
    Ok(non_empty_str(obs, "created_at").map(str::to_owned))
}

fn parse_observation(value: &Value, pos: usize) -> Result<ImportItem, Failure> {
    let Some(obs) = value.as_object() else {
        return Err(Failure::usage(format!(
            "invalid claude-mem export: observation #{pos} is not a JSON object"
        )));
    };
    let origin = observation_origin(obs);
    let title = extract_title(obs, pos)?;
    let body = compose_body(obs, &title);
    let kind = non_empty_str(obs, "type").map_or(Kind::Knowledge, map_kind);
    let project = non_empty_str(obs, "project").map(str::to_owned);
    let created_at = extract_created_at(obs, pos)?;

    Ok(ImportItem {
        origin,
        kind,
        title,
        body,
        created_at,
        project,
        source_line: None,
    })
}

/// Parses a claude-mem JSON export into `ParsedImport`.
///
/// Session summaries, raw sessions, and raw user prompts are always skipped and counted.
pub(crate) fn parse(text: &str, max_records: usize) -> Result<ParsedImport, Failure> {
    let root: Value = serde_json::from_str(text)
        .map_err(|error| Failure::usage(format!("malformed claude-mem JSON export: {error}")))?;
    let Some(map) = root.as_object() else {
        return Err(Failure::usage(
            "invalid claude-mem export: top-level JSON value must be an object",
        ));
    };
    let observations = map
        .get("observations")
        .and_then(Value::as_array)
        .ok_or_else(|| Failure::usage("invalid claude-mem export: missing 'observations' array"))?;
    if observations.len() > max_records {
        return Err(Failure::refused(format!(
            "claude-mem export has {} observations, over the limit of {max_records}; pass --max-records <n> to raise the limit",
            observations.len()
        )));
    }

    let mut parsed = ParsedImport {
        format: "claude-mem",
        total_records: observations.len(),
        skipped_summaries: count_array(map, "summaries"),
        skipped_other: count_array(map, "sessions").saturating_add(count_array(map, "prompts")),
        ..ParsedImport::default()
    };

    for (idx, value) in observations.iter().enumerate() {
        parsed
            .items
            .push(parse_observation(value, idx.saturating_add(1))?);
    }
    Ok(parsed)
}
