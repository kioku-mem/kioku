//! The keys that tell a close of the turn what was already bounced: a 64-bit digest, written here and fixed between
//! versions, of a drawer and a file, of a commit or of a whole drawer, and the tail of the notice that carries them.

/// The most keys a notice carries.
pub(crate) const MAX_KEYS: usize = 50;
/// What opens the tail of a notice, which is the last thing in it.
pub(crate) const TAIL_OPEN: &str = " (bounce: ";

/// The 64-bit FNV-1a digest of some bytes, as 16 lowercase letters of hexadecimal. It does not come from the standard
/// library, whose hasher may change from one version to another: a key written today is read by every later version.
pub(crate) fn digest(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The key of a file: its drawer, the folder of the drawer it is in and its path inside that folder.
pub(crate) fn file_key(drawer: &str, folder: &str, inside: &str) -> String {
    digest(&format!("{drawer}\0{folder}\0{inside}"))
}

/// The key of a commit in a drawer.
pub(crate) fn commit_key(drawer: &str) -> String {
    digest(&format!("commit\0{drawer}"))
}

/// The key that says that everything written in a drawer, in this step, was bounced.
pub(crate) fn mark_key(drawer: &str) -> String {
    digest(&format!("all\0{drawer}"))
}

/// The tail that a notice ends with: the keys, between spaces, inside parentheses.
pub(crate) fn tail(keys: &[String]) -> String {
    format!("{TAIL_OPEN}{})", keys.join(" "))
}

fn is_key(word: &str) -> bool {
    word.len() == 16
        && word
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The keys that a notice says it bounced: those of its last tail, which is the one the hook wrote at the end. A text
/// that imitates a tail anywhere else, a file name for one, is before it and is not read.
pub(crate) fn keys_of(notice: &str) -> Vec<String> {
    let Some((_, after)) = notice.rsplit_once(TAIL_OPEN) else {
        return Vec::new();
    };
    let Some(inside) = after.strip_suffix(')') else {
        return Vec::new();
    };
    inside
        .split(' ')
        .filter(|word| is_key(word))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // the digest is FNV-1a over the bytes and always gives the same: the published test values, and the keys of this
    // program, which must not change from one version to another.
    #[test]
    fn the_digest_is_fixed() {
        for (text, expected) in [
            ("", "cbf29ce484222325"),
            ("a", "af63dc4c8601ec8c"),
            ("foobar", "85944171f73967e8"),
            ("commit\0forge", "167a36aaf8598d93"),
            ("all\0forge", "bf5963e6c19ba5eb"),
            ("forge\0projects/forge\0src/gate.rs", "45731ff6e641d9f3"),
        ] {
            assert_eq!(digest(text), expected, "{text:?}");
        }
        assert_eq!(commit_key("forge"), "167a36aaf8598d93");
        assert_eq!(mark_key("forge"), "bf5963e6c19ba5eb");
        assert_eq!(
            file_key("forge", "projects/forge", "src/gate.rs"),
            "45731ff6e641d9f3"
        );
        assert_eq!(file_key("forge", ".", "a.rs").len(), 16);
    }

    // a tail is read back, the last one counts, and what is not a key is not one.
    #[test]
    fn a_tail_gives_its_keys_back_and_the_last_tail_is_the_one() {
        let keys = vec![digest("a"), digest("b")];
        let text = format!("Before closing: {}.{}", "x", tail(&keys));
        assert_eq!(keys_of(&text), keys);
        let forged = format!(
            "a name (bounce: {} ) and more{}",
            digest("fake"),
            tail(&keys)
        );
        assert_eq!(keys_of(&forged), keys);
        assert!(keys_of("no tail here").is_empty());
        assert!(keys_of(&format!("x{TAIL_OPEN}{} and text", digest("a"))).is_empty());
        assert_eq!(
            keys_of(&format!("x{TAIL_OPEN}{} short zz)", digest("a"))),
            [digest("a")]
        );
        assert!(keys_of(&format!("x{TAIL_OPEN}0123456789ABCDEF)")).is_empty());
        // a word of more or of fewer than sixteen letters is not a key.
        assert!(keys_of(&format!("x{TAIL_OPEN}{}0)", digest("a"))).is_empty());
        assert!(keys_of(&format!("x{TAIL_OPEN}{})", &digest("a")[..15])).is_empty());
    }
}
