//! Parsing and prefix matching of absolute Windows folder paths (`C:\...`, `C:/...`, UNC and `\\?\` forms).

use std::path::Path;

/// Whether `text` begins like an absolute Windows path (drive letter or UNC prefix).
pub(crate) fn is_windows_abs(text: &str) -> bool {
    text.starts_with(r"\\")
        || matches!(
            text.as_bytes(),
            [first, b':', ..] if first.is_ascii_alphabetic()
        )
}

fn clean_windows_rest(rest: &str) -> Option<Vec<&str>> {
    if rest.is_empty() {
        return None;
    }
    let parts: Vec<&str> = rest.split(['/', '\\']).collect();
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return None;
    }
    Some(parts)
}

fn unc_parts(after: &str) -> Option<(String, Vec<&str>)> {
    let (server, tail) = after.split_once(['/', '\\'])?;
    if server.is_empty() || server == "." || server == ".." {
        return None;
    }
    let (share, rest) = match tail.split_once(['/', '\\']) {
        Some((share, rest)) => (share, Some(rest)),
        None => (tail, None),
    };
    if share.is_empty() || share == "." || share == ".." {
        return None;
    }
    let parts = match rest {
        Some(rest) => clean_windows_rest(rest)?,
        None => Vec::new(),
    };
    let root = format!(
        "unc:{}/{}",
        server.to_ascii_lowercase(),
        share.to_ascii_lowercase()
    );
    Some((root, parts))
}

fn drive_parts(text: &str) -> Option<(String, Vec<&str>)> {
    let [first, b':', sep, ..] = text.as_bytes() else {
        return None;
    };
    if !first.is_ascii_alphabetic() || (*sep != b'\\' && *sep != b'/') {
        return None;
    }
    let rest = text.get(3..)?;
    let parts = clean_windows_rest(rest)?;
    Some((
        format!("drive:{}", (*first as char).to_ascii_uppercase()),
        parts,
    ))
}

/// Splits a clean absolute Windows path into its normalized root (`drive:C` or `unc:server/share`) and path parts.
pub(crate) fn windows_parts(text: &str) -> Option<(String, Vec<&str>)> {
    if text.chars().any(char::is_control) {
        return None;
    }
    if let Some(long) = text.strip_prefix(r"\\?\") {
        if let Some(prefix) = long.get(..4)
            && prefix.eq_ignore_ascii_case(r"unc\")
        {
            return unc_parts(long.get(4..)?);
        }
        return drive_parts(long);
    }
    if let Some(after) = text.strip_prefix(r"\\") {
        return unc_parts(after);
    }
    drive_parts(text)
}

/// Returns the relative path from `base` to `candidate`, joined with `/`, when both are clean Windows absolute paths
/// sharing the same root and leading segments.
pub(crate) fn strip_windows_prefix(base: &Path, candidate: &Path) -> Option<String> {
    let (base_root, base_parts) = windows_parts(base.to_str()?)?;
    let (cand_root, cand_parts) = windows_parts(candidate.to_str()?)?;
    if base_root != cand_root || cand_parts.len() < base_parts.len() {
        return None;
    }
    if cand_parts.get(..base_parts.len())? != base_parts.as_slice() {
        return None;
    }
    Some(cand_parts.get(base_parts.len()..)?.join("/"))
}
