//! Core import engine: dry-run planning, single-transaction apply, idempotency, drawer mapping, and validation.

#[path = "support/house.rs"]
mod house;

use house::{Temp, TestResult};
use kioku_core::{
    AgentKind, DrawerChoice, ImportItem, ImportOptions, Kind, NewMemory, Replacement, Scope, Search,
};

fn item(
    origin: &str,
    title: &str,
    body: &str,
    created_at: Option<&str>,
    project: Option<&str>,
) -> ImportItem {
    ImportItem {
        origin: origin.to_owned(),
        kind: Kind::Knowledge,
        title: title.to_owned(),
        body: body.to_owned(),
        created_at: created_at.map(str::to_owned),
        project: project.map(str::to_owned),
        source_line: None,
    }
}

#[test]
fn plan_is_read_only_and_apply_preserves_dates_and_is_idempotent() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_drawer("billing", "projects/billing", Some("Billing"))?;
    store.add_alias("billing", "billing-api")?;

    let items = vec![
        item(
            "engram:101",
            "Retry webhook deliveries",
            "Use exponential backoff up to five attempts.",
            Some("2025-03-14 09:20:30"),
            Some("billing"),
        ),
        item(
            "engram:102",
            "Keep invoice numbers gapless",
            "Sequence is assigned inside the accounting transaction.",
            Some("2025-04-01T14:00:00+02:00"),
            Some("Billing-API"),
        ),
        item(
            "engram:103",
            "General house note",
            "Backups run nightly.",
            None,
            None,
        ),
    ];
    let opts = ImportOptions::default();

    let plan = store.plan_import("ana", &items, &opts)?;
    assert_eq!(plan.to_import, 3);
    assert_eq!(plan.already_present, 0);
    assert_eq!(plan.dated_today, 1);
    assert!(plan.unmapped_projects.is_empty());

    // Dry-run wrote nothing.
    let conn = temp.raw()?;
    let count_before: i64 = conn.query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?;
    assert_eq!(count_before, 1);

    let applied = store.apply_import("ana", &items, &opts)?;
    assert_eq!(applied.imported, 3);
    assert_eq!(applied.skipped_existing, 0);
    assert_eq!(applied.dated_today, 1);

    let first_id = applied.first_id.expect("first id");
    let m1 = store.view("ana", first_id)?;
    assert_eq!(m1.drawer, "billing");
    assert_eq!(m1.created_at, "2025-03-14T09:20:30.000Z");
    assert_eq!(m1.origin.as_deref(), Some("engram:101"));

    let m2 = store.view("ana", first_id.saturating_add(1))?;
    assert_eq!(m2.drawer, "billing");
    assert_eq!(m2.created_at, "2025-04-01T12:00:00.000Z");

    // Searchable immediately via FTS5.
    let query_terms = vec!["gapless".to_owned()];
    let found = store.search(
        "ana",
        &Search {
            terms: &query_terms,
            scope: Scope::All,
            task: None,
            limit: 10,
            archived: false,
        },
    )?;
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits.first().map(|h| h.id), Some(m2.id));

    // Re-importing the exact same items skips all of them.
    let again = store.apply_import("ana", &items, &opts)?;
    assert_eq!(again.imported, 0);
    assert_eq!(again.skipped_existing, 3);

    // Superseding an imported memory and re-importing still skips it (no duplicate).
    store.supersede(
        "ana",
        &Replacement {
            numbers: &[m1.id],
            reason: "backoff changed to ten attempts",
            kind: Some(Kind::Decision),
            title: "Retry webhook deliveries up to ten times",
            body: "Updated retry budget.",
            commit: None,
        },
    )?;
    let after_supersede = store.apply_import("ana", &items, &opts)?;
    assert_eq!(after_supersede.imported, 0);
    assert_eq!(after_supersede.skipped_existing, 3);

    // Another agent importing the same export in the same house skips all of them too.
    let by_other_agent = store.apply_import("pat", &items, &opts)?;
    assert_eq!(by_other_agent.imported, 0);
    assert_eq!(by_other_agent.skipped_existing, 3);

    Ok(())
}

#[test]
fn unmapped_projects_are_reported_and_refuse_apply_unless_explicitly_routed() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_drawer("web", "projects/web", None)?;

    let items = vec![
        item(
            "engram:1",
            "Web note",
            "CSS grid layout.",
            Some("2025-01-01"),
            Some("web"),
        ),
        item(
            "engram:2",
            "Shop A",
            "Inventory sync.",
            Some("2025-01-02"),
            Some("My-Shop"),
        ),
        item(
            "engram:3",
            "Shop B",
            "Order queue.",
            Some("2025-01-03"),
            Some("My-Shop"),
        ),
        item(
            "engram:4",
            "API note",
            "Rate limits.",
            Some("2025-01-04"),
            Some("payments_v2"),
        ),
    ];

    let plan = store.plan_import("ana", &items, &ImportOptions::default())?;
    assert_eq!(plan.to_import, 4);
    assert_eq!(plan.unmapped_projects.len(), 2);
    assert_eq!(plan.unmapped_projects[0].project, "My-Shop");
    assert_eq!(
        plan.unmapped_projects[0].suggested_id.as_deref(),
        Some("my-shop")
    );
    assert_eq!(plan.unmapped_projects[0].count, 2);
    assert_eq!(plan.unmapped_projects[1].project, "payments_v2");
    assert_eq!(
        plan.unmapped_projects[1].suggested_id.as_deref(),
        Some("payments_v2")
    );
    assert_eq!(plan.unmapped_projects[1].count, 1);

    // Applying without --to-home or --drawer writes 0 rows and refuses.
    let refused = store.apply_import("ana", &items, &ImportOptions::default());
    assert!(refused.is_err());
    let conn = temp.raw()?;
    let count: i64 = conn.query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?;
    assert_eq!(count, 1);

    // With to_home: true, mapped projects go to their drawer and unmapped go to home.
    let res = store.apply_import(
        "ana",
        &items,
        &ImportOptions {
            drawer: None,
            to_home: true,
        },
    )?;
    assert_eq!(res.imported, 4);
    let first = res.first_id.expect("first");
    assert_eq!(store.view("ana", first)?.drawer, "web");
    assert_eq!(store.view("ana", first.saturating_add(1))?.drawer, "home");
    assert_eq!(store.view("ana", first.saturating_add(3))?.drawer, "home");

    Ok(())
}

#[test]
fn validation_failures_write_zero_rows() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;
    store.add_agent("helper", AgentKind::Worker, false, &[])?;

    let valid = item(
        "engram:10",
        "Good memory",
        "Good body",
        Some("2025-02-02T10:00:00Z"),
        None,
    );

    // Duplicate origin in same file.
    assert!(
        store
            .apply_import(
                "ana",
                &[valid.clone(), valid.clone()],
                &ImportOptions::default()
            )
            .is_err()
    );

    // Oversized title (not truncated).
    let long_title = item(
        "engram:11",
        &"x".repeat(kioku_core::memory::MAX_TITLE_BYTES.saturating_add(1)),
        "Body",
        Some("2025-02-02"),
        None,
    );
    assert!(
        store
            .apply_import(
                "ana",
                &[valid.clone(), long_title],
                &ImportOptions::default()
            )
            .is_err()
    );

    // Oversized body (not truncated).
    let long_body = item(
        "engram:12",
        "Title",
        &"y".repeat(kioku_core::memory::MAX_BODY_BYTES.saturating_add(1)),
        Some("2025-02-02"),
        None,
    );
    assert!(
        store
            .apply_import(
                "ana",
                &[valid.clone(), long_body],
                &ImportOptions::default()
            )
            .is_err()
    );

    // Ambiguous, future, and pre-2000 dates.
    for bad_date in [
        "12/10/2025",
        "2099-05-01T00:00:00Z",
        "1999-12-31T23:59:59Z",
        "2025-02-29",
    ] {
        let bad = item("engram:13", "Bad date", "Body", Some(bad_date), None);
        assert!(
            store
                .apply_import("ana", &[valid.clone(), bad], &ImportOptions::default())
                .is_err(),
            "accepted bad date {bad_date:?}"
        );
    }

    // Unknown explicit drawer.
    assert!(
        store
            .apply_import(
                "ana",
                std::slice::from_ref(&valid),
                &ImportOptions {
                    drawer: Some("nonexistent".to_owned()),
                    to_home: false,
                },
            )
            .is_err()
    );

    // Worker cannot import.
    assert!(
        store
            .apply_import(
                "helper",
                std::slice::from_ref(&valid),
                &ImportOptions::default()
            )
            .is_err()
    );

    // Zero rows were written across all failures.
    let conn = temp.raw()?;
    let count: i64 = conn.query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?;
    assert_eq!(count, 1);

    Ok(())
}

#[test]
fn zero_time_and_existing_cli_engram_origin_are_handled() -> TestResult {
    let temp = Temp::new()?;
    let mut store = temp.house()?;

    // Go zero time (0001-01-01) is accepted as dated today.
    let zero_time = item(
        "engram:14",
        "Go zero time",
        "Fallback to today.",
        Some("0001-01-01T00:00:00Z"),
        None,
    );
    let res = store.apply_import("ana", &[zero_time], &ImportOptions::default())?;
    assert_eq!(res.imported, 1);
    assert_eq!(res.dated_today, 1);

    // Pre-existing live cli memory with origin engram:77 is recognized as already present.
    store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "Saved via cli",
            body: "Already saved earlier",
            commit: None,
            origin: Some("engram:77"),
            task: None,
            allow_alike: true,
        },
    )?;
    let existing_cli = item(
        "engram:77",
        "Same engram 77",
        "Should be skipped without hitting unique constraint",
        Some("2025-01-01"),
        None,
    );
    let res2 = store.apply_import("ana", &[existing_cli], &ImportOptions::default())?;
    assert_eq!(res2.imported, 0);
    assert_eq!(res2.skipped_existing, 1);

    // Pre-existing cli engram:78 that was superseded must also be skipped, never resurrected.
    let old_78 = store.save(
        "ana",
        &NewMemory {
            drawer: DrawerChoice::Named("home"),
            kind: Kind::Knowledge,
            title: "Cache rule v1",
            body: "Old cache ttl was 60 seconds.",
            commit: None,
            origin: Some("engram:78"),
            task: None,
            allow_alike: true,
        },
    )?;
    store.supersede(
        "ana",
        &Replacement {
            numbers: &[old_78.id],
            reason: "ttl increased",
            kind: Some(Kind::Knowledge),
            title: "Cache rule v2",
            body: "New cache ttl is 600 seconds.",
            commit: None,
        },
    )?;
    let superseded_cli = item(
        "engram:78",
        "Cache rule v1",
        "Old cache ttl was 60 seconds.",
        Some("2025-01-01"),
        None,
    );
    let res3 = store.apply_import("ana", &[superseded_cli], &ImportOptions::default())?;
    assert_eq!(res3.imported, 0);
    assert_eq!(res3.skipped_existing, 1);

    Ok(())
}

#[test]
fn home_drawer_is_resolved_by_class_even_when_named_casa() -> TestResult {
    let temp = Temp::new()?;
    let mut created = kioku_core::Store::create(temp.path(), "pat")?;
    created.add_agent("ana", AgentKind::Agent, false, &[])?;
    drop(created);
    let conn = temp.raw()?;
    conn.pragma_update(None, "foreign_keys", false)?;
    conn.execute_batch(
        "DROP TRIGGER drawer_keep;
         UPDATE drawer SET id = 'casa', name = 'Casa' WHERE class = 'home';",
    )?;
    conn.pragma_update(None, "foreign_keys", true)?;
    drop(conn);

    let mut store = kioku_core::Store::open(temp.path())?;
    let items = vec![
        item(
            "notes:1",
            "Loose note",
            "Lands in the home-class drawer.",
            Some("2025-05-01"),
            None,
        ),
        item(
            "notes:2",
            "Unmapped project note",
            "Routes to home-class drawer when to_home is set.",
            Some("2025-05-02"),
            Some("mystery"),
        ),
    ];

    let plan = store.plan_import("ana", &items, &ImportOptions::default())?;
    assert_eq!(plan.to_import, 2);
    assert_eq!(plan.unmapped_projects.len(), 1);
    assert_eq!(plan.by_drawer.len(), 1);
    assert_eq!(plan.by_drawer[0].drawer, "casa");

    let res = store.apply_import(
        "ana",
        &items,
        &ImportOptions {
            drawer: None,
            to_home: true,
        },
    )?;
    assert_eq!(res.imported, 2);
    assert_eq!(
        store.view("ana", res.first_id.expect("first"))?.drawer,
        "casa"
    );
    assert_eq!(
        store.view("ana", res.last_id.expect("last"))?.drawer,
        "casa"
    );
    Ok(())
}
