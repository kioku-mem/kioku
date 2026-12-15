//! Line scanners for things that must not appear in the repository.

/// What a scanner can find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A path inside a user's home folder.
    HomePath,
    /// An e-mail address that is not on a reserved domain.
    Email,
    /// An IPv4 address that is not local or reserved for documentation.
    NetworkAddress,
    /// A mark saying an automated tool wrote or signed the text.
    AuthorMark,
}

/// Which author marks apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkSet {
    /// Marks that are never ordinary prose, for file contents.
    Content,
    /// The same plus the generic phrases, for commit messages.
    Message,
}

impl Kind {
    /// A short description that does not repeat the text found.
    #[must_use]
    pub fn describe(self) -> &'static str {
        match self {
            Self::HomePath => "path inside a user's home folder",
            Self::Email => "e-mail address",
            Self::NetworkAddress => "network address",
            Self::AuthorMark => "author mark",
        }
    }
}

/// Everything found in one line.
#[must_use]
pub fn line(text: &str, marks: MarkSet) -> Vec<Kind> {
    let mut found = Vec::new();
    if home_path(text) {
        found.push(Kind::HomePath);
    }
    if email(text) {
        found.push(Kind::Email);
    }
    if network_address(text) {
        found.push(Kind::NetworkAddress);
    }
    if author_mark(text, marks) {
        found.push(Kind::AuthorMark);
    }
    found
}

// The patterns are joined at run time so this file does not contain what it looks for.

fn home_path(text: &str) -> bool {
    let folders = [["/ho", "me/"].concat(), ["/Us", "ers/"].concat()];
    let unix = folders.iter().any(|folder| {
        text.match_indices(folder.as_str()).any(|(at, _)| {
            let rest = text.get(at.saturating_add(folder.len())..);
            rest.and_then(|r| r.chars().next())
                .is_some_and(char::is_alphanumeric)
        })
    });
    unix || windows_user_path(text)
}

fn windows_user_path(text: &str) -> bool {
    let lower = text.to_lowercase();
    let marker = ["us", "ers"].concat();
    lower.match_indices(':').any(|(at, _)| {
        let mut backwards = lower.get(..at).unwrap_or("").chars().rev();
        let drive = backwards.next().is_some_and(|c| c.is_ascii_alphabetic())
            && backwards.next().is_none_or(|c| !c.is_alphanumeric());
        let after = lower.get(at.saturating_add(1)..).unwrap_or("");
        let rest = after.trim_start_matches(['\\', '/']);
        let next = rest
            .strip_prefix(marker.as_str())
            .and_then(|r| r.chars().next());
        drive && rest.len() != after.len() && matches!(next, Some('\\' | '/'))
    })
}

fn email(text: &str) -> bool {
    text.match_indices('@').any(|(at, _)| {
        let local = text.get(..at).and_then(|s| s.chars().next_back());
        let local_ok = local.is_some_and(|c| c.is_alphanumeric() || "._%+-".contains(c));
        let rest = text.get(at.saturating_add(1)..).unwrap_or("");
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '.' || c == '-'))
            .unwrap_or(rest.len());
        let domain = rest.get(..end).unwrap_or("").trim_matches('.');
        local_ok && looks_like_host(domain) && !reserved_domain(domain)
    })
}

fn looks_like_host(domain: &str) -> bool {
    let last_has_letter = domain
        .rsplit('.')
        .next()
        .is_some_and(|label| label.chars().any(|c| c.is_ascii_alphabetic()));
    domain.chars().next().is_some_and(char::is_alphanumeric)
        && last_has_letter
        && !version_tag(domain)
        && !commit_id(domain)
}

/// Whether the text after the `@` is a whole commit id, as in an action pinned by its commit, and not a host: forty
/// digits and small letters from `a` to `f`, and nothing else.
fn commit_id(domain: &str) -> bool {
    domain.len() == 40
        && domain
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// Whether the text after the `@` is a version tag, as in a pinned action (`checkout@v4`), and not a host.
fn version_tag(domain: &str) -> bool {
    domain.strip_prefix('v').is_some_and(|rest| {
        !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '.')
    })
}

fn reserved_domain(domain: &str) -> bool {
    let lower = domain.to_lowercase();
    let mut labels = lower.rsplit('.');
    let last = labels.next().unwrap_or("");
    let before = labels.next().unwrap_or("");
    matches!(last, "invalid" | "example" | "test" | "localhost") || before == "example"
}

fn network_address(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .any(|run| is_public_address(run.trim_matches('.')))
}

fn is_public_address(run: &str) -> bool {
    let octets: Vec<u8> = run
        .split('.')
        .map_while(|part| {
            if part.is_empty() || part.len() > 3 {
                None
            } else {
                part.parse().ok()
            }
        })
        .collect();
    let local = matches!(
        octets.as_slice(),
        [127, ..] | [0, 0, 0, 0] | [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _]
    );
    run.split('.').count() == 4 && octets.len() == 4 && !local
}

fn marks(set: MarkSet) -> Vec<String> {
    let mut pairs = vec![
        ["co-auth", "ored-by"],
        ["no", "reply@"],
        ["generated ", "with claude"],
        ["generated ", "by claude"],
        ["written ", "by claude"],
        ["generated ", "by an ai"],
        ["written ", "by an ai"],
        ["generated ", "by ai"],
        ["written ", "by ai"],
    ];
    if set == MarkSet::Message {
        pairs.extend([["generated ", "with"], ["generated ", "by"]]);
    }
    pairs.iter().map(|pair| pair.concat()).collect()
}

fn author_mark(text: &str, set: MarkSet) -> bool {
    let words = text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    marks(set).iter().any(|mark| words.contains(mark.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(text: &str, marks: MarkSet, kind: Kind) -> bool {
        line(text, marks).contains(&kind)
    }

    fn found(text: &str, kind: Kind) -> bool {
        has(text, MarkSet::Content, kind)
    }

    #[test]
    fn a_home_directory_path_is_found() {
        let unix = ["/", "home", "/", "alice", "/store"].concat();
        let mac = ["/", "Users", "/", "bob", "/work"].concat();
        let windows = ["C", ":", "\\", "Users", "\\", "carol", "\\x"].concat();
        let escaped = ["D", ":", "\\\\", "Users", "\\\\", "dan"].concat();
        for path in [unix, mac, windows, escaped] {
            assert!(
                found(&format!("// kept in {path}"), Kind::HomePath),
                "{path}"
            );
        }
    }

    #[test]
    fn a_placeholder_or_a_bare_folder_is_not_a_home_path() {
        for path in [
            ["/", "home", "/<user>/x"].concat(),
            ["/", "home", "/"].concat(),
            "url:/users/1".to_owned(),
        ] {
            assert!(!found(&path, Kind::HomePath), "{path}");
        }
    }

    #[test]
    fn a_real_email_address_is_found() {
        assert!(found(
            &["alice", "@", "mail", ".", "org"].concat(),
            Kind::Email
        ));
        assert!(found(&["user", "@", "host"].concat(), Kind::Email));
    }

    // an action pinned by its whole commit id is not an address; anything else made of the same letters still is one.
    #[test]
    fn an_action_pinned_by_its_commit_is_not_an_email() {
        let id = "d3f86a106a0bac45b974a628896c90dbdf5c8093";
        let pinned = format!("uses: actions/download-artifact@{id} # v4");
        assert!(!found(&pinned, Kind::Email), "{pinned}");
        let short = ["user", "@", "d3f86a106a0b"].concat();
        assert!(found(&short, Kind::Email), "{short}");
        let host = ["user", "@", id, ".", "org"].concat();
        assert!(found(&host, Kind::Email), "{host}");
        let upper = ["user", "@", &id.to_uppercase()].concat();
        assert!(found(&upper, Kind::Email), "{upper}");
    }

    #[test]
    fn reserved_domains_and_package_pins_are_not_emails() {
        for text in [
            "dev@kioku.invalid",
            "someone@example.com",
            "a@mail.example.org",
            "x@y.test",
            "serde@1.0.0",
            "time@=0.1.45",
            "uses: actions/checkout@v4",
            "tool@v1.2.3",
            "n @ 1..=5",
        ] {
            assert!(!found(text, Kind::Email), "{text}");
        }
    }

    #[test]
    fn a_network_address_is_found_unless_local_or_for_documentation() {
        assert!(found(
            &format!("ssh {}", ["10", "1", "2", "3"].join(".")),
            Kind::NetworkAddress
        ));
        for text in [
            "127.0.0.1",
            "0.0.0.0",
            "192.0.2.7",
            "1.100.0",
            "version 0.1.45",
        ] {
            assert!(!found(text, Kind::NetworkAddress), "{text}");
        }
    }

    #[test]
    fn author_marks_are_found_in_both_sets() {
        let trailer = ["Co-Authored", "-By: X <x@example.com>"].concat();
        assert!(has(&trailer, MarkSet::Content, Kind::AuthorMark));
        assert!(has(&trailer, MarkSet::Message, Kind::AuthorMark));
        let signed = ["Generated ", "with Claude"].concat();
        assert!(has(&signed, MarkSet::Content, Kind::AuthorMark));
    }

    #[test]
    fn generic_phrases_count_only_in_messages() {
        let phrase = ["generated ", "by the counter"].concat();
        assert!(!has(&phrase, MarkSet::Content, Kind::AuthorMark));
        assert!(has(&phrase, MarkSet::Message, Kind::AuthorMark));
    }

    #[test]
    fn plain_text_has_no_findings() {
        assert_eq!(
            line("// Returns the number of items.", MarkSet::Message),
            vec![]
        );
    }
}
