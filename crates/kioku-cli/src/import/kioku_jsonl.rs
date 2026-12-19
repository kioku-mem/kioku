//! Reader for the native `kioku-import.jsonl` format (version 1).

use crate::failure::Failure;
use crate::import::format::ParsedImport;
use kioku_core::origin::{MAX_IMPORT_ID_BYTES, MAX_SOURCE_BYTES, import_id_ok, import_source_ok};
use kioku_core::render::escape_line;
use kioku_core::{ImportItem, Kind};
use serde_json::{Map, Value};

/// Supported `kioku_import` header version.
const SUPPORTED_VERSION: u64 = 1;

fn header_source(line_no: usize, map: &Map<String, Value>) -> Result<String, Failure> {
    let version = map.get("kioku_import").ok_or_else(|| {
        Failure::usage(format!(
            "line {line_no}: missing 'kioku_import' header field; expected {{\"kioku_import\": 1, \"source\": \"<name>\"}}"
        ))
    })?;
    let Some(num) = version.as_u64() else {
        return Err(Failure::usage(format!(
            "line {line_no}: 'kioku_import' must be the integer {SUPPORTED_VERSION}"
        )));
    };
    if num != SUPPORTED_VERSION {
        return Err(Failure::usage(format!(
            "line {line_no}: unsupported kioku_import version {num}; this version of Kioku supports version {SUPPORTED_VERSION}"
        )));
    }
    let source = map
        .get("source")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Failure::usage(format!(
                "line {line_no}: header is missing a non-empty 'source' string"
            ))
        })?;
    if !import_source_ok(source) {
        return Err(Failure::usage(format!(
            "line {line_no}: invalid header 'source' '{}'; expected 1..={MAX_SOURCE_BYTES} lowercase ASCII letters, digits, or '-' (not 'adopted')",
            escape_line(source)
        )));
    }
    Ok(source.to_owned())
}

fn required_string(
    map: &Map<String, Value>,
    field: &str,
    line_no: usize,
) -> Result<String, Failure> {
    map.get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            Failure::usage(format!(
                "line {line_no}: missing or non-string required field '{field}'"
            ))
        })
}

fn id_string(map: &Map<String, Value>, line_no: usize) -> Result<String, Failure> {
    match map.get("id") {
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if import_id_ok(trimmed) {
                Ok(trimmed.to_owned())
            } else {
                Err(Failure::usage(format!(
                    "line {line_no}: invalid 'id' '{}'; expected 1..={MAX_IMPORT_ID_BYTES} ASCII characters in [A-Za-z0-9._:/#-]",
                    escape_line(trimmed)
                )))
            }
        }
        Some(Value::Number(n)) => match n.as_u64().filter(|v| *v > 0) {
            Some(v) => Ok(v.to_string()),
            None => Err(Failure::usage(format!(
                "line {line_no}: numeric 'id' must be a positive whole number (got '{n}')"
            ))),
        },
        _ => Err(Failure::usage(format!(
            "line {line_no}: missing or invalid 'id' field (expected non-empty string or positive integer)"
        ))),
    }
}

fn optional_string(
    map: &Map<String, Value>,
    field: &str,
    line_no: usize,
) -> Result<Option<String>, Failure> {
    match map.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(Failure::usage(format!(
            "line {line_no}: field '{field}' must be a string or null"
        ))),
    }
}

fn parse_kind(map: &Map<String, Value>, line_no: usize) -> Result<Kind, Failure> {
    match map.get("kind") {
        None | Some(Value::Null) => Err(Failure::usage(format!(
            "line {line_no}: missing required field 'kind'; allowed kinds are: {}",
            Kind::list()
        ))),
        Some(Value::String(s)) => Kind::parse(s).ok_or_else(|| {
            Failure::usage(format!(
                "line {line_no}: unknown kind '{}'; allowed kinds are: {}",
                escape_line(s),
                Kind::list()
            ))
        }),
        Some(_) => Err(Failure::usage(format!(
            "line {line_no}: field 'kind' must be a string"
        ))),
    }
}

/// Parses a `kioku-import.jsonl` document into `ParsedImport`.
pub(crate) fn parse(text: &str, max_records: usize) -> Result<ParsedImport, Failure> {
    let mut parsed = ParsedImport {
        format: "kioku",
        ..ParsedImport::default()
    };
    let mut source: Option<String> = None;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx.saturating_add(1);
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|error| Failure::usage(format!("line {line_no}: malformed JSON: {error}")))?;
        let Some(map) = value.as_object() else {
            return Err(Failure::usage(format!(
                "line {line_no}: expected a JSON object"
            )));
        };

        let Some(src) = source.as_deref() else {
            source = Some(header_source(line_no, map)?);
            continue;
        };

        parsed.total_records = parsed.total_records.saturating_add(1);
        if parsed.total_records > max_records {
            return Err(Failure::refused(format!(
                "import file exceeds the limit of {max_records} records; pass --max-records <n> to raise the limit"
            )));
        }

        if map.get("deleted").and_then(Value::as_bool) == Some(true) {
            parsed.skipped_deleted = parsed.skipped_deleted.saturating_add(1);
            continue;
        }
        if let Some(state) = optional_string(map, "state", line_no)?
            && state != "current"
        {
            if matches!(state.as_str(), "superseded" | "archived") {
                parsed.skipped_superseded = parsed.skipped_superseded.saturating_add(1);
                continue;
            }
            if state == "deleted" {
                parsed.skipped_deleted = parsed.skipped_deleted.saturating_add(1);
                continue;
            }
            return Err(Failure::usage(format!(
                "line {line_no}: unknown state '{}'; expected 'current', 'superseded', 'archived', or 'deleted'",
                escape_line(&state)
            )));
        }

        let id = id_string(map, line_no)?;
        let title = required_string(map, "title", line_no)?;
        let body = required_string(map, "body", line_no)?;
        let kind = parse_kind(map, line_no)?;
        let created_at = optional_string(map, "created_at", line_no)?;
        let project =
            optional_string(map, "project", line_no)?.or(optional_string(map, "drawer", line_no)?);

        parsed.items.push(ImportItem {
            origin: format!("{src}:{id}"),
            kind,
            title,
            body,
            created_at,
            project,
            source_line: Some(line_no),
        });
    }

    if source.is_none() {
        return Err(Failure::usage("import file is empty"));
    }
    Ok(parsed)
}
