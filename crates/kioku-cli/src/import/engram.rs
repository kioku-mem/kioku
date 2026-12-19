//! Reader for Engram export snapshots (`engram export --all`, versions 0.1.0 and 0.2.0).

use crate::failure::Failure;
use crate::import::format::ParsedImport;
use kioku_core::render::escape_line;
use kioku_core::{ImportItem, Kind};
use serde_json::{Map, Value};

/// Export versions supported by this reader.
const SUPPORTED_VERSIONS: [&str; 2] = ["0.1.0", "0.2.0"];

fn map_kind(raw: &str) -> Kind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "decision" | "architecture" => Kind::Decision,
        "bugfix" | "lesson" | "learning" | "pattern" | "discovery" => Kind::Lesson,
        "task" | "todo" => Kind::Task,
        _ => Kind::Knowledge,
    }
}

fn non_empty_str<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn observation_origin(map: &Map<String, Value>, index: usize) -> Result<String, Failure> {
    if let Some(id) = map.get("id").and_then(Value::as_i64).filter(|n| *n > 0) {
        return Ok(format!("engram:{id}"));
    }
    if let Some(sync_id) = non_empty_str(map, "sync_id") {
        return Ok(format!("engram:{sync_id}"));
    }
    Err(Failure::usage(format!(
        "observation #{index} is missing a positive integer 'id'"
    )))
}

fn count_array(map: &Map<String, Value>, key: &str) -> usize {
    map.get(key).and_then(Value::as_array).map_or(0, Vec::len)
}

/// Parses an Engram JSON export (`version` 0.1.0 or 0.2.0) into `ParsedImport`.
pub(crate) fn parse(text: &str, max_records: usize) -> Result<ParsedImport, Failure> {
    let root: Value = serde_json::from_str(text)
        .map_err(|error| Failure::usage(format!("malformed Engram JSON export: {error}")))?;
    let Some(map) = root.as_object() else {
        return Err(Failure::usage(
            "invalid Engram export: top-level JSON value must be an object",
        ));
    };

    let version = map
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::usage("invalid Engram export: missing 'version' string"))?;
    if !SUPPORTED_VERSIONS.contains(&version) {
        return Err(Failure::usage(format!(
            "unsupported Engram export version '{}'; supported versions are: {}",
            escape_line(version),
            SUPPORTED_VERSIONS.join(", ")
        )));
    }

    let observations = map
        .get("observations")
        .and_then(Value::as_array)
        .ok_or_else(|| Failure::usage("invalid Engram export: missing 'observations' array"))?;

    if observations.len() > max_records {
        return Err(Failure::refused(format!(
            "Engram export has {} observations, over the limit of {max_records}; pass --max-records <n> to raise the limit",
            observations.len()
        )));
    }

    let mut parsed = ParsedImport {
        format: "engram",
        total_records: observations.len(),
        skipped_other: count_array(map, "sessions")
            .saturating_add(count_array(map, "prompts"))
            .saturating_add(count_array(map, "relations")),
        ..ParsedImport::default()
    };

    for (idx, value) in observations.iter().enumerate() {
        let pos = idx.saturating_add(1);
        let Some(obs) = value.as_object() else {
            return Err(Failure::usage(format!(
                "invalid Engram export: observation #{pos} is not a JSON object"
            )));
        };

        if non_empty_str(obs, "deleted_at").is_some() {
            parsed.skipped_deleted = parsed.skipped_deleted.saturating_add(1);
            continue;
        }
        if non_empty_str(obs, "superseded_by_sync_id").is_some() {
            parsed.skipped_superseded = parsed.skipped_superseded.saturating_add(1);
            continue;
        }

        let origin = observation_origin(obs, pos)?;
        let body = obs
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                Failure::usage(format!(
                    "invalid Engram export: observation #{pos} is missing a 'content' string"
                ))
            })?
            .to_owned();
        let raw_title = obs.get("title").and_then(Value::as_str).ok_or_else(|| {
            Failure::usage(format!(
                "invalid Engram export: observation #{pos} is missing a 'title' string"
            ))
        })?;
        let title = if raw_title.trim().is_empty() {
            body.lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .map_or_else(String::new, |line| line.chars().take(120).collect())
        } else {
            raw_title.to_owned()
        };
        let kind = non_empty_str(obs, "type").map_or(Kind::Knowledge, map_kind);
        let created_at = non_empty_str(obs, "created_at").map(str::to_owned);
        let project = non_empty_str(obs, "project").map(str::to_owned);

        parsed.items.push(ImportItem {
            origin,
            kind,
            title,
            body,
            created_at,
            project,
            source_line: None,
        });
    }

    Ok(parsed)
}
