//! Cases for `parse`: the words with how each was written, the heredocs, the here-strings and the redirections.

#[cfg(test)]
mod tests {
    use super::super::words::{Part, Quoting, Word};
    use super::super::{Command, RedirectOp, TooDeep, parse};

    type Seen<'a> = (RedirectOp, Option<&'a str>, Option<(String, Quoting)>);

    fn one(text: &str) -> Command {
        let mut commands = parse(text, 0).expect("a text that is read");
        assert_eq!(commands.len(), 1, "{text}: {commands:?}");
        commands.remove(0)
    }

    fn forms(text: &str) -> Vec<(String, Quoting)> {
        one(text)
            .words
            .iter()
            .map(|word| {
                (
                    word.text().unwrap_or_else(|| "<sub>".to_owned()),
                    word.quoting,
                )
            })
            .collect()
    }

    // each word says how it was written: bare, between single quotes, between double quotes, or a mix.
    #[test]
    fn a_word_says_how_it_was_written() {
        assert_eq!(
            forms("echo a 'b c' \"d e\" f'g'\"h\" \\i"),
            [
                ("echo".to_owned(), Quoting::Bare),
                ("a".to_owned(), Quoting::Bare),
                ("b c".to_owned(), Quoting::Single),
                ("d e".to_owned(), Quoting::Double),
                ("fgh".to_owned(), Quoting::Mixed),
                ("i".to_owned(), Quoting::Bare),
            ]
        );
        assert_eq!(
            forms("echo '' \"\""),
            [
                ("echo".to_owned(), Quoting::Bare),
                (String::new(), Quoting::Single),
                (String::new(), Quoting::Double)
            ]
        );
        assert_eq!(forms("echo $'a b'")[1], ("a b".to_owned(), Quoting::Single));
        assert_eq!(forms("echo \"a \\\" \\$ \\\\ b\"")[1].0, "a \" $ \\ b");
        assert_eq!(forms("echo \"a \\n b\"")[1].0, "a \\n b");
        assert_eq!(forms("echo 'a\\b'")[1].0, "a\\b");
        assert_eq!(forms("echo ${HOME}/x \"${HOME}/y\"")[1].0, "${HOME}/x");
        assert_eq!(forms("echo a#b")[1].0, "a#b");
    }

    // the text inside a substitution, with `$( )` and with backticks, is part of the word, and the word is not known.
    #[test]
    fn a_substitution_says_what_is_inside_it() {
        let command =
            one("echo x$(kioku close a)y \"p `kioku note b` q\" $(echo $(kioku pin 1 a))");
        let texts: Vec<Vec<&str>> = command
            .words
            .iter()
            .map(|word| {
                word.parts
                    .iter()
                    .filter_map(|part| match part {
                        Part::Substitution { text, .. } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            texts,
            [
                vec![],
                vec!["kioku close a"],
                vec!["kioku note b"],
                vec!["echo $(kioku pin 1 a)"]
            ]
        );
        assert!(command.words.iter().skip(1).all(Word::has_substitution));
        assert!(
            command
                .words
                .first()
                .is_some_and(|word| !word.has_substitution())
        );
        let first = command.words.get(1).expect("a word");
        assert_eq!(first.text(), None);
        let inside: Vec<_> = first.substitutions().collect();
        assert_eq!(inside.len(), 1);
        assert_eq!(inside.first().map(|commands| commands.len()), Some(1));
        let nested = command.words.get(3).expect("a word");
        let outer = nested.substitutions().next().expect("a substitution");
        assert!(
            outer
                .first()
                .is_some_and(|c| c.words.iter().any(Word::has_substitution))
        );
        assert_eq!(outer.first().map(|c| c.depth), Some(1));
    }

    // heredocs: the body, whether the delimiter is quoted, and `<<-`; a here-string is not a heredoc.
    #[test]
    fn a_heredoc_has_its_body_and_a_here_string_is_not_one() {
        let command = one("cat <<'EOF'\nline one > x\nline 'two\nEOF");
        assert_eq!(command.heredocs.len(), 1);
        let doc = command.heredocs.first().expect("a heredoc");
        assert_eq!(doc.body, "line one > x\nline 'two\n");
        assert!(doc.delimiter_quoted && !doc.strip_tabs);
        let command = one("cat <<EOF\nbody\nEOF");
        assert!(
            command
                .heredocs
                .first()
                .is_some_and(|doc| !doc.delimiter_quoted && doc.body == "body\n")
        );
        let command = one("cat <<-\"END\"\n\tbody\n\tEND");
        let doc = command.heredocs.first().expect("a heredoc");
        assert!(doc.delimiter_quoted && doc.strip_tabs);
        assert_eq!(doc.body, "\tbody\n");
        let command = one("cat <<\\END\nx\nEND");
        assert!(
            command
                .heredocs
                .first()
                .is_some_and(|doc| doc.delimiter_quoted)
        );
        let two = parse("cat <<A; cat <<B\nfirst\nA\nsecond\nB\necho done", 0).expect("read");
        assert_eq!(two.len(), 3);
        let bodies: Vec<&str> = two
            .iter()
            .flat_map(|c| c.heredocs.iter().map(|d| d.body.as_str()))
            .collect();
        assert_eq!(bodies, ["first\n", "second\n"]);
        assert_eq!(two.last().map(|c| c.words.len()), Some(2));
        let here = parse("cat <<< EOF\nnot a body", 0).expect("read");
        assert_eq!(here.len(), 2);
        assert!(
            here.first()
                .is_some_and(|c| c.heredocs.is_empty() && c.here_strings.len() == 1)
        );
        let here = parse("cat <<< \"a b\"\nmore", 0).expect("read");
        assert_eq!(here.len(), 2);
        let strings: Vec<_> = here
            .first()
            .expect("a command")
            .here_strings
            .iter()
            .map(Word::text)
            .collect();
        assert_eq!(strings, [Some("a b".to_owned())]);
        assert!(
            here.first()
                .is_some_and(|c| c.heredocs.is_empty() && c.redirects.is_empty())
        );
        let open = one("cat <<EOF\nnever closed\nstill body");
        assert_eq!(
            open.heredocs.first().map(|doc| doc.body.as_str()),
            Some("never closed\nstill body\n")
        );
    }

    // redirections: the operator, the descriptor in front and the word of the target with how it was written.
    #[test]
    fn a_redirection_has_its_operator_its_descriptor_and_its_target() {
        let command = one("run 2> 'a b' >> c &> d 2>&1 <in >| e <&3 >&- 3<> f");
        let seen: Vec<Seen<'_>> = command
            .redirects
            .iter()
            .map(|r| {
                (
                    r.op,
                    r.fd.as_deref(),
                    r.target
                        .as_ref()
                        .map(|t| (t.text().unwrap_or_default(), t.quoting)),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                (
                    RedirectOp::Out,
                    Some("2"),
                    Some(("a b".to_owned(), Quoting::Single))
                ),
                (
                    RedirectOp::Append,
                    None,
                    Some(("c".to_owned(), Quoting::Bare))
                ),
                (
                    RedirectOp::Both,
                    None,
                    Some(("d".to_owned(), Quoting::Bare))
                ),
                (
                    RedirectOp::DupOut,
                    Some("2"),
                    Some(("1".to_owned(), Quoting::Bare))
                ),
                (RedirectOp::In, None, Some(("in".to_owned(), Quoting::Bare))),
                (
                    RedirectOp::Clobber,
                    None,
                    Some(("e".to_owned(), Quoting::Bare))
                ),
                (
                    RedirectOp::DupIn,
                    None,
                    Some(("3".to_owned(), Quoting::Bare))
                ),
                (
                    RedirectOp::DupOut,
                    None,
                    Some(("-".to_owned(), Quoting::Bare))
                ),
                (
                    RedirectOp::ReadWrite,
                    Some("3"),
                    Some(("f".to_owned(), Quoting::Bare))
                ),
            ]
        );
        assert_eq!(command.words.len(), 1);
        let ops: Vec<bool> = command.redirects.iter().map(|r| r.op.writes()).collect();
        assert_eq!(
            ops,
            [true, true, true, false, false, true, false, false, false]
        );
        let both = one("run &>> out");
        assert_eq!(
            both.redirects.first().map(|r| r.op),
            Some(RedirectOp::BothAppend)
        );
        let hanging = one("echo >");
        assert_eq!(
            hanging.redirects.first().map(|r| r.target.is_none()),
            Some(true)
        );
        let apart = parse("echo >; ls note.md", 0).expect("read");
        assert_eq!(apart.len(), 2);
        assert!(
            apart
                .first()
                .is_some_and(|c| c.redirects.first().is_some_and(|r| r.target.is_none()))
        );
        assert_eq!(apart.get(1).map(|c| c.words.len()), Some(2));
        let digits = one("echo 2 3");
        assert_eq!(digits.words.len(), 3);
        let spaced = one("echo a 2 > f");
        assert_eq!(spaced.words.len(), 3);
        assert_eq!(spaced.redirects.first().and_then(|r| r.fd.as_deref()), None);
    }

    // separators, comments and groups: where one command ends and the next begins.
    #[test]
    fn separators_comments_and_groups_split_the_commands() {
        let split = |text: &str| -> Vec<Vec<String>> {
            parse(text, 0)
                .expect("read")
                .iter()
                .map(|c| c.words.iter().filter_map(Word::text).collect())
                .collect()
        };
        assert_eq!(
            split("a b; c && d || e | f & g\nh"),
            [
                vec!["a", "b"],
                vec!["c"],
                vec!["d"],
                vec!["e"],
                vec!["f"],
                vec!["g"],
                vec!["h"]
            ]
        );
        assert_eq!(split("(a; b) && (c)"), [vec!["a"], vec!["b"], vec!["c"]]);
        assert_eq!(split("a # it's b\nc"), [vec!["a"], vec!["c"]]);
        assert_eq!(split("a # \"b\nc"), [vec!["a"], vec!["c"]]);
        assert_eq!(split("a #b"), [vec!["a"]]);
        assert_eq!(split("a\\\nb c"), [vec!["ab", "c"]]);
        assert_eq!(split("a \\\n b"), [vec!["a", "b"]]);
        assert_eq!(split("[[ a > b ]] && c"), [vec!["c"]]);
        assert_eq!(split("(( a > b )) || c"), [vec!["c"]]);
        assert_eq!(
            split("if [[ a > b ]]; then c; fi"),
            [vec!["if"], vec!["then", "c"], vec!["fi"]]
        );
        assert_eq!(split("echo [[ a ]]"), [vec!["echo", "[[", "a", "]]"]]);
        assert_eq!(split("a\n\n  \nb"), [vec!["a"], vec!["b"]]);
        assert!(split("").is_empty());
        assert!(split("   \n # only a comment").is_empty());
    }

    // a command that follows a pipe says so, also across a line break after the pipe; `||`, `&&`, `;` and a line
    // break by themselves do not link two commands.
    #[test]
    fn a_pipe_links_a_command_to_the_one_before() {
        let piped = |text: &str| -> Vec<bool> {
            parse(text, 0)
                .expect("read")
                .iter()
                .map(|c| c.piped)
                .collect()
        };
        assert_eq!(piped("a | b | c"), [false, true, true]);
        assert_eq!(piped("a |& b"), [false, true]);
        assert_eq!(piped("a |\n b"), [false, true]);
        assert_eq!(piped("a | \\\n b"), [false, true]);
        assert_eq!(piped("a || b"), [false, false]);
        assert_eq!(piped("a && b | c"), [false, false, true]);
        assert_eq!(piped("a | b; c"), [false, true, false]);
        assert_eq!(piped("a | b\nc"), [false, true, false]);
        assert_eq!(piped("a | b & c"), [false, true, false]);
        assert_eq!(piped("a ; b"), [false, false]);
        assert_eq!(piped("a | (b; c)"), [false, true, false]);
        let inside = parse("echo $(a | b)", 0).expect("read");
        let nested = inside
            .first()
            .and_then(|c| c.words.get(1))
            .and_then(|w| w.substitutions().next())
            .expect("a substitution");
        assert_eq!(
            nested.iter().map(|c| c.piped).collect::<Vec<_>>(),
            [false, true]
        );
    }

    // the level of each command is how many parentheses, substitutions and strings hold it; more than 100 is not read.
    #[test]
    fn a_hundred_levels_are_read_and_more_are_refused() {
        let commands = parse("a; (b; (c)); d $(e)", 0).expect("read");
        let levels: Vec<usize> = commands.iter().map(|c| c.depth).collect();
        assert_eq!(levels, [0, 1, 2, 0]);
        assert_eq!(parse("a", 100).map(|c| c.len()), Ok(1));
        assert_eq!(parse("a", 101), Err(TooDeep));
        assert_eq!(
            parse(&format!("{}a{}", "( ".repeat(100), " )".repeat(100)), 0).map(|c| c.len()),
            Ok(1)
        );
        assert_eq!(
            parse(&format!("{}a{}", "( ".repeat(101), " )".repeat(101)), 0),
            Err(TooDeep)
        );
        assert_eq!(
            parse(&format!("{}a{}", "(".repeat(500), ")".repeat(500)), 0).map(|c| c.len()),
            Ok(0)
        );
        assert_eq!(
            parse(&format!("{}a{}", "$(".repeat(100), ")".repeat(100)), 0).map(|c| c.len()),
            Ok(1)
        );
        assert_eq!(
            parse(&format!("{}a{}", "$(".repeat(101), ")".repeat(101)), 0),
            Err(TooDeep)
        );
        assert_eq!(
            parse(&format!("{}a{}", "`", "`"), 99).map(|c| c.len()),
            Ok(1)
        );
        assert_eq!(parse("`a`", 100), Err(TooDeep));
        assert_eq!(parse("( a )", 100), Err(TooDeep));
    }

    // an unclosed quote, substitution or heredoc runs to the end and does not fail.
    #[test]
    fn what_is_left_open_runs_to_the_end() {
        for text in [
            "echo 'abc",
            "echo \"abc",
            "echo $(abc",
            "echo `abc",
            "echo ${abc",
            "echo <<",
            "echo >",
            "echo \\",
            "echo $",
            "(",
            ")",
            "$(",
            "<<<",
            "&>",
        ] {
            assert!(parse(text, 0).is_ok(), "{text}");
        }
        let command = one("echo 'abc def");
        assert_eq!(
            command.words.get(1).and_then(Word::text),
            Some("abc def".to_owned())
        );
    }
}
