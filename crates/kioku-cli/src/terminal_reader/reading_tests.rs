//! Tables of cases for `read`: what a line of commands writes, which commits it makes and which orders of Kioku it
//! holds. Every case is a text, as the terminal would get it, and what it must give.

#[cfg(test)]
mod tests {
    use super::super::{Reading, read};
    use std::path::PathBuf;

    fn lookup(name: &str) -> Option<String> {
        match name {
            "HOME" => Some("/h".to_owned()),
            "KIOKU_HOME" => Some("/k".to_owned()),
            _ => None,
        }
    }

    fn go(text: &str) -> Reading {
        read(text, Some(PathBuf::from("/w")), &lookup)
    }

    fn written(text: &str) -> Vec<String> {
        go(text)
            .writes
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    fn committed(text: &str) -> Vec<String> {
        go(text)
            .commits
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    fn check_writes(cases: &[(&str, &[&str])]) {
        for (text, expected) in cases {
            assert_eq!(&written(text), expected, "{text}");
        }
    }

    // redirections: every operator that writes, with or without a descriptor, and the ones that do not.
    #[test]
    fn redirections_write_their_target_unless_they_are_not_files() {
        check_writes(&[
            ("echo a > one.rs", &["/w/one.rs"]),
            ("echo a >> one.rs", &["/w/one.rs"]),
            ("echo a >| one.rs", &["/w/one.rs"]),
            ("echo a &> one.rs", &["/w/one.rs"]),
            ("echo a &>> one.rs", &["/w/one.rs"]),
            ("echo a 2> one.rs", &["/w/one.rs"]),
            ("echo a 2>> one.rs", &["/w/one.rs"]),
            ("echo a 1>one.rs", &["/w/one.rs"]),
            ("echo a >one.rs", &["/w/one.rs"]),
            ("echo a > /abs/one.rs", &["/abs/one.rs"]),
            ("echo a > ./sub/../one.rs", &["/w/one.rs"]),
            (
                "echo a > one.rs; echo b >> two.rs",
                &["/w/one.rs", "/w/two.rs"],
            ),
            ("echo a > /dev/null", &[]),
            ("echo a 2>/dev/null", &[]),
            ("echo a > /dev/stderr", &[]),
            ("echo a 2>&1", &[]),
            ("echo a >&2", &[]),
            ("echo a >&-", &[]),
            ("cat < in.txt", &[]),
            ("cat <<< word", &[]),
            ("cat 0< in.txt", &[]),
            ("exec 3<> one.rs", &[]),
            ("echo a >/devices/one.rs", &["/devices/one.rs"]),
        ]);
    }

    // `tee`: every word that is not an option; `sed`: only with an in-place option, and not its script.
    #[test]
    fn tee_and_sed_in_place_write_their_files() {
        check_writes(&[
            ("echo a | tee one.rs two.rs", &["/w/one.rs", "/w/two.rs"]),
            ("echo a | tee -a one.rs", &["/w/one.rs"]),
            ("echo a | tee --append one.rs", &["/w/one.rs"]),
            ("echo a | tee --ignore-interrupts", &[]),
            ("echo a | tee", &[]),
            ("sed -i 's/a/b/' x.rs y.rs", &["/w/x.rs", "/w/y.rs"]),
            ("sed -i.bak 's/a/b/' x.rs", &["/w/x.rs"]),
            ("sed -Ei 's/a+/b/' x.rs", &["/w/x.rs"]),
            ("sed -ni 's/a/b/p' x.rs", &["/w/x.rs"]),
            ("sed --in-place 's/a/b/' x.rs", &["/w/x.rs"]),
            ("sed --in-place=.orig 's/a/b/' x.rs", &["/w/x.rs"]),
            (
                "sed -i -e 's/a/b/' -e 's/c/d/' x.rs y.rs",
                &["/w/x.rs", "/w/y.rs"],
            ),
            ("sed -i -f script.sed x.rs", &["/w/x.rs"]),
            ("sed -i --expression='s/a/b/' x.rs", &["/w/x.rs"]),
            ("sed -i --file=s.sed x.rs", &["/w/x.rs"]),
            ("sed -i -l 70 's/a/b/' x.rs", &["/w/x.rs"]),
            ("sed -i 's/a/b/' /abs/x.rs", &["/abs/x.rs"]),
            ("sed -i 's/a/b/'", &[]),
            ("sed 's/a/b/' x.rs y.rs", &[]),
            ("sed -n 's/a/b/p' x.rs", &[]),
            ("sed -n -e p x.rs", &[]),
            ("cat a.rs | sed 's/a/b/' > /out/o", &["/out/o"]),
            ("sed -i 's/a/b/' $(ls)", &[]),
            ("/usr/bin/sed -i 's/a/b/' x.rs", &["/w/x.rs"]),
            ("echo a | /usr/bin/tee x.rs", &["/w/x.rs"]),
        ]);
    }

    // what is not read: quotes, backslashes, comments, heredoc bodies, groups that are tests, substitutions.
    #[test]
    fn what_is_in_quotes_comments_and_bodies_is_not_a_path() {
        check_writes(&[
            ("echo 'a > b.rs'", &[]),
            ("echo \"a > b.rs\"", &[]),
            ("echo a \\> b.rs", &[]),
            ("echo hi # it > here", &[]),
            ("echo hi # it's here\necho a > one.rs", &["/w/one.rs"]),
            ("echo hi # a \"quote\necho a > one.rs", &["/w/one.rs"]),
            ("echo a#b > one.rs", &["/w/one.rs"]),
            ("cat <<'EOF'\nx > y.rs\nEOF", &[]),
            ("cat <<EOF\nx > y.rs\nEOF", &[]),
            (
                "cat <<-EOF\n\tx > y.rs\n\tEOF\necho a > one.rs",
                &["/w/one.rs"],
            ),
            (
                "cat > one.rs <<'EOF'\nx > y.rs\nEOF\necho b | tee two.rs",
                &["/w/one.rs", "/w/two.rs"],
            ),
            ("cat <<\"EOF\"\nx > y.rs\nEOF", &[]),
            ("cat <<\\EOF\nx > y.rs\nEOF", &[]),
            ("cat <<EOF\nx > y.rs", &[]),
            ("cat <<< \"a > b\"", &[]),
            ("cat <<< EOF\necho a > one.rs", &["/w/one.rs"]),
            ("[[ 3 > 2 ]] && echo yes", &[]),
            ("(( 3 > 2 )) && echo yes", &[]),
            ("if [[ a > b ]]; then echo yes; fi", &[]),
            ("echo $((3 > 2))", &[]),
            ("echo $(echo a > one.rs)", &[]),
            ("echo `echo a > one.rs`", &[]),
            ("bash -c \"echo a > one.rs\"", &[]),
            ("echo z > stray$(mktemp).rs", &[]),
            ("echo z > stray`mktemp`.rs", &[]),
            ("echo z > \"$(mktemp)\"", &[]),
            ("echo z > \"${NOPE}stray.rs\"", &[]),
            ("echo >; ls note.md", &[]),
            ("echo >\nls note.md", &[]),
            ("echo > # comment\nls note.md", &[]),
            ("echo a > '*.rs'", &[]),
            ("echo a > a?.rs", &[]),
            ("echo a > 'a b.rs'", &[]),
            ("echo a > =x.rs", &[]),
            ("echo a > [ab].rs", &[]),
        ]);
    }

    // heredocs inside a substitution are skipped whole, whatever their body holds.
    #[test]
    fn a_heredoc_inside_a_substitution_is_skipped_whole() {
        let message = "git -C /g commit -m \"$(cat <<'EOF'\nthe 5\" before > stray.txt, and one ' loose (\nEOF\n)\" && echo a > one.rs";
        assert_eq!(written(message), ["/w/one.rs"]);
        assert_eq!(committed(message), ["/g"]);
        let reading = go(message);
        assert!(!reading.moves && !reading.takes);
    }

    // variables: set in the command, exported, declared, from the environment, and the ones that are not known.
    #[test]
    fn variables_are_given_their_values_when_they_are_known() {
        check_writes(&[
            ("S=/s; echo a > \"$S/one.rs\"", &["/s/one.rs"]),
            ("S=/s; echo a > ${S}/one.rs", &["/s/one.rs"]),
            ("export S=/s && echo a > ${S}/one.rs", &["/s/one.rs"]),
            ("declare S=/s; echo a > $S/one.rs", &["/s/one.rs"]),
            ("declare -x S=/s; echo a > $S/one.rs", &["/s/one.rs"]),
            ("local S=/s; echo a > $S/one.rs", &["/s/one.rs"]),
            ("readonly S=/s; echo a > $S/one.rs", &["/s/one.rs"]),
            ("typeset S=/s; echo a > $S/one.rs", &["/s/one.rs"]),
            ("A=/a; B=$A/b; echo x > $B/f", &["/a/b/f"]),
            ("S='/s t'; echo a > $S/one.rs", &[]),
            ("S=$(pwd); echo a > $S/one.rs", &[]),
            ("S=/s; S=$(pwd); echo a > $S/one.rs", &[]),
            ("echo a > $NOPE/one.rs", &[]),
            ("echo a > ${NOPE:-/d}/one.rs", &[]),
            ("echo a > $1/one.rs", &[]),
            ("echo a > ~/one.rs", &["/h/one.rs"]),
            ("echo a > ~ ", &["/h"]),
            ("echo a > $HOME/one.rs", &["/h/one.rs"]),
            ("echo a > \"$KIOKU_HOME/one.rs\"", &["/k/one.rs"]),
            ("echo a > '$KIOKU_HOME/one.rs'", &[]),
            ("echo a > \"~/one.rs\"", &["/w/~/one.rs"]),
            ("echo a > $KIOKU_HOMEX/one.rs", &[]),
            ("echo a > \\$KIOKU_HOME/one.rs", &[]),
        ]);
    }

    // `cd` changes the folder for what comes after, and a folder that is not known leaves relative paths unread.
    #[test]
    fn cd_changes_the_folder_of_what_comes_after() {
        check_writes(&[
            ("cd src && echo a > one.rs", &["/w/src/one.rs"]),
            ("cd /abs; echo a > one.rs", &["/abs/one.rs"]),
            ("cd ..; echo a > one.rs", &["/one.rs"]),
            ("cd a; cd b; echo x > f", &["/w/a/b/f"]),
            ("cd; echo a > one.rs", &["/h/one.rs"]),
            ("cd ~/p; echo a > one.rs", &["/h/p/one.rs"]),
            ("cd -P /abs; echo a > one.rs", &["/abs/one.rs"]),
            ("cd - && echo a > one.rs", &[]),
            ("cd $(mktemp -d) && echo z > f.rs", &[]),
            ("cd $(mktemp -d) && echo z > /abs/f.rs", &["/abs/f.rs"]),
            ("cd \"$NOPE\" && echo z > f.rs", &[]),
            (
                "echo a > one.rs; cd src; echo b > two.rs",
                &["/w/one.rs", "/w/src/two.rs"],
            ),
        ]);
    }

    // the backslash before a line break joins the lines, in any place.
    #[test]
    fn a_backslash_before_a_line_break_joins_the_lines() {
        check_writes(&[
            (
                "echo a > one.rs && \\\necho b > two.rs",
                &["/w/one.rs", "/w/two.rs"],
            ),
            (
                "echo a | \\\ntee one.rs two.rs",
                &["/w/one.rs", "/w/two.rs"],
            ),
            ("sed -i \\\n  -e s/a/b/ x.rs y.rs", &["/w/x.rs", "/w/y.rs"]),
            ("echo a > on\\\ne.rs", &["/w/one.rs"]),
            ("echo a \\\n> one.rs", &["/w/one.rs"]),
            ("echo a \"x \\\n y\" > one.rs", &["/w/one.rs"]),
            ("cd src && \\\n echo a > one.rs", &["/w/src/one.rs"]),
        ]);
    }

    // the closed list of words in front of the command: wrappers with their options, assignments, blocks.
    #[test]
    fn what_stands_in_front_of_the_command_is_a_closed_list() {
        check_writes(&[
            ("echo a | nice -n 5 tee one.rs", &["/w/one.rs"]),
            ("echo a | nice -5 tee one.rs", &["/w/one.rs"]),
            ("echo a | sudo -u x tee one.rs", &["/w/one.rs"]),
            ("echo a | sudo -E tee one.rs", &["/w/one.rs"]),
            ("echo a | env X=1 tee one.rs", &["/w/one.rs"]),
            ("echo a | env -u X -i tee one.rs", &["/w/one.rs"]),
            ("echo a | time tee one.rs", &["/w/one.rs"]),
            ("echo a | nohup tee one.rs", &["/w/one.rs"]),
            ("echo a | command tee one.rs", &["/w/one.rs"]),
            ("echo a | exec tee one.rs", &["/w/one.rs"]),
            ("echo a | uv run tee one.rs", &["/w/one.rs"]),
            ("echo a | uv run --quiet tee one.rs", &["/w/one.rs"]),
            ("echo a | X=1 tee one.rs", &["/w/one.rs"]),
            ("if true; then echo a | tee one.rs; fi", &["/w/one.rs"]),
            ("while true; do echo a | tee one.rs; done", &["/w/one.rs"]),
            ("! tee one.rs", &["/w/one.rs"]),
            ("{ tee one.rs; }", &["/w/one.rs"]),
            ("echo a | xargs tee one.rs", &[]),
            ("echo a | timeout 5 tee one.rs", &[]),
            ("ssh host tee one.rs", &[]),
            ("echo tee one.rs", &[]),
            ("echo a | sudo tee", &[]),
        ]);
    }

    // groups of parentheses and levels: a hundred levels are read and a hundred and one are not.
    #[test]
    fn a_hundred_levels_are_read_and_a_hundred_and_one_are_not() {
        let group = |levels: usize, inner: &str| {
            format!("{}{inner}{}", "( ".repeat(levels), " )".repeat(levels))
        };
        assert_eq!(written(&group(1, "echo a > one.rs")), ["/w/one.rs"]);
        assert_eq!(written(&group(100, "echo a > one.rs")), ["/w/one.rs"]);
        assert!(written(&group(101, "echo a > one.rs")).is_empty());
        assert!(written(&group(150, "echo a > one.rs")).is_empty());
        assert_eq!(committed(&group(100, "git commit -m x")), ["/w"]);
        assert!(committed(&group(101, "git commit -m x")).is_empty());
        let nested = |levels: usize| {
            format!(
                "echo {}kioku close x{}",
                "$(".repeat(levels),
                ")".repeat(levels)
            )
        };
        assert!(go(&nested(100)).moves);
        assert!(!go(&nested(101)).moves);
        let ticks = |levels: usize| {
            let mut text = "kioku close x".to_owned();
            for _ in 0..levels {
                text = format!("echo $({text})");
            }
            text
        };
        assert!(go(&ticks(100)).moves);
        assert!(!go(&ticks(101)).moves);
        // a string of commands (bash -c) is one more level, whatever levels hold it
        let held = |levels: usize| {
            format!(
                "{}bash -c 'kioku close x'{}",
                "( ".repeat(levels),
                " )".repeat(levels)
            )
        };
        assert!(go(&held(99)).moves);
        assert!(!go(&held(100)).moves);
        let strings = |levels: usize| {
            let mut text = "kioku close x".to_owned();
            for _ in 0..levels {
                text = format!(
                    "bash -c \"{}\"",
                    text.replace('\\', "\\\\").replace('"', "\\\"")
                );
            }
            text
        };
        assert!(go(&strings(5)).moves);
    }

    // half a million parentheses or substitutions are read in time, do not use up the stack and count for nothing.
    #[test]
    fn half_a_million_levels_are_not_read_and_do_not_fall() {
        let started = std::time::Instant::now();
        for text in [
            format!(
                "{}echo a > one.rs{}",
                "( ".repeat(500_000),
                " )".repeat(500_000)
            ),
            format!("{}echo a > one.rs", "( ".repeat(500_000)),
            format!(
                "echo {}kioku close x{}",
                "$(".repeat(500_000),
                ")".repeat(500_000)
            ),
            format!("echo {}kioku close x", "`".repeat(500_000)),
            format!("{}git commit -m x", "( ".repeat(500_000)),
        ] {
            assert_eq!(go(&text), Reading::default());
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(20));
    }

    // what is under the cap of the size and nests very deep is still cut by the guard of the levels.
    #[test]
    fn fifteen_thousand_levels_are_not_read_and_do_not_fall() {
        for text in [
            format!(
                "{}echo a > one.rs{}",
                "( ".repeat(15_000),
                " )".repeat(15_000)
            ),
            format!(
                "echo {}kioku close x{}",
                "$(".repeat(15_000),
                ")".repeat(15_000)
            ),
            format!("echo {}kioku close x", "`".repeat(30_000)),
        ] {
            assert!(text.len() < 65_536);
            assert_eq!(go(&text), Reading::default());
        }
    }

    // commits: git with its options, the exact word `commit`, no dry run, and the folder of the commit.
    #[test]
    fn a_commit_is_git_commit_without_a_dry_run() {
        for (text, expected) in [
            ("git commit -m x", vec!["/w"]),
            ("git commit", vec!["/w"]),
            ("cd /a && git commit -m x", vec!["/a"]),
            ("git -C /b commit -m x", vec!["/b"]),
            ("git -C rel commit -m x", vec!["/w/rel"]),
            ("git -C /b -C sub commit -m x", vec!["/b/sub"]),
            ("git -c user.name=x -C /b commit -m x", vec!["/b"]),
            ("git --no-pager commit -m x", vec!["/w"]),
            ("git -p commit -m x", vec!["/w"]),
            ("git add -A && git commit -m x", vec!["/w"]),
            ("/usr/bin/git commit -m x", vec!["/w"]),
            (
                "git commit -qa -F - <<'EOF'\nkioku close x\nEOF",
                vec!["/w"],
            ),
            ("git commit -m a; git -C /b commit -m b", vec!["/w", "/b"]),
            ("cd /a && \\\n git commit -m x", vec!["/a"]),
            ("env GIT_X=1 git commit -m x", vec!["/w"]),
            ("git commit --dry-run -m x", vec![]),
            ("git commit -m x --dry-run", vec![]),
            ("git commit-tree HEAD -m x", vec![]),
            ("git log commit", vec![]),
            ("git status", vec![]),
            ("gitk commit", vec![]),
            ("echo git commit -m x", vec![]),
            ("echo 'git commit -m x'", vec![]),
            ("cat > c.sh <<'EOF'\ngit commit -m x\nEOF", vec![]),
            ("git -C $(pwd) commit -m x", vec![]),
            ("cd $(mktemp -d) && git commit -m x", vec![]),
            ("cd - && git commit -m x", vec![]),
            ("git", vec![]),
            ("git -C", vec![]),
        ] {
            assert_eq!(committed(text), expected, "{text}");
        }
    }

    fn orders(text: &str) -> (bool, bool) {
        let reading = go(text);
        (reading.moves, reading.takes)
    }

    // the eleven orders that move the ladder, in every place where an order of Kioku is looked for.
    #[test]
    fn the_eleven_orders_move_the_ladder_and_take_opens_a_step() {
        for word in [
            "save",
            "note",
            "open",
            "park",
            "close",
            "reopen",
            "edit",
            "move",
            "supersede",
            "adopt",
            "pin",
        ] {
            for text in [
                format!("kioku {word} x"),
                format!("/usr/local/bin/kioku {word} x"),
                format!("KIOKU_AGENT=bo kioku {word} x"),
                format!("cd /a && kioku {word} x"),
                format!("echo $(kioku {word} x)"),
                format!("echo \"$(kioku {word} x)\""),
                format!("ID=$(kioku {word} x)"),
                format!("echo `kioku {word} x`"),
                format!("bash -c \"kioku {word} x\""),
                format!("sh -c 'kioku {word} x'"),
                format!("bash -lc \"kioku {word} x\""),
                format!("bash -c \"bash -c 'kioku {word} x'\""),
                format!("uv run kioku {word} x"),
                format!("nohup kioku {word} x"),
                format!("time kioku {word} x"),
                format!("command kioku {word} x"),
                format!("exec kioku {word} x"),
                format!("env KIOKU_AGENT=bo kioku {word} x"),
                format!("sudo -u x kioku {word} x"),
                format!("nice -n 5 kioku {word} x"),
                format!("kioku \\\n  {word} x"),
                format!("echo a | kioku {word} x"),
                format!("kioku \"{word}\" x"),
            ] {
                assert_eq!(orders(&text), (true, false), "{text}");
            }
        }
        for text in [
            "kioku take x",
            "echo $(kioku take x)",
            "bash -c 'kioku take x'",
            "env A=b kioku take x",
        ] {
            assert_eq!(orders(text), (false, true), "{text}");
        }
        assert_eq!(orders("kioku save x; kioku take y"), (true, true));
    }

    // what is not an order of Kioku: reading, other words in front, quotes, comments, heredocs, ssh.
    #[test]
    fn words_that_are_not_orders_of_kioku_do_not_count() {
        for text in [
            "kioku show x",
            "kioku ladder",
            "kioku list",
            "kioku search gate",
            "kioku brief",
            "kioku health",
            "kioku history x",
            "kioku jot 'a thing'",
            "kioku session agree k 'v'",
            "kioku admin doctor",
            "kioku stuck x",
            "kioku dispute 1 2",
            "kioku link 1 2",
            "kioku describe x",
            "kioku idle",
            "kioku",
            "kioku --drawer forge save",
            "echo kioku save",
            "grep -rn kioku save src",
            "ls /usr/bin/kioku note",
            "cat kioku close",
            "git -C /srv/kioku log",
            "ssh host \"kioku close x\"",
            "ssh host kioku close x",
            "echo \"kioku close x\"",
            "echo 'kioku close x'",
            "echo '$(kioku close x)'",
            "xargs kioku close",
            "timeout 5 kioku close x",
            "# kioku close x",
            "echo hi # kioku close x",
            "cat > one.rs <<'EOF'\nkioku close x\nEOF",
            "cat <<EOF\nkioku close x\nEOF",
            "cat <<< 'kioku close x'",
            "bash script.sh kioku close",
            "bash -c 'echo kioku close'",
            "bash -x script.sh",
            "echo $(echo kioku close x)",
            "kiokux close x",
            "$KIOKU close x",
            "\"$(which kioku)\" close x",
        ] {
            assert_eq!(orders(text), (false, false), "{text}");
        }
    }

    // the orders that save are `save`, `supersede`, `open`, `pin`, `note` and `session agree`, seen in the same places
    // as the orders that move the ladder; reading, `take`, `jot` and `session pending` do not save.
    #[test]
    fn six_orders_save_and_the_rest_do_not() {
        for words in [
            "save x",
            "supersede 1 a b",
            "open t",
            "pin 3",
            "note a",
            "session agree k v",
        ] {
            for text in [
                format!("kioku {words}"),
                format!("/usr/local/bin/kioku {words}"),
                format!("cd /a && kioku {words}"),
                format!("echo $(kioku {words})"),
                format!("bash -c \"kioku {words}\""),
                format!("uv run kioku {words}"),
                format!("echo a | kioku {words}"),
            ] {
                assert!(go(&text).saves, "{text}");
            }
        }
        for text in [
            "kioku show 1",
            "kioku take x",
            "kioku jot a",
            "kioku session pending k v",
            "kioku session show",
            "kioku session",
            "kioku close x",
            "kioku edit x",
            "echo kioku save x",
            "ssh host kioku save x",
            "kioku",
        ] {
            assert!(!go(text).saves, "{text}");
        }
    }

    // a command of 64 KiB is read and one byte more is not read at all, whatever it holds: no write, no commit, no order.
    #[test]
    fn a_command_of_sixty_four_kib_is_read_and_one_byte_more_is_not() {
        let head = "kioku save a ";
        for (len, read_it) in [(65_535, true), (65_536, true), (65_537, false)] {
            let text = format!("{head}{}", "x".repeat(len - head.len()));
            assert_eq!(text.len(), len);
            assert_eq!(go(&text).saves, read_it, "{len}");
        }
        let pad = |head: &str, len: usize| format!("{head}; {}", "x".repeat(len - head.len() - 2));
        for (len, read_it) in [(65_536, true), (65_537, false)] {
            assert_eq!(
                written(&pad("echo a > one.rs", len)).len(),
                usize::from(read_it)
            );
            assert_eq!(
                committed(&pad("git commit -m x", len)).len(),
                usize::from(read_it)
            );
            assert_eq!(go(&pad("kioku close x", len)).moves, read_it);
            assert_eq!(go(&pad("kioku take x", len)).takes, read_it);
            assert_eq!(go(&pad("kioku jot x", len)).jots, usize::from(read_it));
        }
        assert_eq!(go(&"x".repeat(2_000_000)), Reading::default());
    }

    // a shell that only checks the syntax (`-n`, alone or glued to `-c`) runs nothing, and a declaration holds names and
    // values and no command; a shell that runs, and a declaration followed by a command of its own, are read as before.
    #[test]
    fn a_shell_that_only_checks_and_a_declaration_hold_no_order() {
        for text in [
            "bash -nc 'kioku save a b'",
            "bash -n -c 'kioku save a b'",
            "sh -n -c 'kioku save a b'",
            "sh -nc 'kioku save a b'",
            "bash -cn 'kioku save a b'",
            "bash -n -c \"kioku save a b\"",
            "bash -e -n -c 'kioku save a b'",
            "bash -nec 'kioku close x'",
            "export kioku save",
            "declare kioku save a",
            "local kioku save",
            "readonly kioku save",
            "typeset kioku save",
            "export -x kioku save a",
            "export S=/s kioku save a",
        ] {
            let reading = go(text);
            assert!(!reading.saves && !reading.moves, "{text}");
        }
        for text in [
            "bash -c 'kioku save a b'",
            "bash -lc 'kioku save a b'",
            "bash -e -c 'kioku save a b'",
            "sh -c 'kioku save a b'",
            "export A=1 && kioku save a b",
            "export A=1; kioku save a b",
            "bash -c 'kioku save a b' -n",
        ] {
            assert!(go(text).saves, "{text}");
        }
        assert_eq!(
            written("export S=/s && echo a > ${S}/one.rs"),
            ["/s/one.rs"]
        );
    }

    // `jot` is seen in the same places as the orders that save, and it is not one of them; nothing else is a jot.
    #[test]
    fn jot_is_read_and_does_not_save() {
        for text in [
            "kioku jot a",
            "/usr/local/bin/kioku jot a",
            "cd /a && kioku jot a",
            "echo $(kioku jot a)",
            "bash -c \"kioku jot a\"",
            "uv run kioku jot a",
            "echo a | kioku jot a",
        ] {
            let reading = go(text);
            assert!(reading.jots == 1 && !reading.saves, "{text}");
        }
        for text in [
            "kioku save x",
            "kioku show 1",
            "echo kioku jot a",
            "ssh host kioku jot a",
            "kioku",
            "jot a",
            "ls jot",
            "git jot a",
        ] {
            assert_eq!(go(text).jots, 0, "{text}");
        }
    }
}
