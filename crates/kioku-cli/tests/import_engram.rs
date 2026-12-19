//! End-to-end tests for importing Engram (`engram export --all`) snapshots (versions 0.1.0 and 0.2.0).

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use serde_json::{Value, json};
use std::path::Path;

fn count_memories(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    let raw = sandbox.raw()?;
    Ok(raw.query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?)
}

fn realistic_engram_export(version: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let mut base: Value = serde_json::from_str(REALISTIC_ENGRAM_JSON)?;
    if let Some(map) = base.as_object_mut() {
        map.insert("version".to_owned(), json!(version));
    }
    Ok(base)
}

const REALISTIC_ENGRAM_JSON: &str = r#"{
  "version": "0.2.0",
  "exported_at": "2026-11-15T18:30:00Z",
  "sessions": [
    {
      "id": "sess-001",
      "project": "billing-api",
      "directory": "/work/billing-api",
      "started_at": "2025-03-10T09:00:00Z",
      "ended_at": "2025-03-10T10:30:00Z",
      "summary": "Fixed Stripe webhook idempotency."
    }
  ],
  "prompts": [
    {
      "id": 1,
      "sync_id": "pr-1",
      "session_id": "sess-001",
      "content": "Why did webhook retries create duplicate invoices?",
      "project": "billing-api",
      "created_at": "2025-03-10T09:05:00Z"
    }
  ],
  "observations": [
    {
      "id": 101,
      "sync_id": "obs-101",
      "session_id": "sess-001",
      "type": "decision",
      "title": "Store Stripe event id before charging",
      "content": "Insert the Stripe event id into webhook_events with a unique constraint inside the billing transaction.",
      "project": "billing-api",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-03-10 09:20:00",
      "updated_at": "2025-03-10 09:20:00",
      "pinned": false
    },
    {
      "id": 102,
      "sync_id": "obs-102",
      "session_id": "sess-001",
      "type": "bugfix",
      "title": "Old retry window was too short",
      "content": "Replaced by exponential backoff.",
      "project": "billing-api",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "superseded_by_sync_id": "obs-101",
      "created_at": "2025-02-01 08:00:00",
      "updated_at": "2025-03-10 09:20:00",
      "pinned": false
    },
    {
      "id": 103,
      "sync_id": "obs-103",
      "session_id": "sess-001",
      "type": "bugfix",
      "title": "Avoid double mount on cart drawer",
      "content": "Guard the cart drawer subscription cleanup in useEffect so totals do not double.",
      "project": "Web-Store",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-04-22T14:10:00Z",
      "updated_at": "2025-04-22T14:10:00Z",
      "pinned": true
    },
    {
      "id": 104,
      "sync_id": "obs-104",
      "session_id": "sess-001",
      "type": "architecture",
      "title": "Keep Redis strictly ephemeral",
      "content": "Never store durable orders in Redis; Postgres is the single source of truth.",
      "project": "Web-Store",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-05-03T11:00:00+02:00",
      "updated_at": "2025-05-03T11:00:00+02:00",
      "pinned": false
    },
    {
      "id": 105,
      "sync_id": "obs-105",
      "session_id": "sess-001",
      "type": "config",
      "title": "Pin Postgres image by digest",
      "content": "Production compose pins postgres:17-alpine by sha256 digest.",
      "project": "infra_ops",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-06-18 07:45:12",
      "updated_at": "2025-06-18 07:45:12",
      "pinned": false
    },
    {
      "id": 106,
      "sync_id": "obs-106",
      "session_id": "sess-001",
      "type": "pattern",
      "title": "Debounce offline queue flush",
      "content": "Wait 500ms after connectivity returns before flushing queued uploads.",
      "project": "mobile-app",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-07-09T16:00:00Z",
      "updated_at": "2025-07-09T16:00:00Z",
      "pinned": false
    },
    {
      "id": 107,
      "sync_id": "obs-107",
      "session_id": "sess-001",
      "type": "discovery",
      "title": "Static docs build needs clean dist",
      "content": "Remove stale HTML artifacts before publishing the reference pages.",
      "project": "docs-site",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-08-11T12:30:00Z",
      "updated_at": "2025-08-11T12:30:00Z",
      "pinned": false
    },
    {
      "id": 108,
      "sync_id": "obs-108",
      "session_id": "sess-001",
      "type": "knowledge",
      "title": "Deleted scratch note",
      "content": "Should never be imported.",
      "project": "docs-site",
      "scope": "project",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-08-12T12:30:00Z",
      "updated_at": "2025-08-12T12:30:00Z",
      "deleted_at": "2025-08-13T09:00:00Z",
      "pinned": false
    },
    {
      "id": 109,
      "sync_id": "obs-109",
      "session_id": "sess-001",
      "type": "task",
      "title": "Rotate staging TLS certificate",
      "content": "Renew the wildcard staging cert before winter.",
      "scope": "personal",
      "revision_count": 1,
      "duplicate_count": 0,
      "created_at": "2025-09-01T10:00:00Z",
      "updated_at": "2025-09-01T10:00:00Z",
      "pinned": false
    }
  ],
  "relations": [
    {
      "sync_id": "rel-1",
      "source_id": "obs-101",
      "target_id": "obs-102",
      "relation": "supersedes",
      "judgment_status": "confirmed",
      "created_at": "2025-03-10T09:20:00Z",
      "updated_at": "2025-03-10T09:20:00Z"
    }
  ]
}"#;

fn write_json(path: &Path, value: &Value) -> TestResult {
    std::fs::write(path, serde_json::to_string_pretty(value)?)?;
    Ok(())
}

fn create_five_drawers(sandbox: &Sandbox) -> TestResult {
    for id in [
        "billing-api",
        "web-store",
        "infra_ops",
        "mobile-app",
        "docs-site",
    ] {
        std::fs::create_dir_all(sandbox.house().join(id))?;
        let added = sandbox
            .kioku(&["admin", "drawer", "add", id, "--path", id])
            .run()?;
        assert_eq!(added.code, 0, "{added:?}");
    }
    Ok(())
}

fn verify_imported_engram(sandbox: &Sandbox, path_str: &str) -> TestResult {
    let applied = sandbox.kioku(&["import", path_str, "--yes"]).run()?;
    assert_eq!(applied.code, 0, "{applied:?}");
    assert!(
        applied.stdout.contains("Imported 7 memories"),
        "{applied:?}"
    );
    assert_eq!(count_memories(sandbox)?, 7);

    let show1 = sandbox.kioku(&["show", "1"]).agent("pat").run()?;
    assert_eq!(show1.code, 0, "{show1:?}");
    assert!(show1.stdout.contains("2025-03-10"), "{show1:?}");
    assert!(show1.stdout.contains("billing-api"), "{show1:?}");
    assert!(show1.stdout.contains("decision"), "{show1:?}");

    let found = sandbox
        .kioku(&["search", "--all", "ephemeral"])
        .agent("pat")
        .run()?;
    assert_eq!(found.code, 0, "{found:?}");
    assert!(
        found.stdout.contains("Keep Redis strictly ephemeral"),
        "{found:?}"
    );

    let again = sandbox.kioku(&["import", path_str, "--yes"]).run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("Imported 0 memories"), "{again:?}");
    assert!(
        again.stdout.contains("Already in Kioku (skipped): 7"),
        "{again:?}"
    );
    assert_eq!(count_memories(sandbox)?, 7);
    Ok(())
}

#[test]
fn engram_end_to_end_five_projects_dry_run_drawer_creation_and_import() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;

    let export_path = sandbox.outside().join("engram-export.json");
    write_json(&export_path, &realistic_engram_export("0.2.0")?)?;
    let path_str = export_path.display().to_string();

    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Source: engram"), "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 7"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (superseded): 1"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (deleted): 1"), "{dry:?}");
    for cmd in [
        "kioku admin drawer add billing-api --path billing-api",
        "kioku admin drawer add web-store --path web-store",
        "kioku admin drawer add infra_ops --path infra_ops",
        "kioku admin drawer add mobile-app --path mobile-app",
        "kioku admin drawer add docs-site --path docs-site",
    ] {
        assert!(
            dry.stdout.contains(cmd),
            "missing {cmd:?} in:\n{}",
            dry.stdout
        );
    }
    assert_eq!(count_memories(&sandbox)?, 0);

    let refused = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    assert_eq!(count_memories(&sandbox)?, 0);

    create_five_drawers(&sandbox)?;

    let dry2 = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry2.code, 0, "{dry2:?}");
    assert!(
        !dry2.stdout.contains("Projects without a Kioku drawer"),
        "{dry2:?}"
    );
    assert!(dry2.stdout.contains("web-store: 2"), "{dry2:?}");
    assert!(dry2.stdout.contains("billing-api: 1"), "{dry2:?}");
    assert!(dry2.stdout.contains("home: 1"), "{dry2:?}");

    verify_imported_engram(&sandbox, &path_str)
}

#[test]
fn engram_accepts_0_1_0_refuses_unknown_version_and_supports_to_home() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    // Unknown version refused with 0 rows.
    let bad = sandbox.outside().join("engram-v9.json");
    write_json(&bad, &realistic_engram_export("9.0.0")?)?;
    let refused = sandbox
        .kioku(&["import", &bad.display().to_string(), "--to-home", "--yes"])
        .run()?;
    assert_ne!(refused.code, 0, "{refused:?}");
    assert!(refused.all().contains("9.0.0"), "{refused:?}");
    assert_eq!(count_memories(&sandbox)?, 0);

    // Version 0.1.0 accepted with --to-home.
    let v01 = sandbox.outside().join("engram-v01.json");
    write_json(&v01, &realistic_engram_export("0.1.0")?)?;
    let ok = sandbox
        .kioku(&["import", &v01.display().to_string(), "--to-home", "--yes"])
        .run()?;
    assert_eq!(ok.code, 0, "{ok:?}");
    assert!(ok.stdout.contains("Imported 7 memories"), "{ok:?}");
    assert!(ok.stdout.contains("home: 7"), "{ok:?}");
    assert_eq!(count_memories(&sandbox)?, 7);

    Ok(())
}

#[test]
fn engram_empty_title_falls_back_to_first_content_line() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let file = sandbox.outside().join("engram-empty-title.json");
    std::fs::write(
        &file,
        r#"{
  "version": "0.2.0",
  "exported_at": "2026-12-18 21:00:00",
  "sessions": [],
  "observations": [
    {
      "id": 10,
      "type": "note",
      "title": "",
      "content": "Fallback title line\nMore details on line two.",
      "created_at": "2025-06-01 10:00:00"
    }
  ],
  "prompts": []
}"#,
    )?;

    let out = sandbox
        .kioku(&["import", &file.display().to_string(), "--yes"])
        .run()?;
    assert_eq!(out.code, 0, "{out:?}");
    let shown = sandbox.kioku(&["show", "1"]).agent("pat").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert!(
        shown.stdout.contains("title: Fallback title line"),
        "{shown:?}"
    );
    Ok(())
}
