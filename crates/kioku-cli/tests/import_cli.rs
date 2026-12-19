//! Integration tests for `kioku import` with the native `kioku-import.jsonl` format.

#[path = "support/harness.rs"]
mod harness;

use harness::{Sandbox, TestResult};
use std::fmt::Write as _;
use std::path::Path;

fn count_memories(sandbox: &Sandbox) -> Result<i64, Box<dyn std::error::Error>> {
    let raw = sandbox.raw()?;
    Ok(raw.query_row("SELECT count(*) FROM memory", [], |r| r.get(0))?)
}

fn write_file(path: &Path, content: &[u8]) -> TestResult {
    std::fs::write(path, content)?;
    Ok(())
}

#[test]
fn dry_run_apply_dates_idempotency_and_supersede() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    sandbox.add_drawer("billing", "projects/billing")?;

    let file = sandbox.outside().join("export.jsonl");
    let content = concat!(
        "\u{feff}{\"kioku_import\":1,\"source\":\"custom-mem\"}\n",
        "{\"id\":\"m1\",\"kind\":\"decision\",\"title\":\"Use WAL mode\",\"body\":\"SQLite runs in WAL mode.\",\"created_at\":\"2024-05-10T08:15:00Z\",\"project\":\"billing\"}\n",
        "{\"id\":\"m2\",\"kind\":\"lesson\",\"title\":\"Check backups\",\"body\":\"Verify restores monthly.\",\"created_at\":\"2024-06-01 12:00:00\"}\n",
        "{\"id\":\"m3\",\"kind\":\"knowledge\",\"title\":\"Old replaced\",\"body\":\"Should skip\",\"state\":\"superseded\"}\n",
        "{\"id\":\"m4\",\"kind\":\"knowledge\",\"title\":\"Deleted item\",\"body\":\"Should skip\",\"deleted\":true}\n",
    );
    write_file(&file, content.as_bytes())?;
    let path_str = file.display().to_string();

    // Default is dry-run: writes nothing.
    let dry = sandbox.kioku(&["import", &path_str]).agent("ana").run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Dry run"), "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 2"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (superseded): 1"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (deleted): 1"), "{dry:?}");
    assert_eq!(count_memories(&sandbox)?, 0);

    // Real import with --yes (works even without KIOKU_AGENT by defaulting to the owner, or with agent).
    let yes = sandbox
        .kioku(&["import", &path_str, "--yes"])
        .agent("ana")
        .run()?;
    assert_eq!(yes.code, 0, "{yes:?}");
    assert!(yes.stdout.contains("Imported 2 memories"), "{yes:?}");
    assert_eq!(count_memories(&sandbox)?, 2);

    // Original dates preserved and searchable.
    let show1 = sandbox.kioku(&["show", "1"]).agent("ana").run()?;
    assert_eq!(show1.code, 0, "{show1:?}");
    assert!(show1.stdout.contains("2024-05-10"), "{show1:?}");
    assert!(show1.stdout.contains("billing"), "{show1:?}");

    let found = sandbox
        .kioku(&["search", "--all", "backups"])
        .agent("ana")
        .run()?;
    assert_eq!(found.code, 0, "{found:?}");
    assert!(found.stdout.contains("Check backups"), "{found:?}");

    // Re-importing is idempotent.
    let again = sandbox
        .kioku(&["import", &path_str, "--yes"])
        .agent("ana")
        .run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("Imported 0 memories"), "{again:?}");
    assert!(
        again.stdout.contains("Already in Kioku (skipped): 2"),
        "{again:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 2);

    // Superseding an imported memory and re-importing still skips it.
    let sup = sandbox
        .kioku(&[
            "supersede",
            "1",
            "--reason",
            "added busy timeout",
            "Use WAL mode with busy timeout",
            "SQLite runs in WAL mode with 10s busy timeout.",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(sup.code, 0, "{sup:?}");
    assert_eq!(count_memories(&sandbox)?, 3);

    let after_sup = sandbox
        .kioku(&["import", &path_str, "--yes"])
        .agent("ana")
        .run()?;
    assert_eq!(after_sup.code, 0, "{after_sup:?}");
    assert!(
        after_sup.stdout.contains("Imported 0 memories"),
        "{after_sup:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 3);

    Ok(())
}

#[test]
fn unmapped_projects_show_drawer_commands_and_refuse_yes_until_resolved() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;

    let file = sandbox.outside().join("projects.jsonl");
    let content = concat!(
        "{\"kioku_import\":1,\"source\":\"custom\"}\n",
        "{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"Alpha note\",\"body\":\"Alpha body\",\"created_at\":\"2025-01-01\",\"project\":\"Alpha-App\"}\n",
        "{\"id\":\"2\",\"kind\":\"knowledge\",\"title\":\"Alpha two\",\"body\":\"Alpha body two\",\"created_at\":\"2025-01-02\",\"project\":\"Alpha-App\"}\n",
        "{\"id\":\"3\",\"kind\":\"knowledge\",\"title\":\"Beta note\",\"body\":\"Beta body\",\"created_at\":\"2025-01-03\",\"project\":\"beta_svc\"}\n",
    );
    write_file(&file, content.as_bytes())?;
    let path_str = file.display().to_string();

    // Dry-run lists unmapped projects with exact `kioku admin drawer add` commands.
    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(
        dry.stdout
            .contains("kioku admin drawer add alpha-app --path alpha-app"),
        "{dry:?}"
    );
    assert!(
        dry.stdout
            .contains("kioku admin drawer add beta_svc --path beta_svc"),
        "{dry:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 0);

    // --yes without --to-home or --drawer refuses, writes 0 rows, and repeats the commands.
    let refused = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(refused.code, 1, "{refused:?}");
    let combined = refused.all();
    assert!(
        combined.contains("kioku admin drawer add alpha-app --path alpha-app"),
        "{refused:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 0);

    // Creating the drawers with the printed commands makes dry-run place each memory in its drawer.
    std::fs::create_dir_all(sandbox.house().join("alpha-app"))?;
    std::fs::create_dir_all(sandbox.house().join("beta_svc"))?;
    assert_eq!(
        sandbox
            .kioku(&["admin", "drawer", "add", "alpha-app", "--path", "alpha-app"])
            .run()?
            .code,
        0
    );
    assert_eq!(
        sandbox
            .kioku(&["admin", "drawer", "add", "beta_svc", "--path", "beta_svc"])
            .run()?
            .code,
        0
    );

    let dry2 = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry2.code, 0, "{dry2:?}");
    assert!(dry2.stdout.contains("alpha-app: 2"), "{dry2:?}");
    assert!(dry2.stdout.contains("beta_svc: 1"), "{dry2:?}");
    assert!(
        !dry2.stdout.contains("Projects without a Kioku drawer"),
        "{dry2:?}"
    );

    let imported = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(imported.code, 0, "{imported:?}");
    assert_eq!(count_memories(&sandbox)?, 3);

    // Also test --to-home in a fresh house without creating drawers.
    let sandbox2 = Sandbox::new()?;
    sandbox2.open_house("pat", &[])?;
    let to_home = sandbox2
        .kioku(&["import", &path_str, "--to-home", "--yes"])
        .run()?;
    assert_eq!(to_home.code, 0, "{to_home:?}");
    assert_eq!(count_memories(&sandbox2)?, 3);
    assert!(to_home.stdout.contains("home: 3"), "{to_home:?}");

    // And --drawer home in another fresh house.
    let sandbox3 = Sandbox::new()?;
    sandbox3.open_house("pat", &[])?;
    let forced = sandbox3
        .kioku(&["import", &path_str, "--drawer", "home", "--yes"])
        .run()?;
    assert_eq!(forced.code, 0, "{forced:?}");
    assert_eq!(count_memories(&sandbox3)?, 3);

    Ok(())
}

#[test]
fn invalid_files_and_bad_records_write_zero_rows() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let dir = sandbox.outside();

    // Missing file.
    let missing = sandbox
        .kioku(&[
            "import",
            &dir.join("missing.jsonl").display().to_string(),
            "--yes",
        ])
        .run()?;
    assert_ne!(missing.code, 0);

    // Empty file.
    let empty = dir.join("empty.jsonl");
    write_file(&empty, b"")?;
    assert_ne!(
        sandbox
            .kioku(&["import", &empty.display().to_string(), "--yes"])
            .run()?
            .code,
        0
    );

    // Binary / non-UTF-8 file.
    let bin = dir.join("binary.bin");
    write_file(&bin, &[0xff, 0xfe, 0x00, 0x01, 0x80])?;
    assert_ne!(
        sandbox
            .kioku(&["import", &bin.display().to_string(), "--yes"])
            .run()?
            .code,
        0
    );

    // Truncated JSON.
    let trunc = dir.join("trunc.jsonl");
    write_file(
        &trunc,
        b"{\"kioku_import\":1,\"source\":\"x\"}\n{\"id\":\"1\",\"title\":\"ok\"",
    )?;
    let trunc_out = sandbox
        .kioku(&["import", &trunc.display().to_string(), "--yes"])
        .run()?;
    assert_ne!(trunc_out.code, 0);
    assert!(trunc_out.all().contains("line 2"), "{trunc_out:?}");

    // Malformed line mid-file reports line number.
    let mid = dir.join("mid.jsonl");
    write_file(
        &mid,
        concat!(
            "{\"kioku_import\":1,\"source\":\"x\"}\n",
            "{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"Good\",\"body\":\"Body\"}\n",
            "{not valid json}\n",
        )
        .as_bytes(),
    )?;
    let mid_out = sandbox
        .kioku(&["import", &mid.display().to_string(), "--yes"])
        .run()?;
    assert_ne!(mid_out.code, 0);
    assert!(mid_out.all().contains("line 3"), "{mid_out:?}");

    // Unknown version.
    let ver = dir.join("ver.jsonl");
    write_file(&ver, b"{\"kioku_import\":99,\"source\":\"x\"}\n")?;
    assert_ne!(
        sandbox
            .kioku(&["import", &ver.display().to_string(), "--yes"])
            .run()?
            .code,
        0
    );

    // Zero rows were written across file-level errors.
    assert_eq!(count_memories(&sandbox)?, 0);
    Ok(())
}

#[test]
fn invalid_records_caps_and_zero_time_are_handled_safely() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &["ana"])?;
    let dir = sandbox.outside();

    // Ambiguous date, future date, oversized title/body, duplicate id.
    let long_title = "t".repeat(1_001);
    let long_body = "b".repeat(500_001);
    let bad_cases = [
        ("ambig", "{\"kioku_import\":1,\"source\":\"x\"}\n{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"A\",\"body\":\"B\",\"created_at\":\"12/10/2025\"}\n".to_owned()),
        ("future", "{\"kioku_import\":1,\"source\":\"x\"}\n{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"A\",\"body\":\"B\",\"created_at\":\"2099-01-01T00:00:00Z\"}\n".to_owned()),
        ("title", format!("{{\"kioku_import\":1,\"source\":\"x\"}}\n{{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"{long_title}\",\"body\":\"B\"}}\n")),
        ("body", format!("{{\"kioku_import\":1,\"source\":\"x\"}}\n{{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"A\",\"body\":\"{long_body}\"}}\n")),
        ("dup", "{\"kioku_import\":1,\"source\":\"x\"}\n{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"A\",\"body\":\"B\"}\n{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"C\",\"body\":\"D\"}\n".to_owned()),
    ];
    for (name, text) in bad_cases {
        let p = dir.join(format!("{name}.jsonl"));
        write_file(&p, text.as_bytes())?;
        let out = sandbox
            .kioku(&["import", &p.display().to_string(), "--yes"])
            .run()?;
        assert_ne!(out.code, 0, "expected failure for {name}: {out:?}");
    }

    // Unknown drawer and max-records cap.
    let ok_file = dir.join("ok.jsonl");
    write_file(
        &ok_file,
        "{\"kioku_import\":1,\"source\":\"x\"}\n{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"A\",\"body\":\"B\"}\n{\"id\":\"2\",\"kind\":\"knowledge\",\"title\":\"C\",\"body\":\"D\"}\n".as_bytes(),
    )?;
    assert_ne!(
        sandbox
            .kioku(&[
                "import",
                &ok_file.display().to_string(),
                "--drawer",
                "ghost",
                "--yes"
            ])
            .run()?
            .code,
        0
    );
    assert_ne!(
        sandbox
            .kioku(&[
                "import",
                &ok_file.display().to_string(),
                "--max-records",
                "1",
                "--yes"
            ])
            .run()?
            .code,
        0
    );

    // kioku save still refuses date flags.
    let save_dated = sandbox
        .kioku(&[
            "save",
            "--kind",
            "knowledge",
            "--created-at",
            "2024-01-01",
            "T",
            "B",
        ])
        .agent("ana")
        .run()?;
    assert_eq!(save_dated.code, 2, "{save_dated:?}");

    // Zero rows were written across all rejected cases.
    assert_eq!(count_memories(&sandbox)?, 0);

    // Zero time 0001-01-01 warns dated today and succeeds.
    let zero_file = dir.join("zero.jsonl");
    write_file(
        &zero_file,
        "{\"kioku_import\":1,\"source\":\"x\"}\n{\"id\":\"z1\",\"kind\":\"knowledge\",\"title\":\"Zero date\",\"body\":\"Dated today\",\"created_at\":\"0001-01-01T00:00:00Z\"}\n".as_bytes(),
    )?;
    let zero_out = sandbox
        .kioku(&["import", &zero_file.display().to_string(), "--yes"])
        .run()?;
    assert_eq!(zero_out.code, 0, "{zero_out:?}");
    assert!(zero_out.stdout.contains("dated today"), "{zero_out:?}");
    assert_eq!(count_memories(&sandbox)?, 1);

    Ok(())
}

#[test]
fn ten_thousand_memories_import_in_one_transaction_and_stay_idempotent() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let file = sandbox.outside().join("ten_k.jsonl");
    let mut buf = String::with_capacity(1_400_000);
    buf.push_str("{\"kioku_import\":1,\"source\":\"scale\"}\n");
    for i in 1..=10_000_u32 {
        writeln!(
            buf,
            "{{\"id\":\"{i}\",\"kind\":\"knowledge\",\"title\":\"Memory number {i}\",\"body\":\"Body of memory {i} for scale check.\",\"created_at\":\"2025-06-01T10:00:00Z\"}}"
        )?;
    }
    write_file(&file, buf.as_bytes())?;
    let path_str = file.display().to_string();

    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 10000"), "{dry:?}");
    assert_eq!(count_memories(&sandbox)?, 0);

    let applied = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(applied.code, 0, "{applied:?}");
    assert!(
        applied.stdout.contains("Imported 10000 memories"),
        "{applied:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 10_000);

    let again = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(again.code, 0, "{again:?}");
    assert!(again.stdout.contains("Imported 0 memories"), "{again:?}");
    assert!(
        again.stdout.contains("Already in Kioku (skipped): 10000"),
        "{again:?}"
    );
    assert_eq!(count_memories(&sandbox)?, 10_000);

    Ok(())
}

#[test]
fn dry_run_leaves_house_folder_untouched() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;
    let kioku_dir = sandbox.root().join("house").join(".kioku");
    let last_check = kioku_dir.join("last-check");
    if last_check.exists() {
        std::fs::remove_file(&last_check)?;
    }

    let file = sandbox.outside().join("one.jsonl");
    write_file(
        &file,
        b"{\"kioku_import\":1,\"source\":\"notes\"}\n{\"id\":\"n1\",\"kind\":\"knowledge\",\"title\":\"T\",\"body\":\"B\"}\n",
    )?;
    let db_before = std::fs::read(kioku_dir.join("kioku.db"))?;

    let dry = sandbox
        .kioku(&["import", &file.display().to_string()])
        .run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 1"), "{dry:?}");
    assert!(
        !last_check.exists(),
        "dry-run must not write .kioku/last-check"
    );
    let db_after = std::fs::read(kioku_dir.join("kioku.db"))?;
    assert_eq!(db_before, db_after, "dry-run must not modify kioku.db");
    Ok(())
}

#[test]
fn home_drawer_named_casa_is_used_and_named_in_reports() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;
    let raw = sandbox.raw()?;
    raw.pragma_update(None, "foreign_keys", false)?;
    raw.execute_batch(
        "DROP TRIGGER drawer_keep;
         UPDATE drawer SET id = 'casa', name = 'Casa' WHERE class = 'home';",
    )?;
    raw.pragma_update(None, "foreign_keys", true)?;
    drop(raw);

    let file = sandbox.outside().join("casa.jsonl");
    write_file(
        &file,
        concat!(
            "{\"kioku_import\":1,\"source\":\"notes\"}\n",
            "{\"id\":\"c1\",\"kind\":\"knowledge\",\"title\":\"Root note\",\"body\":\"No project\"}\n",
            "{\"id\":\"c2\",\"kind\":\"knowledge\",\"title\":\"Other proj\",\"body\":\"Needs drawer\",\"project\":\"shop\"}\n",
        )
        .as_bytes(),
    )?;
    let path_str = file.display().to_string();

    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("casa: 1"), "{dry:?}");
    assert!(
        dry.stdout.contains(
            "or pass --to-home (or --drawer casa) to put unmapped projects in the casa drawer."
        ),
        "{dry:?}"
    );

    let applied = sandbox
        .kioku(&["import", &path_str, "--to-home", "--yes"])
        .run()?;
    assert_eq!(applied.code, 0, "{applied:?}");
    assert!(applied.stdout.contains("casa: 2"), "{applied:?}");
    Ok(())
}

#[test]
fn path_like_projects_never_match_drawers_and_colliding_suggestions_are_grouped() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;
    sandbox.add_drawer("project", "projects/project")?;

    let file = sandbox.outside().join("tricky_projects.jsonl");
    write_file(
        &file,
        concat!(
            "{\"kioku_import\":1,\"source\":\"notes\"}\n",
            "{\"id\":\"p1\",\"kind\":\"knowledge\",\"title\":\"T1\",\"body\":\"B1\",\"project\":\"../home\"}\n",
            "{\"id\":\"p2\",\"kind\":\"knowledge\",\"title\":\"T2\",\"body\":\"B2\",\"project\":\"../../\"}\n",
            "{\"id\":\"p3\",\"kind\":\"knowledge\",\"title\":\"T3\",\"body\":\"B3\",\"project\":\"foo/bar\"}\n",
            "{\"id\":\"p4\",\"kind\":\"knowledge\",\"title\":\"T4\",\"body\":\"B4\",\"project\":\"a\\\\b\"}\n",
            "{\"id\":\"p5\",\"kind\":\"knowledge\",\"title\":\"T5\",\"body\":\"B5\",\"project\":\"My-Shop\"}\n",
            "{\"id\":\"p6\",\"kind\":\"knowledge\",\"title\":\"T6\",\"body\":\"B6\",\"project\":\"my-shop\"}\n",
            "{\"id\":\"p7\",\"kind\":\"knowledge\",\"title\":\"T7\",\"body\":\"B7\",\"project\":\"My Shop\"}\n",
        )
        .as_bytes(),
    )?;
    let path_str = file.display().to_string();

    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    // None of ../home or ../../ may route silently into home or project.
    assert!(!dry.stdout.contains("Target drawers:"), "{dry:?}");
    assert!(
        dry.stdout.contains("Projects without a Kioku drawer:"),
        "{dry:?}"
    );
    assert!(dry.stdout.contains("../home"), "{dry:?}");
    assert!(dry.stdout.contains("../../"), "{dry:?}");
    assert!(dry.stdout.contains("foo/bar"), "{dry:?}");
    assert!(dry.stdout.contains("a\\\\b"), "{dry:?}");
    assert!(
        dry.stdout
            .contains("My Shop (1 memory) -> pass --drawer <id> or --to-home"),
        "{dry:?}"
    );
    // Path-like projects ask for --drawer or --to-home rather than emitting drawer add commands.
    assert!(!dry.stdout.contains("drawer add home"), "{dry:?}");
    assert!(!dry.stdout.contains("drawer add project"), "{dry:?}");
    assert!(!dry.stdout.contains("drawer add foo-bar"), "{dry:?}");
    // Colliding suggestions (My-Shop and my-shop) emit a single drawer add command together.
    assert_eq!(
        dry.stdout
            .matches("kioku admin drawer add my-shop --path my-shop")
            .count(),
        1,
        "{dry:?}"
    );
    assert!(
        dry.stdout.contains("My-Shop (1 memory), my-shop (1 memory) -> kioku admin drawer add my-shop --path my-shop"),
        "{dry:?}"
    );
    Ok(())
}

#[test]
fn oversized_and_non_regular_files_are_refused_while_symlinks_are_followed() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    // File over 100 MiB is refused by size limit before reading its contents.
    let huge = sandbox.outside().join("over-100mib.jsonl");
    let f = std::fs::File::create(&huge)?;
    f.set_len(
        100_u64
            .saturating_mul(1024)
            .saturating_mul(1024)
            .saturating_add(1),
    )?;
    drop(f);
    let huge_out = sandbox
        .kioku(&["import", &huge.display().to_string()])
        .run()?;
    assert_ne!(huge_out.code, 0, "{huge_out:?}");
    assert!(
        huge_out.all().contains("100 MiB"),
        "expected 100 MiB size refusal, got: {huge_out:?}"
    );

    // Directory is refused as non-regular file.
    let dir_out = sandbox
        .kioku(&["import", &sandbox.outside().display().to_string()])
        .run()?;
    assert_ne!(dir_out.code, 0, "{dir_out:?}");
    assert!(dir_out.all().contains("regular file"), "{dir_out:?}");

    #[cfg(unix)]
    {
        // Character device (/dev/zero) is refused immediately without blocking or reading.
        let dev_out = sandbox.kioku(&["import", "/dev/zero"]).run()?;
        assert_ne!(dev_out.code, 0, "{dev_out:?}");
        assert!(dev_out.all().contains("regular file"), "{dev_out:?}");

        // Valid symlink to a regular file is followed cleanly.
        let target = sandbox.outside().join("real.jsonl");
        write_file(
            &target,
            b"{\"kioku_import\":1,\"source\":\"notes\"}\n{\"id\":\"s1\",\"kind\":\"knowledge\",\"title\":\"T\",\"body\":\"B\"}\n",
        )?;
        let link = sandbox.outside().join("link.jsonl");
        std::os::unix::fs::symlink(&target, &link)?;
        let link_out = sandbox
            .kioku(&["import", &link.display().to_string()])
            .run()?;
        assert_eq!(link_out.code, 0, "{link_out:?}");
        assert!(
            link_out.stdout.contains("Ready to import: 1"),
            "{link_out:?}"
        );
    }
    Ok(())
}

#[test]
fn state_deleted_from_agent_guide_is_skipped_and_applied_reports_memory_ids() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let file = sandbox.outside().join("guide.jsonl");
    write_file(
        &file,
        concat!(
            "{\"kioku_import\":1,\"source\":\"mem0\",\"exported_at\":\"2026-11-20T12:00:00Z\"}\n",
            "{\"id\":\"m-901\",\"kind\":\"decision\",\"title\":\"Service uses port 4417\",\"body\":\"Port 4417 avoids 8080.\",\"created_at\":\"2026-11-12T09:15:00Z\"}\n",
            "{\"id\":\"m-902\",\"kind\":\"knowledge\",\"title\":\"Deleted record\",\"body\":\"Should skip.\",\"state\":\"deleted\"}\n",
        )
        .as_bytes(),
    )?;
    let path_str = file.display().to_string();

    let dry = sandbox.kioku(&["import", &path_str]).run()?;
    assert_eq!(dry.code, 0, "{dry:?}");
    assert!(dry.stdout.contains("Ready to import: 1"), "{dry:?}");
    assert!(dry.stdout.contains("Skipped (deleted): 1"), "{dry:?}");

    let applied = sandbox.kioku(&["import", &path_str, "--yes"]).run()?;
    assert_eq!(applied.code, 0, "{applied:?}");
    assert!(applied.stdout.contains("#1"), "{applied:?}");

    let found = sandbox
        .kioku(&["search", "--all", "4417"])
        .agent("pat")
        .run()?;
    assert_eq!(found.code, 0, "{found:?}");
    assert!(found.stdout.contains("Service uses port 4417"), "{found:?}");

    let shown = sandbox.kioku(&["show", "1"]).agent("pat").run()?;
    assert_eq!(shown.code, 0, "{shown:?}");
    assert!(
        shown.stdout.contains("2026-11-12T09:15:00.000Z"),
        "{shown:?}"
    );
    Ok(())
}

#[test]
fn validation_errors_name_the_line_and_record() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    let mut content = String::from("{\"kioku_import\":1,\"source\":\"notes\"}\n");
    for i in 1..=4_u32 {
        writeln!(
            content,
            "{{\"id\":\"r-{i}\",\"kind\":\"knowledge\",\"title\":\"T{i}\",\"body\":\"B{i}\",\"created_at\":\"2025-01-01T00:00:00Z\"}}"
        )?;
    }
    content.push_str(
        "{\"id\":\"r-5\",\"kind\":\"knowledge\",\"title\":\"Bad date\",\"body\":\"B5\",\"created_at\":\"12/10/2025\"}\n",
    );
    let bad_date_file = sandbox.outside().join("bad-date-line6.jsonl");
    write_file(&bad_date_file, content.as_bytes())?;

    let out = sandbox
        .kioku(&["import", &bad_date_file.display().to_string(), "--yes"])
        .run()?;
    assert_ne!(out.code, 0, "{out:?}");
    let err = out.all();
    assert!(err.contains("line 6"), "{out:?}");
    assert!(err.contains("record #5"), "{out:?}");
    assert!(err.contains("notes:r-5"), "{out:?}");

    let huge_body_file = sandbox.outside().join("huge-body-line2.jsonl");
    let big = format!(
        "{{\"kioku_import\":1,\"source\":\"notes\"}}\n{{\"id\":\"big-1\",\"kind\":\"knowledge\",\"title\":\"Big\",\"body\":\"{}\"}}\n",
        "x".repeat(500_001)
    );
    write_file(&huge_body_file, big.as_bytes())?;
    let out2 = sandbox
        .kioku(&["import", &huge_body_file.display().to_string(), "--yes"])
        .run()?;
    assert_ne!(out2.code, 0, "{out2:?}");
    let err2 = out2.all();
    assert!(err2.contains("line 2"), "{out2:?}");
    assert!(err2.contains("notes:big-1"), "{out2:?}");
    assert_eq!(count_memories(&sandbox)?, 0);
    Ok(())
}

#[test]
fn jsonl_validates_header_source_numeric_id_and_required_kind() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.open_house("pat", &[])?;

    for (name, content, expected) in [
        (
            "colon-source.jsonl",
            "{\"kioku_import\":1,\"source\":\"a:b\"}\n{\"id\":\"1\",\"kind\":\"knowledge\",\"title\":\"T\",\"body\":\"B\"}\n",
            "line 1",
        ),
        (
            "neg-id.jsonl",
            "{\"kioku_import\":1,\"source\":\"notes\"}\n{\"id\":-5,\"kind\":\"knowledge\",\"title\":\"T\",\"body\":\"B\"}\n",
            "line 2",
        ),
        (
            "float-id.jsonl",
            "{\"kioku_import\":1,\"source\":\"notes\"}\n{\"id\":1.5,\"kind\":\"knowledge\",\"title\":\"T\",\"body\":\"B\"}\n",
            "line 2",
        ),
        (
            "missing-kind.jsonl",
            "{\"kioku_import\":1,\"source\":\"notes\"}\n{\"id\":\"1\",\"title\":\"T\",\"body\":\"B\"}\n",
            "line 2",
        ),
    ] {
        let file = sandbox.outside().join(name);
        write_file(&file, content.as_bytes())?;
        let out = sandbox
            .kioku(&["import", &file.display().to_string(), "--yes"])
            .run()?;
        assert_ne!(out.code, 0, "{name} should fail: {out:?}");
        assert!(
            out.all().contains(expected),
            "{name} should name {expected}: {out:?}"
        );
    }
    assert_eq!(count_memories(&sandbox)?, 0);
    Ok(())
}
