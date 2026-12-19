//! What counts as work written in the turn: two or more distinct files of one drawer, or a commit; the tools that write
//! and the forms of the terminal that write, read without running them; and what is not read.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use stops::{World, notice, said_nothing};

/// A turn in `forge` whose terminal command is `command`: the notice, when it bounced.
fn after(world: &World, command: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let mut rec = world.rec();
    rec.person("change it").bash(command);
    world.close(Some("bo"), &rec)
}

/// The same with a file written before, so that a command that writes one file more is work and one that writes none
/// is not: this shows a path read where none was written.
fn anchored(world: &World, command: &str) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let mut rec = world.rec();
    rec.person("try it")
        .write(&world.forge.join("anchor.rs"))
        .bash(command);
    world.close(Some("bo"), &rec)
}

fn says(text: &str, names: &[&str]) {
    assert!(text.contains("forge"), "{text}");
    for name in names {
        assert!(text.contains(name), "{name}: {text}");
    }
}

// the tools that write take the path of their own field, and a relative one is joined to the folder of the line and not
// to the one of the input.
#[test]
fn the_tools_that_write_name_one_file_each() -> TestResult {
    let world = World::new()?;
    let (forge, outside) = (&world.forge, world.outside());
    let mut rec = world.rec();
    rec.person("change it")
        .write(&forge.join("gate.rs"))
        .edit(&forge.join("hinge.rs"));
    says(
        &notice(world.close(Some("bo"), &rec)?)?,
        &["gate.rs", "hinge.rs"],
    );
    let mut book = world.rec();
    book.person("change it")
        .tool("NotebookEdit", &serde_json::json!({"notebook_path": forge.join("one.ipynb").display().to_string()}), forge, None)
        .tool("MultiEdit", &serde_json::json!({"file_path": forge.join("two.rs").display().to_string(), "edits": []}), forge, None);
    says(
        &notice(world.close(Some("bo"), &book)?)?,
        &["one.ipynb", "two.rs"],
    );
    let mut relative = world.rec();
    relative
        .person("change it")
        .write_in("src/one.rs", forge)
        .write_in("src/two.rs", forge);
    let found = world.close_with(Some("bo"), &relative, |input| {
        input["cwd"] = serde_json::json!(outside.display().to_string());
    })?;
    says(&notice(found)?, &["one.rs", "two.rs"]);
    let mut same = world.rec();
    same.person("change it")
        .write(&forge.join("gate.rs"))
        .write(&forge.join("gate.rs"))
        .edit(&forge.join("./gate.rs"));
    said_nothing(world.close(Some("bo"), &same)?, "the same file three times")?;
    let mut read = world.rec();
    read.person("look").tool(
        "Read",
        &serde_json::json!({"file_path": "/etc/hostname"}),
        forge,
        None,
    );
    said_nothing(world.close(Some("bo"), &read)?, "only reading")?;
    said_nothing(world.close(Some("bo"), &world.rec())?, "an empty record")?;
    Ok(())
}

// a turn that writes one file is not work, whatever its name and wherever it is; two distinct files are.
#[test]
fn one_file_alone_is_not_work() -> TestResult {
    let world = World::new()?;
    for name in [
        "gate.rs",
        "BRIEF.md",
        "plans/plan.md",
        "jobs/first.rs",
        "notes.txt",
    ] {
        let mut rec = world.rec();
        rec.person("change it").write(&world.forge.join(name));
        said_nothing(world.close(Some("bo"), &rec)?, name)?;
    }
    Ok(())
}

/// Checks that each command writes at least the files named: the notice must say the drawer and the names.
fn each_writes(world: &World, forms: &[(&str, &[&str])]) -> TestResult {
    for (command, names) in forms {
        let found = notice(after(world, command)?).map_err(|e| format!("{command:?}: {e}"))?;
        says(&found, names);
    }
    Ok(())
}

// `sed` in its place: `-i`, `-i<suffix>`, a group of options with an `i`, `--in-place`, and the script given with `-e`.
#[test]
fn sed_in_its_place_writes_its_files() -> TestResult {
    let world = World::new()?;
    each_writes(
        &world,
        &[
            (
                "sed -i 's/a/b/' src/cli.rs src/lib.rs",
                &["cli.rs", "lib.rs"],
            ),
            ("sed -i.bak 's/a/b/' src/cli.rs src/lib.rs", &["cli.rs"]),
            ("sed -Ei 's/a+/b/' src/cli.rs src/lib.rs", &["cli.rs"]),
            (
                "sed --in-place=.orig 's/a/b/' src/cli.rs src/lib.rs",
                &["cli.rs"],
            ),
            (
                "sed -i -e 's/a/b/' -e 's/c/d/' src/cli.rs src/lib.rs",
                &["cli.rs", "lib.rs"],
            ),
            (
                "sed --in-place 's/a/b/' src/cli.rs src/lib.rs",
                &["cli.rs", "lib.rs"],
            ),
        ],
    )
}

// redirections with and without a descriptor, `tee` with its options, and heredocs that open a redirection.
#[test]
fn redirections_tee_and_heredocs_write_their_files() -> TestResult {
    let world = World::new()?;
    each_writes(
        &world,
        &[
            ("echo a > one.rs; echo b > two.rs", &["one.rs", "two.rs"]),
            ("echo a >> one.rs; echo b >| two.rs", &["one.rs", "two.rs"]),
            ("echo a &> one.rs; echo b &>> two.rs", &["one.rs", "two.rs"]),
            ("echo a 2> one.rs; echo b 2>> two.rs", &["one.rs", "two.rs"]),
            ("echo a | tee one.rs two.rs", &["one.rs", "two.rs"]),
            (
                "echo a | tee -a --ignore-interrupts one.rs two.rs",
                &["one.rs", "two.rs"],
            ),
            (
                "cat > one.rs <<'EOF'\nx\nEOF\ncat > two.rs <<EOF\ny\nEOF",
                &["one.rs", "two.rs"],
            ),
            (
                "cat > one.rs <<-\"EOF\"\n\tx\n\tEOF\ncat >> two.rs",
                &["one.rs", "two.rs"],
            ),
        ],
    )
}

fn shell_path(path: &std::path::Path) -> String {
    let raw = path.display().to_string();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('\\', "/")
}

// folders, variables, wrappers, blocks and comments around the command that writes.
#[test]
fn folders_variables_and_wrappers_do_not_hide_a_write() -> TestResult {
    let world = World::new()?;
    let house = shell_path(&world.house());
    let by_path = format!(
        "echo a > {house}/projects/forge/one.rs; echo b > $KIOKU_HOME/projects/forge/two.rs"
    );
    each_writes(
        &world,
        &[
            ("cd src && echo a > one.rs; echo b > two.rs", &["one.rs"]),
            (
                "echo a > one.rs && \\\n echo b > two.rs",
                &["one.rs", "two.rs"],
            ),
            (
                "D=src; echo a > $D/one.rs; echo b > ${D}/two.rs",
                &["one.rs", "two.rs"],
            ),
            (
                "export D=src; echo a > $D/one.rs; echo b > $D/two.rs",
                &["one.rs"],
            ),
            (by_path.as_str(), &["one.rs", "two.rs"]),
            ("sudo -u x tee one.rs two.rs", &["one.rs", "two.rs"]),
            ("env A=1 tee one.rs two.rs", &["one.rs", "two.rs"]),
            ("time nice -n 5 tee one.rs two.rs", &["one.rs", "two.rs"]),
            (
                "if true; then echo a > one.rs; fi; echo b > two.rs",
                &["one.rs", "two.rs"],
            ),
            (
                "echo hi # it's a comment\necho a > one.rs; echo b > two.rs",
                &["one.rs", "two.rs"],
            ),
            (
                "timeout 5 echo a > one.rs; echo b > two.rs",
                &["one.rs", "two.rs"],
            ),
        ],
    )
}

// what is not read is not a path: a file written before shows that no path was added, and no command writes alone.
#[test]
fn what_is_not_read_adds_no_path() -> TestResult {
    let world = World::new()?;
    let quiet = [
        "echo \"a > b.rs\"",
        "echo 'a > b.rs'",
        "echo a \\> b.rs",
        "echo x >&2",
        "echo x >&-",
        "cat < in.txt",
        "cat <<< 'x'",
        "echo x > /dev/null",
        "echo x > /dev/stderr",
        "cat <<'EOF'\nx > b.rs\nEOF",
        "cat <<EOF\nx > b.rs\nEOF",
        "# echo x > b.rs",
        "echo hi # don't > b.rs",
        "echo hi # \"quotes > b.rs",
        "[[ a > b.rs ]]",
        "(( a > b ))",
        "echo > $(date).log",
        "echo > `date`.log",
        "echo > pre$(date)",
        "echo > $UNKNOWN_VARIABLE/b.rs",
        "echo > \"a b.rs\"",
        "echo > *.rs",
        "echo > a?.rs",
        "echo > '{a,b}.rs'",
        "echo > =b.rs",
        "echo >; ls b.rs",
        "sed 's/a/b/' src/a.rs src/b.rs",
        "cp one.rs two.rs",
        "mv one.rs two.rs",
        "touch one.rs two.rs",
        "install a.rs b.rs",
        "dd if=a of=b.rs",
        "perl -pi -e 's/a/b/' one.rs two.rs",
        "awk -i inplace '{print}' one.rs two.rs",
        "patch one.rs two.patch",
        "git apply one.patch",
        "git checkout -- one.rs two.rs",
        "git mv one.rs two.rs",
        "ed one.rs",
        "rsync -a one.rs two.rs",
        "curl -o b.rs http://example.invalid",
        "python3 -c 'open(\"b.rs\", \"w\")'",
        "ssh host \"echo x > b.rs\"",
        "xargs tee b.rs",
        "timeout 5 tee one.rs two.rs",
        "cd - && echo a > b.rs",
        "cd $UNKNOWN_VARIABLE && echo a > b.rs",
        "cd && echo a > b.rs",
        "cat <<< EOF",
    ];
    for command in quiet {
        said_nothing(anchored(&world, command)?, command)?;
    }
    Ok(())
}

// `<<<` is not a heredoc: it does not swallow the lines behind it.
#[test]
fn a_here_string_does_not_swallow_the_lines_behind_it() -> TestResult {
    let world = World::new()?;
    says(
        &notice(anchored(&world, "cat <<< EOF\necho x > two.rs")?)?,
        &["two.rs", "anchor.rs"],
    );
    let mut rec = world.rec();
    rec.person("go")
        .write(&world.forge.join("one.rs"))
        .bash("cat <<< EOF\necho x > two.rs");
    says(
        &notice(world.close(Some("bo"), &rec)?)?,
        &["one.rs", "two.rs"],
    );
    Ok(())
}

// the backslash with the line break is taken out before the commands are cut, and an apostrophe in a comment does not
// open quotes.
#[test]
fn a_continued_line_and_a_comment_are_read_as_the_shell_reads_them() -> TestResult {
    let world = World::new()?;
    says(
        &notice(anchored(&world, "cd src && \\\necho x > two.rs")?)?,
        &["two.rs"],
    );
    says(
        &notice(anchored(&world, "echo hi # it's here\necho x > two.rs")?)?,
        &["two.rs"],
    );
    says(
        &notice(anchored(
            &world,
            "echo hi # say \"this\nenv A=b tee two.rs",
        )?)?,
        &["two.rs"],
    );
    Ok(())
}

// more than 100 levels cannot be read: nothing of it counts and it does not fall; 100 or fewer are read.
#[test]
fn what_nests_deeper_than_a_hundred_levels_counts_for_nothing() -> TestResult {
    let world = World::new()?;
    let body = "echo a > one.rs; echo b > two.rs";
    let deep =
        |open: &str, close: &str, n: usize| format!("{}{body}{}", open.repeat(n), close.repeat(n));
    let quiet = deep("( ", " )", 150);
    said_nothing(after(&world, &quiet)?, "150 levels of groups")?;
    says(&notice(after(&world, &deep("( ", " )", 30))?)?, &["one.rs"]);
    // inside a substitution only the orders of Kioku are looked for: at 30 levels one covers the notice, at 150 it is
    // not seen.
    let order = |n: usize| {
        let mut rec = world.two_in_forge();
        rec.bash(&format!(
            "echo {}kioku close forge-1 --done{}",
            "$(".repeat(n),
            ")".repeat(n)
        ));
        rec
    };
    said_nothing(
        world.close(Some("bo"), &order(30))?,
        "an order at 30 levels",
    )?;
    notice(world.close(Some("bo"), &order(150))?)?;
    let text = format!("echo {}x{}", "(".repeat(500_000), ")".repeat(500_000));
    said_nothing(after(&world, &text)?, "half a million parentheses")?;
    let text = format!("echo {}x{}", "$(".repeat(500_000), ")".repeat(500_000));
    said_nothing(after(&world, &text)?, "half a million substitutions")?;
    Ok(())
}

// a commit is `git` with its options and `commit` as the subcommand, not a dry run, in the folder of `-C`, of the `cd`
// or of the line; it counts for the drawer that holds the folder.
#[test]
fn a_commit_is_a_commit_in_all_its_forms() -> TestResult {
    let world = World::new()?;
    let (forge, quarry) = (shell_path(&world.forge), shell_path(&world.quarry));
    let yes: Vec<(String, &str)> = vec![
        ("git commit -m x".into(), "forge"),
        ("git add -A && git commit -m x".into(), "forge"),
        (format!("git -C {quarry} commit -m x"), "quarry"),
        (
            format!("git -c user.name=a -C {quarry} commit -m x"),
            "quarry",
        ),
        (format!("git --no-pager -C {quarry} commit -m x"), "quarry"),
        (format!("cd {quarry} && git commit -m x"), "quarry"),
        (format!("cd {quarry}\ngit commit -m x"), "quarry"),
        (
            "git commit -m \"$(cat <<'EOF'\nthe message > with it's > and ( inside\nEOF\n)\""
                .into(),
            "forge",
        ),
        ("git commit --amend --no-edit".into(), "forge"),
        ("git commit -a -m x && git push".into(), "forge"),
        ("FOO=1 git commit -m x".into(), "forge"),
        ("nohup git commit -m x".into(), "forge"),
        (format!("git -C {forge} commit"), "forge"),
    ];
    for (command, drawer) in &yes {
        let text = notice(after(&world, command)?).map_err(|e| format!("{command:?}: {e}"))?;
        assert!(
            text.contains(&format!("a commit in drawer {drawer}")),
            "{command:?}: {text}"
        );
    }
    let no = [
        "git commit --dry-run -m x",
        "git commit-tree abc",
        "git log",
        "git status",
        "gitk commit",
        "echo git commit",
        "git -C /nonexistent-folder commit -m x",
    ];
    for command in no {
        said_nothing(after(&world, command)?, command)?;
    }
    let out = world.outside().display().to_string();
    said_nothing(
        after(&world, &format!("git -C {out} commit -m x"))?,
        "a commit outside the house",
    )?;
    let mut house = stops::Rec::new(&world.house());
    house.person("go").bash("git commit -m x");
    assert!(notice(world.close(Some("bo"), &house)?)?.contains("a commit in drawer home"));
    let mut two = world.rec();
    two.person("go")
        .bash("git commit -m x")
        .bash(&format!("git -C {quarry} commit -m y"));
    let text = notice(world.close(Some("bo"), &two)?)?;
    assert!(
        text.contains("drawer forge") && text.contains("drawer quarry") && text.contains("; "),
        "{text}"
    );
    Ok(())
}

// a commit and a batch in one drawer are two facts of the notice.
#[test]
fn a_commit_and_a_batch_are_two_facts() -> TestResult {
    let world = World::new()?;
    let mut rec = world.two_in_forge();
    rec.bash("git commit -m x");
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(
        text.contains("a commit in drawer forge") && text.contains("2 files of drawer forge"),
        "{text}"
    );
    Ok(())
}

// a call of the terminal that ended with an error still counts for what it wrote and committed; a call of another tool
// that ended with an error did nothing.
#[test]
fn a_failed_call_of_the_terminal_counts_and_one_of_another_tool_does_not() -> TestResult {
    let world = World::new()?;
    let mut writes = world.rec();
    writes
        .person("go")
        .bash_fails("echo a > one.rs; echo b > two.rs; false");
    says(
        &notice(world.close(Some("bo"), &writes)?)?,
        &["one.rs", "two.rs"],
    );
    let mut commit = world.rec();
    commit
        .person("go")
        .bash_fails("git commit -m x && git push");
    assert!(notice(world.close(Some("bo"), &commit)?)?.contains("a commit in drawer forge"));
    let mut other = world.rec();
    other
        .person("go")
        .write_denied(&world.forge.join("one.rs"))
        .write_denied(&world.forge.join("two.rs"));
    said_nothing(world.close(Some("bo"), &other)?, "writes that were denied")?;
    let mut mixed = world.rec();
    mixed
        .person("go")
        .write_denied(&world.forge.join("one.rs"))
        .write(&world.forge.join("two.rs"));
    said_nothing(
        world.close(Some("bo"), &mixed)?,
        "one denied and one written",
    )?;
    Ok(())
}

// what a subagent wrote (the lines marked as its own) is not of who closes the turn, whatever it is.
#[test]
fn what_a_subagent_wrote_is_not_work_of_the_turn() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("go");
    for name in ["gate.rs", "hinge.rs"] {
        let path = world.forge.join(name).display().to_string();
        rec.raw(&serde_json::json!({"type": "assistant", "isSidechain": true, "cwd": world.forge.display().to_string(),
            "message": {"role": "assistant", "content": [{"type": "tool_use", "id": name, "name": "Write", "input": {"file_path": path}}]}}));
    }
    rec.raw(&serde_json::json!({"type": "assistant", "isSidechain": true, "cwd": world.forge.display().to_string(),
        "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "c", "name": "Bash", "input": {"command": "git commit -m x"}}]}}));
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "writes and a commit of a subagent",
    )?;
    rec.write(&world.forge.join("latch.rs"));
    said_nothing(world.close(Some("bo"), &rec)?, "one write of its own")?;
    Ok(())
}

/// How many keys the tail of a notice carries.
fn keys_in(text: &str) -> usize {
    text.rsplit_once(" (bounce: ").map_or(0, |(_, after)| {
        after.trim_end_matches(')').split(' ').count()
    })
}

// two commits in one drawer, in the same folder or in another one of it, are one fact with one key.
#[test]
fn two_commits_in_one_drawer_are_said_once_with_one_key() -> TestResult {
    let world = World::new()?;
    let mut rec = world.rec();
    rec.person("ship it")
        .bash("git commit -m one")
        .bash_in("git commit -m two", &world.forge.join("src"))
        .bash("git commit -m three");
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert_eq!(
        text.matches("a commit in drawer forge").count(),
        1,
        "{text}"
    );
    assert_eq!(keys_in(&text), 1, "{text}");
    Ok(())
}

// a path that is the folder of a drawer itself, the first one or one of the others, is no file: it adds nothing to a
// batch.
#[test]
fn the_folder_of_a_drawer_is_not_a_file() -> TestResult {
    let world = World::new()?;
    for folder in [&world.forge, &world.extra] {
        let mut rec = world.rec();
        rec.person("change it")
            .write(folder)
            .write(&world.forge.join("gate.rs"));
        said_nothing(world.close(Some("bo"), &rec)?, "a folder and a file")?;
    }
    let mut rec = world.rec();
    rec.person("change it")
        .write(&world.forge)
        .write(&world.extra)
        .write(&world.forge.join("gate.rs"))
        .write(&world.forge.join("hinge.rs"));
    let text = notice(world.close(Some("bo"), &rec)?)?;
    assert!(text.contains("2 files of drawer forge"), "{text}");
    Ok(())
}

// a line whose folder is not an absolute path is not used: what it writes and commits is read in the folder of the
// call, which is the one of the input.
#[test]
fn a_folder_of_a_line_that_is_not_absolute_is_not_used() -> TestResult {
    let world = World::new()?;
    let relative = std::path::Path::new("not/absolute");
    let mut tools = world.rec();
    tools
        .person("change it")
        .write_in("one.rs", relative)
        .write_in("two.rs", relative);
    says(
        &notice(world.close(Some("bo"), &tools)?)?,
        &["one.rs", "two.rs"],
    );
    let mut terminal = world.rec();
    terminal
        .person("change it")
        .bash_in("echo a > one.rs; echo b > two.rs", relative);
    says(
        &notice(world.close(Some("bo"), &terminal)?)?,
        &["one.rs", "two.rs"],
    );
    let mut commit = world.rec();
    commit
        .person("ship it")
        .bash_in("git commit -m x", relative);
    let text = notice(world.close(Some("bo"), &commit)?)?;
    assert!(text.contains("a commit in drawer forge"), "{text}");
    Ok(())
}
