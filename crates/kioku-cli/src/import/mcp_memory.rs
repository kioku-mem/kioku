//! Reader for `@modelcontextprotocol/server-memory` (`memory.jsonl`) knowledge graphs.

use crate::failure::Failure;
use crate::import::format::ParsedImport;
use crate::install_sha::of_bytes;
use kioku_core::render::escape_line;
use kioku_core::{ImportItem, Kind};
use serde_json::{Map, Value};
use std::collections::HashMap;

struct EntityRow {
    name: String,
    entity_type: String,
    observations: Vec<String>,
    line_no: usize,
}

struct RelationRow {
    from: String,
    to: String,
    relation_type: String,
}

fn required_str(map: &Map<String, Value>, key: &str, line_no: usize) -> Result<String, Failure> {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            Failure::usage(format!(
                "line {line_no}: MCP Memory record is missing non-empty string '{key}'"
            ))
        })
}

fn parse_observations(map: &Map<String, Value>, line_no: usize) -> Result<Vec<String>, Failure> {
    let Some(raw) = map.get("observations") else {
        return Ok(Vec::new());
    };
    let Some(list) = raw.as_array() else {
        return Err(Failure::usage(format!(
            "line {line_no}: MCP Memory entity 'observations' must be an array of strings"
        )));
    };
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let Some(text) = item.as_str() else {
            return Err(Failure::usage(format!(
                "line {line_no}: MCP Memory entity 'observations' contains a non-string entry"
            )));
        };
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_owned());
        }
    }
    Ok(out)
}

fn parse_line(
    line: &str,
    line_no: usize,
    entities: &mut Vec<EntityRow>,
    entity_index: &mut HashMap<String, usize>,
    relations: &mut Vec<RelationRow>,
) -> Result<(), Failure> {
    let value: Value = serde_json::from_str(line)
        .map_err(|error| Failure::usage(format!("line {line_no}: invalid JSON ({error})")))?;
    let Some(map) = value.as_object() else {
        return Err(Failure::usage(format!(
            "line {line_no}: expected a JSON object"
        )));
    };
    let kind = required_str(map, "type", line_no)?;
    match kind.as_str() {
        "entity" => {
            let name = required_str(map, "name", line_no)?;
            let entity_type = map
                .get("entityType")
                .and_then(Value::as_str)
                .map_or_default(str::trim)
                .to_owned();
            let obs = parse_observations(map, line_no)?;
            if let Some(&idx) = entity_index.get(&name) {
                if let Some(existing) = entities.get_mut(idx) {
                    existing.observations.extend(obs);
                }
            } else {
                let idx = entities.len();
                entity_index.insert(name.clone(), idx);
                entities.push(EntityRow {
                    name,
                    entity_type,
                    observations: obs,
                    line_no,
                });
            }
            Ok(())
        }
        "relation" => {
            let from = required_str(map, "from", line_no)?;
            let to = required_str(map, "to", line_no)?;
            let relation_type = required_str(map, "relationType", line_no)?;
            relations.push(RelationRow {
                from,
                to,
                relation_type,
            });
            Ok(())
        }
        other => Err(Failure::usage(format!(
            "line {line_no}: unknown MCP Memory record type '{}' (expected 'entity' or 'relation')",
            escape_line(other)
        ))),
    }
}

fn entity_origin(name: &str) -> String {
    let hex = of_bytes(name.as_bytes());
    let short = hex.get(..16).unwrap_or(&hex);
    format!("mcp-memory:entity-{short}")
}

fn entity_title(entity: &EntityRow) -> String {
    if entity.entity_type.is_empty() {
        entity.name.clone()
    } else {
        format!("{} ({})", entity.name, entity.entity_type)
    }
}

fn entity_body(entity: &EntityRow, relations: &[RelationRow]) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !entity.observations.is_empty() {
        let mut lines = Vec::with_capacity(entity.observations.len());
        for obs in &entity.observations {
            lines.push(format!("- {obs}"));
        }
        parts.push(lines.join("\n"));
    }
    let linked: Vec<String> = relations
        .iter()
        .filter(|rel| rel.from == entity.name || rel.to == entity.name)
        .map(|rel| format!("- {} --{}--> {}", rel.from, rel.relation_type, rel.to))
        .collect();
    if !linked.is_empty() {
        parts.push(format!("Relations:\n{}", linked.join("\n")));
    }
    if parts.is_empty() {
        format!("Entity {} with no observations.", entity.name)
    } else {
        parts.join("\n\n")
    }
}

/// Parses an MCP Memory JSONL graph file into one Kioku `ImportItem` per entity.
pub(crate) fn parse(text: &str, max_records: usize) -> Result<ParsedImport, Failure> {
    let mut entities: Vec<EntityRow> = Vec::new();
    let mut entity_index: HashMap<String, usize> = HashMap::new();
    let mut relations: Vec<RelationRow> = Vec::new();

    let mut records_read: usize = 0;

    for (idx, raw_line) in text.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        records_read = records_read.saturating_add(1);
        if records_read > max_records {
            return Err(Failure::refused(format!(
                "MCP Memory file exceeds the limit of {max_records} records; pass --max-records <n> to raise the limit"
            )));
        }
        parse_line(
            trimmed,
            idx.saturating_add(1),
            &mut entities,
            &mut entity_index,
            &mut relations,
        )?;
    }

    let orphan_relations = relations
        .iter()
        .filter(|rel| !entity_index.contains_key(&rel.from) && !entity_index.contains_key(&rel.to))
        .count();

    let mut parsed = ParsedImport {
        format: "mcp-memory",
        total_records: entities.len(),
        skipped_other: orphan_relations,
        ..ParsedImport::default()
    };

    for entity in &entities {
        parsed.items.push(ImportItem {
            origin: entity_origin(&entity.name),
            kind: Kind::Knowledge,
            title: entity_title(entity),
            body: entity_body(entity, &relations),
            created_at: None,
            project: None,
            source_line: Some(entity.line_no),
        });
    }

    if !parsed.items.is_empty() {
        parsed
            .warnings
            .push("MCP Memory does not store dates; imported memories are dated today.".to_owned());
    }
    Ok(parsed)
}
