//! End-to-end tests for importing claude-mem JSON exports and MCP Memory (`memory.jsonl`) graphs.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use serde_json::{Value, json};
use std::path::Path;

fn count_memories(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    let raw = sandbox.raw()?;
    Ok(raw.query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?)
}

fn write_json(path: &Path, value: &Value) -> TestResult {
    std::fs::write(path, serde_json::to_string_pretty(value)?)?;
    Ok(())
}

fn claude_mem_fixture(project_one: &str) -> Value {
    json!({
        "exportedAt": "2026-11-20T12:00:00.000Z",
        "exportedAtEpoch": 1_763_640_000_000_i64,
        "query": "",
        "totalObservations": 3,
        "totalSessions": 1,
        "totalSummaries": 2,
        "totalPrompts": 1,
        "observations": [
            {
                "id": 401,
                "memory_session_id": "ms-10",
                "project": project_one,
                "type": "decision",
                "title": "Pin SQLite busy timeout to 5 seconds",
                "subtitle": "Avoid SQLITE_BUSY under parallel hooks",
                "narrative": "Every write connection sets busy_timeout = 5000 before opening a transaction.",
                "facts": ["Default busy_timeout is 0ms", "WAL plus 5000ms prevents lock spikes"],
                "files_modified": ["crates/core/src/db.rs"],
                "created_at_epoch": 1_746_871_200_000_i64
            },
            {
                "id": 402,
                "memory_session_id": "ms-10",
                "project": "web-app",
                "type": "bugfix",
                "title": "Strip UTF-8 BOM before JSON parse",
                "text": "Windows exports sometimes start with U+FEFF which broke serde_json.",
                "created_at": "2025-06-14T08:30:00Z"
            },
            {
                "id": 403,
                "memory_session_id": "ms-11",
                "project": "",
                "type": "feature",
                "title": "Add dry-run report before writing",
                "narrative": "Default mode prints counts and exits without touching kioku.db.",
                "created_at_epoch": 1_752_069_600_000_i64
            }
        ],
        "summaries": [
            {"id": 1, "memory_session_id": "ms-10", "request": "Fix locking", "learned": "Use busy timeout"},
            {"id": 2, "memory_session_id": "ms-11", "request": "Dry run", "completed": "Added preview"}
        ],
        "sessions": [
            {"id": 10, "memory_session_id": "ms-10", "project": project_one}
        ],
        "prompts": [
            {"id": 77, "memory_session_id": "ms-10", "prompt_text": "Investigate lock errors"}
        ]
    })
}

fn create_drawers(sandbox: &Sandbox, names: &[&str]) -> TestResult {
    for id in names {
        std::fs::create_dir_all(sandbox.house().join(id))?;
        let out = sandbox
            .kioku(&["admin", "drawer", "add", id, "--path", id])
            .run()?;
        assert_eq!(out.code, 0, "{out:?}");
    }
    Ok(())
}

#[test]
fn claude_mem_skips_summaries_maps_drawers_and_survives_project_rename() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let export = sandbox.outside().join("claude-mem.json");
    write_json(&export, &claude_mem_fixture("billing-api"))?;
    let path_str = export.display().to_string();

    // 1. Dry-run skips summaries/sessions/prompts and suggests exact drawer commands.
    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Source: claude-mem"), "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 3"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (summaries): 2"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (other): 2"), "{dry:?}");
    assert!(
        dry.stdout
            .contains("kioku admin drawer add billing-api --path billing-api"),
        "{dry:?}"
    );
    assert!(
        dry.stdout
            .contains("kioku admin drawer add web-app --path web-app"),
        "{dry:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 0);

    // 2. --yes without drawers refuses and writes 0 rows.
    let refused = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert_eq!(count_memories(&sandbox)?, 0);

    // 3. Create drawers and import.
    create_drawers(&sandbox, &["billing-api", "web-app"])?;
    let applied = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(applied.code, 0, "{applied:?}");
    assert!(
        applied.stdout.contains("Imported 3 memories"),
        "{applied:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 3);

    // 4. Verify date from created_at_epoch and composed body fields.
    let show1 = sandbox.kioku(&["show", "1"]).agent("pat").run()?;
    assert_eq!(show1.code, 0, "{show1:?}");
    assert!(show1.stdout.contains("2025-05-10"), "{show1:?}");
    assert!(show1.stdout.contains("billing-api"), "{show1:?}");
    assert!(
        show1
            .stdout
            .contains("Avoid SQLITE_BUSY under parallel hooks"),
        "{show1:?}"
    );
    assert!(
        show1
            .stdout
            .contains("WAL plus 5000ms prevents lock spikes"),
        "{show1:?}"
    );
    assert!(show1.stdout.contains("crates/core/src/db.rs"), "{show1:?}");

    // 5. Renaming project in a later export still skips all already-imported observations.
    let renamed = sandbox.outside().join("claude-mem-renamed.json");
    write_json(&renamed, &claude_mem_fixture("billing-v2"))?;
    let again = sandbox
        .kioku(&[
            "import",
            &renamed.display().to_string(),
            "--to-home",
            "--yes",
        ])
        .run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("Imported 0 memories"), "{again:?}");
    assert!(
        again.stdout.contains("Already in Kioku (skipped): 3"),
        "{again:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 3);
    Ok(())
}

#[test]
fn claude_mem_rejects_epoch_in_seconds_with_zero_rows() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let bad = sandbox.outside().join("claude-mem-seconds.json");
    write_json(
        &bad,
        &json!({
            "exportedAtEpoch": 1_763_640_000_000_i64,
            "observations": [{
                "id": 9,
                "type": "discovery",
                "title": "Epoch in seconds instead of ms",
                "narrative": "Should be rejected rather than silently dated 1970.",
                "created_at_epoch": 1_746_871_200_i64
            }]
        }),
    )?;
    let out = sandbox
        .kioku(&["import", &bad.display().to_string(), "--to-home", "--yes"])
        .run()?;
    assert_ne!(out.code, 0, "{out:?}");
    assert!(out.all().contains("created_at_epoch"), "{out:?}");
    assert_eq!(count_memories(&sandbox)?, 0);
    Ok(())
}

#[test]
fn mcp_memory_groups_entities_keeps_relations_warns_dates_and_is_idempotent() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let graph = concat!(
        "{\"type\":\"entity\",\"name\":\"Auth Service\",\"entityType\":\"service\",\"observations\":[\"Issues short-lived JWTs\",\"Rotates signing keys weekly\"]}\n",
        "{\"type\":\"entity\",\"name\":\"Caf\\u00e9 Router\",\"entityType\":\"component\",\"observations\":[\"Routes requests by tenant header\"]}\n",
        "{\"type\":\"relation\",\"from\":\"Caf\\u00e9 Router\",\"to\":\"Auth Service\",\"relationType\":\"verifies_tokens_with\"}\n"
    );
    let file = sandbox.outside().join("memory.jsonl");
    std::fs::write(&file, graph)?;
    let path_str = file.display().to_string();

    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Source: mcp-memory"), "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 2"), "{dry:?}");
    assert!(dry.stdout.contains("dated today"), "{dry:?}");
    assert_eq!(count_memories(&sandbox)?, 0);

    let applied = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(applied.code, 0, "{applied:?}");
    assert!(
        applied.stdout.contains("Imported 2 memories"),
        "{applied:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 2);

    let show1 = sandbox.kioku(&["show", "1"]).agent("pat").run()?;
    assert_eq!(show1.code, 0, "{show1:?}");
    assert!(show1.stdout.contains("Auth Service (service)"), "{show1:?}");
    assert!(
        show1.stdout.contains("Rotates signing keys weekly"),
        "{show1:?}"
    );
    assert!(show1.stdout.contains("verifies_tokens_with"), "{show1:?}");

    let again = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("Imported 0 memories"), "{again:?}");
    assert!(
        again.stdout.contains("Already in Kioku (skipped): 2"),
        "{again:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 2);
    Ok(())
}

#[test]
fn mcp_memory_malformed_line_fails_with_line_number_and_writes_zero_rows() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let bad = concat!(
        "{\"type\":\"entity\",\"name\":\"Billing\",\"entityType\":\"service\",\"observations\":[\"Uses Postgres\"]}\n",
        "{\"type\":\"relation\",\"from\":\"Billing\",\"to\":\"Ledger\",\"relationType\":\"writes_to\"}\n",
        "{broken json on line 3\n"
    );
    let file = sandbox.outside().join("broken-memory.jsonl");
    std::fs::write(&file, bad)?;

    let out = sandbox
        .kioku(&["import", &file.display().to_string(), "--yes"])
        .run()?;
    assert_ne!(out.code, 0, "{out:?}");
    assert!(out.all().contains("line 3"), "{out:?}");
    assert_eq!(count_memories(&sandbox)?, 0);
    Ok(())
}

#[test]
fn mcp_memory_max_records_counts_relations_too() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let content = concat!(
        "{\"type\":\"entity\",\"name\":\"Solo\",\"entityType\":\"service\",\"observations\":[\"Runs on 4417\"]}\n",
        "{\"type\":\"relation\",\"from\":\"Solo\",\"to\":\"A\",\"relationType\":\"calls\"}\n",
        "{\"type\":\"relation\",\"from\":\"Solo\",\"to\":\"B\",\"relationType\":\"calls\"}\n",
        "{\"type\":\"relation\",\"from\":\"Solo\",\"to\":\"C\",\"relationType\":\"calls\"}\n",
    );
    let file = sandbox.outside().join("many-rels.jsonl");
    std::fs::write(&file, content)?;

    let out = sandbox
        .kioku(&[
            "import",
            &file.display().to_string(),
            "--max-records",
            "2",
            "--yes",
        ])
        .run()?;
    assert_ne!(out.code, 0, "{out:?}");
    assert!(out.all().contains("limit"), "{out:?}");
    assert_eq!(count_memories(&sandbox)?, 0);
    Ok(())
}
