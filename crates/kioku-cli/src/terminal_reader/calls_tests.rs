//! Cases for the questions that a hook asks of the reader: orders of Kioku, roles, every command of a line, pipelines,
//! files written and what the shell would change.

#[cfg(test)]
mod tests {
    use super::super::calls::{
        Call, Role, body_expands, call_of, every, feeders, feeds_an_expansion, role, word_expands,
        writes_a_file,
    };
    use super::super::{Command, TooDeep, Word, parse};

    fn commands(text: &str) -> Vec<Command> {
        parse(text, 0).expect("a text that is read")
    }

    fn order_of(text: &str) -> Option<(String, String)> {
        let all = commands(text);
        all.iter()
            .find_map(call_of)
            .map(|call| (call.order, call.next))
    }

    fn said(order: &str, next: &str) -> (String, String) {
        (order.to_owned(), next.to_owned())
    }

    // an order of Kioku is a command whose command word is `kioku` or a path that ends in `/kioku`, after the
    // assignments and the closed list of wrappers; the word after it is the order and the one after that goes with it.
    #[test]
    fn an_order_of_kioku_is_found_by_its_command_word() {
        for text in [
            "kioku session show",
            "/usr/local/bin/kioku session show",
            "FOO=1 BAR=2 kioku session show",
            "env FOO=1 kioku session show",
            "env -u X -i kioku session show",
            "sudo -u me kioku session show",
            "time kioku session show",
            "nohup kioku session show",
            "command kioku session show",
            "exec kioku session show",
            "uv run kioku session show",
            "nice -n 5 kioku session show",
            "if true; then kioku session show; fi",
            "! kioku session show",
            "kioku \\\nsession show",
            "kioku ses\\\nsion show",
            "kioku \\\n session show",
            "# it's a note\nkioku session show",
        ] {
            assert_eq!(order_of(text), Some(said("session", "show")), "{text}");
        }
        for text in [
            "echo kioku session show",
            "grep -rn kioku session /tmp",
            "cat kioku",
            "ssh host kioku session show",
            "ssh host \"kioku session show\"",
            "echo 'kioku session show'",
            "# kioku session show",
            "xargs kioku session show",
            "eval kioku session show",
            "kioku-other session show",
            "mykioku session show",
            "cat <<'EOF'\nkioku session show\nEOF",
        ] {
            assert_eq!(order_of(text), None, "{text}");
        }
        assert_eq!(order_of("kioku"), Some(said("", "")));
        assert_eq!(order_of("kioku save"), Some(said("save", "")));
        assert_eq!(order_of("kioku \"$X\" show"), Some(said("$X", "show")));
        assert_eq!(order_of("kioku $(x) show"), Some(said("", "show")));
    }

    fn roles(text: &str) -> Vec<Role> {
        commands(text).iter().map(role).collect()
    }

    // a command is an order of Kioku, a companion (`cd`, `export`, `true`, `:`, `echo`, or nothing but assignments) or
    // something else.
    #[test]
    fn a_command_is_an_order_a_companion_or_something_else() {
        assert_eq!(
            roles("cd /tmp && export X=1 && true && : && echo hi && Y=2 && kioku session show"),
            [
                Role::Companion,
                Role::Companion,
                Role::Companion,
                Role::Companion,
                Role::Companion,
                Role::Companion,
                Role::Kioku
            ]
        );
        assert_eq!(roles("export X"), [Role::Companion]);
        assert_eq!(roles("kioku session show 2>/dev/null"), [Role::Kioku]);
        assert_eq!(roles("ls && git push"), [Role::Other, Role::Other]);
        assert_eq!(roles("X=1 ls"), [Role::Other]);
        assert_eq!(roles("X=1 <<< hi"), [Role::Other]);
        assert_eq!(roles("time echo hi"), [Role::Companion]);
        assert_eq!(roles("fi"), [Role::Other]);
    }

    fn texts(all: &[Command]) -> Vec<Vec<String>> {
        all.iter()
            .map(|c| {
                c.words
                    .iter()
                    .map(|w| w.text().unwrap_or_else(|| "<sub>".to_owned()))
                    .collect()
            })
            .collect()
    }

    // every command of a line: also those inside `$( )`, backticks and the string of `bash -c` or `sh -c`, and not
    // those of `ssh`, `eval` or `zsh -c`; the command that runs a string keeps only its redirections.
    #[test]
    fn every_command_is_read_inside_substitutions_and_strings() {
        let all = |text: &str| every(&commands(text)).expect("read");
        assert_eq!(
            texts(&all("echo $(kioku session show)")),
            [vec!["echo", "<sub>"], vec!["kioku", "session", "show"]]
        );
        assert_eq!(
            texts(&all("A=`kioku session show`")),
            [vec!["<sub>"], vec!["kioku", "session", "show"]]
        );
        assert_eq!(
            texts(&all("bash -c 'kioku session show; ls'")),
            [vec![], vec!["kioku", "session", "show"], vec!["ls"]]
        );
        assert_eq!(
            texts(&all("sh -c \"kioku session show\" > out.txt")),
            [vec![], vec!["kioku", "session", "show"]]
        );
        assert_eq!(
            all("sh -c 'echo a' > out.txt")
                .first()
                .map(|c| c.redirects.len()),
            Some(1)
        );
        assert_eq!(
            texts(&all("env X=1 bash -lc 'kioku note a b'")),
            [vec![], vec!["kioku", "note", "a", "b"]]
        );
        assert_eq!(texts(&all("ssh host \"kioku session show\"")).len(), 1);
        assert_eq!(texts(&all("eval 'kioku session show'")).len(), 1);
        assert_eq!(texts(&all("zsh -c 'kioku session show'")).len(), 1);
        assert_eq!(texts(&all("xargs -n1 kioku session show")).len(), 1);
        assert_eq!(texts(&all("find . -exec kioku session show \\;")).len(), 1);
        assert_eq!(texts(&all("source ./x.sh")).len(), 1);
    }

    // the nesting of strings of commands, substitutions and backticks one inside the other is read to 100 levels:
    // 99 are read and 101 are not, and neither exhausts the stack.
    #[test]
    fn nesting_is_read_to_a_hundred_levels() {
        let nested = |levels: usize| {
            format!(
                "echo {}$(kioku session show{}",
                "$(echo ".repeat(levels.saturating_sub(1)),
                ")".repeat(levels)
            )
        };
        let found = |levels: usize| {
            every(&commands_or_empty(&nested(levels)))
                .map(|all| all.iter().any(|c| call_of(c).is_some()))
        };
        assert_eq!(found(99), Ok(true));
        assert_eq!(parse(&nested(101), 0).map(|c| c.len()), Err(TooDeep));
        let strings = |levels: usize| {
            let mut text = "kioku session show".to_owned();
            for _ in 0..levels {
                text = format!("bash -c '{}'", text.replace('\'', "'\\''"));
            }
            text
        };
        assert_eq!(
            every(&commands(&strings(5))).map(|all| all.iter().any(|c| call_of(c).is_some())),
            Ok(true)
        );
    }

    fn commands_or_empty(text: &str) -> Vec<Command> {
        parse(text, 0).unwrap_or_default()
    }

    // half a million parentheses, or half a million `$(` one after the other, are refused and do not exhaust the stack.
    #[test]
    fn half_a_million_openings_do_not_tumble_the_reader() {
        let parens = format!("echo {}{}", "( ".repeat(500_000), " )".repeat(500_000));
        assert_eq!(parse(&parens, 0).map(|c| c.len()), Err(TooDeep));
        let subs = format!("echo {}{}", "$(".repeat(500_000), ")".repeat(500_000));
        assert_eq!(parse(&subs, 0).map(|c| c.len()), Err(TooDeep));
    }

    // the commands before one in its pipeline, also with another one in between, and nothing for the ones that are not
    // piped.
    #[test]
    fn the_commands_that_feed_a_command_are_those_before_it_in_its_pipeline() {
        let all = commands("x; a | b | kioku save t - ; c && d | e");
        let before = |index: usize| -> Vec<String> {
            feeders(&all, index)
                .iter()
                .filter_map(|c| c.words.first().and_then(Word::text))
                .collect()
        };
        assert_eq!(before(3), ["b", "a"]);
        assert_eq!(before(2), ["a"]);
        assert!(before(1).is_empty());
        assert!(before(0).is_empty());
        assert!(before(4).is_empty());
        assert_eq!(before(6), ["d"]);
        assert!(feeders(&all, 99).is_empty());
        assert!(feeders(&commands("| a"), 0).is_empty());
    }

    // output that goes to a file counts; other descriptors, the input, `/dev/` and duplicating a descriptor do not.
    #[test]
    fn output_to_a_file_is_told_from_the_rest() {
        let writes = |text: &str| commands(text).first().is_some_and(writes_a_file);
        for text in [
            "a > f",
            "a >f",
            "a >> f",
            "a >| f",
            "a &> f",
            "a &>> f",
            "a 1> f",
            "a > \"$X\"",
            "a > $(b)",
            "a >&f",
            "a > /tmp/dev/null",
        ] {
            assert!(writes(text), "{text}");
        }
        for text in [
            "a",
            "a < f",
            "a 2> f",
            "a 2>/tmp/e.txt",
            "a > /dev/null",
            "a &> /dev/null",
            "a >&2",
            "a >&-",
            "a 2>&1",
            "a 1>&2",
            "a >&12-",
            "a <> f",
            "a <<< x",
            "a 2>/dev/null",
            ">",
        ] {
            assert!(!writes(text), "{text}");
        }
    }

    // the output sent to any path under `/dev/` is not sent to a file, and a path that only has `dev` in it is.
    #[test]
    fn any_path_under_dev_is_not_a_file() {
        let writes = |text: &str| commands(text).first().is_some_and(writes_a_file);
        for text in [
            "a > /dev/stderr",
            "a >/dev/stdout",
            "a >> /dev/stderr",
            "a &> /dev/tty",
            "a > /dev/fd/2",
            "a 1> /dev/pts/0",
        ] {
            assert!(!writes(text), "{text}");
        }
        for text in [
            "a > /dev",
            "a > dev/stderr",
            "a > /devices/x",
            "a > /tmp/dev/stderr",
        ] {
            assert!(writes(text), "{text}");
        }
    }

    // each `bash -c` or `sh -c` inside another spends one level of the nesting that the reader allows: from a text that
    // sits at level 99 one string is read and a string inside it is not, and from level 100 not even the first.
    #[test]
    fn a_string_of_commands_spends_a_level() {
        let found = |text: &str, depth: usize| {
            parse(text, depth)
                .and_then(|all| every(&all))
                .map(|all| all.iter().any(|c| call_of(c).is_some()))
        };
        for shell in ["bash", "sh"] {
            let one = format!("{shell} -c 'kioku session show'");
            let two = format!("{shell} -c '{shell} -c \"kioku session show\"'");
            assert_eq!(found(&one, 99), Ok(true), "{one}");
            assert_eq!(found(&one, 100), Err(TooDeep), "{one}");
            assert_eq!(found(&two, 98), Ok(true), "{two}");
            assert_eq!(found(&two, 99), Err(TooDeep), "{two}");
        }
    }

    fn word_of(text: &str) -> bool {
        let all = commands(&format!("x {text}"));
        all.first()
            .and_then(|c| c.words.get(1))
            .is_some_and(word_expands)
    }

    // the shell changes a `$` that starts an expansion, a backtick and a substitution that is not between single quotes
    // or after a backslash, and nothing else.
    #[test]
    fn the_words_that_the_shell_would_change() {
        for text in [
            "$HOME",
            "\"$HOME\"",
            "Costs$200",
            "\"Costs $200 a\"",
            "${HOME}",
            "\"a ${b} c\"",
            "\"$_x\"",
            "\"$(date)\"",
            "$(date)",
            "`date`",
            "\"run `date` now\"",
            "`",
            "\"a ` b\"",
            "\"$?\"",
            "$$",
            "\"$@\"",
            "\"$*\"",
            "\"$#\"",
            "\"$!\"",
            "\"$-\"",
            "\"$((1+2))\"",
            "a\\\\$HOME",
            "\"\\\\$HOME\"",
            "'a'$HOME",
        ] {
            assert!(word_of(text), "{text}");
        }
        for text in [
            "'$200'",
            "'`date`'",
            "\\$200",
            "\"\\$200\"",
            "\"\\`date\\`\"",
            "5$",
            "\"5$ in total\"",
            "\"Costs $\"",
            "$'a $b `c`'",
            "$",
            "\"$ x\"",
            "plain",
            "'$(date)'",
            "\"$%\"",
            "\"$.\"",
        ] {
            assert!(!word_of(text), "{text}");
        }
    }

    // the body of a heredoc without quotes in its delimiter is changed like a text between double quotes, and a backslash
    // takes out the character after it when that is `$`, a backtick, a backslash or a line break.
    #[test]
    fn the_bodies_that_the_shell_would_change() {
        for body in [
            "a $200\n",
            "read `kioku show 1`\n",
            "$HOME\n",
            "\\\\$HOME\n",
            "a \\x $b\n",
            "${x}\n",
            "$(date)\n",
        ] {
            assert!(body_expands(body), "{body}");
        }
        for body in [
            "plain\n",
            "a \\$200\n",
            "a \\`b\\`\n",
            "a $ b\n",
            "a 5$\n",
            "\\\n$\n",
            "",
        ] {
            assert!(!body_expands(body), "{body}");
        }
    }

    fn feeds(text: &str, index: usize) -> bool {
        let all = commands(text);
        let before = feeders(&all, index);
        all.get(index)
            .is_some_and(|command| feeds_an_expansion(command, &before))
    }

    // what feeds a command: its words, its here-strings, the bodies of its heredocs with no quotes in the delimiter, and
    // the same of the commands before it in its pipeline; not a redirection of input, not the commands that go after it,
    // not single quotes and not another command of the line.
    #[test]
    fn what_feeds_a_command_is_its_own_and_what_comes_before_it_in_its_pipeline() {
        assert!(feeds("kioku save t \"$200\"", 0));
        assert!(feeds("kioku save t - <<<\"$200\"", 0));
        assert!(feeds("kioku save t - <<< $HOME", 0));
        assert!(feeds("kioku save t - <<END\n$200\nEND", 0));
        assert!(feeds("kioku save t - <<-END\n\t$200\n\tEND", 0));
        assert!(feeds("echo \"$HOME\" | cat | kioku save t -", 2));
        assert!(feeds("cat <<EOF | kioku save t -\n$200\nEOF", 1));
        assert!(feeds("printf '%s' x $(date) | kioku save t -", 1));
        assert!(!feeds("kioku save t '$200'", 0));
        assert!(!feeds("kioku save t - <<'END'\n$200\nEND", 0));
        assert!(!feeds("kioku save t - <<\"END\"\n$200\nEND", 0));
        assert!(!feeds("kioku save t - <<\\END\n$200\nEND", 0));
        assert!(!feeds("kioku save t - <<END\n\\$200\nEND", 0));
        assert!(!feeds("kioku save t - < \"$HOME/x\"", 0));
        assert!(!feeds("kioku save t - <<<'$200'", 0));
        assert!(!feeds("cd \"$HOME\" && kioku save t x", 1));
        assert!(!feeds("kioku save t x | tee \"$HOME/l\"", 0));
        assert!(!feeds("kioku save t x && git commit -m \"$(date)\"", 0));
        assert!(!feeds("echo \"$HOME\"; kioku save t -", 1));
        assert!(!feeds("echo \"$HOME\" && kioku save t -", 1));
        assert!(!feeds("echo \"$HOME\" || kioku save t -", 1));
        assert!(!feeds("# \"$200\"\nkioku save t x", 0));
        assert!(!feeds("kioku save t x # \"$200\"", 0));
        assert!(!feeds("kioku save t 'a'\"\"", 0));
    }

    // an order of Kioku is told apart in the shapes that a lax reader got wrong: a comment with an apostrophe, a
    // here-string and a backslash with a line break.
    #[test]
    fn the_forms_a_lax_reader_lets_through_are_read() {
        assert!(feeds("# it's a note\nkioku save t \"Costs $200\"", 0));
        assert!(feeds("kioku save t - <<<\"Costs $200\"", 0));
        assert!(feeds("kioku \\\nsave t \"Costs $200\"", 0));
        assert!(feeds("kioku sa\\\nve t \"Costs $200\"", 0));
        assert_eq!(
            commands("kioku sa\\\nve t x")
                .iter()
                .find_map(call_of)
                .map(|Call { order, .. }| order),
            Some("save".to_owned())
        );
    }
}
