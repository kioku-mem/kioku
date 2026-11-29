//! The threshold at which Claude Code compacts the conversation by itself, which the warning of a full window repeats: the
//! window of the model, moved by the environment and the settings, less the room for the answer and a margin. `None` when
//! the automatic compact is turned off or there is no threshold to speak of.

use super::figures::{
    COMPACT_MARGIN, DECLARED_DIGITS, OUTPUT_RESERVE, WINDOW_LARGE, WINDOW_LEAST, WINDOW_SMALL,
};
use super::settings::{Env, Settings};
use serde_json::Value;

/// What the record says that the threshold needs.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Seen<'a> {
    /// The model of the last real message of the assistant.
    pub(super) model: Option<&'a str>,
    /// The tokens at which the last automatic compact of the record cut.
    pub(super) cut: Option<u64>,
}

const WINDOW_VAR: &str = "CLAUDE_CODE_AUTO_COMPACT_WINDOW";
const PERCENT_VAR: &str = "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE";
const DECLARED_VAR: &str = "CLAUDE_CODE_MAX_CONTEXT_TOKENS";
const NO_LARGE_VAR: &str = "CLAUDE_CODE_DISABLE_1M_CONTEXT";
const OFF_VARS: [&str; 2] = ["DISABLE_AUTO_COMPACT", "DISABLE_COMPACT"];

/// Whether a value says yes: `1`, `true`, `yes` or `on`, in any case and with blanks around.
fn is_yes(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn flag(env: Env<'_>, name: &str) -> bool {
    env(name).is_some_and(|value| is_yes(&value))
}

/// A number written with digits and, if at all, a point and more digits, as a fraction of two whole numbers.
fn fraction(text: &str) -> Option<(u128, u128)> {
    let (whole, part) = match text.split_once('.') {
        Some((whole, part)) => (whole, Some(part)),
        None => (text, None),
    };
    let digits = |piece: &str| !piece.is_empty() && piece.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || part.is_some_and(|piece| !digits(piece)) {
        return None;
    }
    let decimals = u32::try_from(part.map_or(0, str::len)).ok()?;
    let joined = format!("{whole}{}", part.unwrap_or(""));
    Some((joined.parse().ok()?, 10_u128.checked_pow(decimals)?))
}

/// The window that the variable asks for: digits, with `k` or `m` after them to say thousands or millions.
fn asked_by_env(env: Env<'_>) -> Option<u64> {
    let value = env(WINDOW_VAR)?;
    let text = value.trim();
    let (number, scale) = match text.chars().last() {
        Some('k' | 'K') => (text.strip_suffix(['k', 'K'])?, 1_000_u128),
        Some('m' | 'M') => (text.strip_suffix(['m', 'M'])?, 1_000_000),
        _ => (text, 1),
    };
    let (top, bottom) = fraction(number)?;
    if scale == 1 && number.contains('.') {
        return None;
    }
    let window = u64::try_from(top.checked_mul(scale)?.checked_div(bottom)?).ok()?;
    (window > 0).then_some(window.max(WINDOW_LEAST))
}

fn usable(value: &Value) -> Option<u64> {
    value.as_u64().filter(|window| *window >= WINDOW_LEAST)
}

/// The window that the settings ask for, file by file from the one that binds most: the one of the model in use, then the
/// one of all. The text `auto` for the model ends the search, and the window of the model holds.
fn asked_by_settings(settings: &[Settings], model: Option<&str>) -> Option<u64> {
    for file in settings {
        let own = model.and_then(|name| {
            file.get("modelSettings")?
                .get(name)?
                .get("autoCompactWindow")
        });
        if own.and_then(Value::as_str) == Some("auto") {
            return None;
        }
        if let Some(window) = own.and_then(usable) {
            return Some(window);
        }
        if let Some(window) = file.get("autoCompactWindow").and_then(usable) {
            return Some(window);
        }
    }
    None
}

/// The window that a gateway declares for a model that Claude Code does not know: every name with `claude` in it counts as
/// known, and one with `[1m]` is not for sale unless the large window is turned off.
fn declared(env: Env<'_>, model: &str, no_large: bool) -> Option<u64> {
    let lower = model.to_ascii_lowercase();
    if lower.contains("claude") || (lower.contains("[1m]") && !no_large) {
        return None;
    }
    let value = env(DECLARED_VAR)?;
    let good = !value.is_empty()
        && value.len() <= DECLARED_DIGITS
        && value.bytes().all(|byte| byte.is_ascii_digit());
    good.then(|| value.parse::<u64>().ok())
        .flatten()
        .filter(|n| *n > 0)
}

/// The window of the model: the large one, the small one when the large one is turned off, or the one declared.
fn model_window(env: Env<'_>, model: Option<&str>) -> u64 {
    let no_large = flag(env, NO_LARGE_VAR);
    let base = if no_large { WINDOW_SMALL } else { WINDOW_LARGE };
    model
        .and_then(|name| declared(env, name, no_large))
        .unwrap_or(base)
}

/// The threshold that the percent of the environment gives: it applies to the window less the room of the answer.
fn percent_threshold(env: Env<'_>, room: u64) -> Option<u64> {
    let (top, bottom) = fraction(&env(PERCENT_VAR)?)?;
    let whole = bottom.checked_mul(100)?;
    if top == 0 || top > whole {
        return None;
    }
    u64::try_from(u128::from(room).checked_mul(top)?.checked_div(whole)?).ok()
}

/// Whether the settings leave the automatic compact on: the first file that says it with a boolean decides.
fn compact_is_on(settings: &[Settings]) -> bool {
    settings
        .iter()
        .find_map(|file| file.get("autoCompactEnabled").and_then(Value::as_bool))
        .unwrap_or(true)
}

/// The threshold of the automatic compact, in tokens.
pub(super) fn compact_threshold(
    env: Env<'_>,
    settings: &[Settings],
    seen: Seen<'_>,
) -> Option<u64> {
    if OFF_VARS.iter().any(|name| flag(env, name)) || !compact_is_on(settings) {
        return None;
    }
    let own = model_window(env, seen.model);
    let asked = asked_by_env(env).or_else(|| asked_by_settings(settings, seen.model));
    let window = asked.map_or(own, |asked| asked.min(own));
    let room = window.saturating_sub(OUTPUT_RESERVE);
    let mut threshold = room.saturating_sub(COMPACT_MARGIN);
    if let Some(lower) = percent_threshold(env, room) {
        threshold = threshold.min(lower);
    }
    if let Some(cut) = seen.cut {
        threshold = threshold.min(cut);
    }
    (threshold > 0).then_some(threshold)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    fn settings(value: &Value) -> Vec<Settings> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_object().cloned())
            .collect()
    }

    fn of(pairs: &[(&str, &str)], files: &Value, model: Option<&str>) -> Option<u64> {
        let seen = Seen { model, cut: None };
        compact_threshold(&env(pairs), &settings(files), seen)
    }

    // the window less the room of the answer and the margin; a window of the settings; with none, the large window.
    #[test]
    fn the_threshold_is_the_window_less_the_reserve_and_the_margin() {
        let none = json!([]);
        assert_eq!(of(&[], &none, None), Some(967_000));
        assert_eq!(of(&[(NO_LARGE_VAR, "1")], &none, None), Some(167_000));
        let window = json!([{"autoCompactWindow": 433_000}]);
        assert_eq!(of(&[], &window, None), Some(400_000));
        assert_eq!(of(&[(NO_LARGE_VAR, "yes")], &window, None), Some(167_000));
    }

    // the window of the variable: with its letter, with decimals, rising to the least and falling to the model.
    #[test]
    fn the_window_of_the_variable_is_read_with_its_letter() {
        let read = |text: &str| asked_by_env(&env(&[(WINDOW_VAR, text)]));
        for (text, window) in [
            ("300000", Some(300_000)),
            ("500k", Some(500_000)),
            ("500K", Some(500_000)),
            ("1M", Some(1_000_000)),
            ("1m", Some(1_000_000)),
            ("0.5M", Some(500_000)),
            ("0.45m", Some(450_000)),
            ("50000", Some(100_000)),
            ("200", Some(100_000)),
            (" 300000 ", Some(300_000)),
            ("300000.5", None),
            ("abc", None),
            ("", None),
            ("0", None),
            ("-5", None),
            ("k", None),
            ("5 k", None),
            ("1e3", None),
        ] {
            assert_eq!(read(text), window, "{text:?}");
        }
    }

    // a fraction is digits and one point between digits; anything else is not a number.
    #[test]
    fn a_fraction_is_digits_and_one_point() {
        assert_eq!(fraction("50"), Some((50, 1)));
        assert_eq!(fraction("50.5"), Some((505, 10)));
        assert_eq!(fraction("007"), Some((7, 1)));
        for bad in [
            "", ".5", "50.", "+5", "-5", " 5", "5e1", "5.5.5", "5,5", "\u{663}",
        ] {
            assert_eq!(fraction(bad), None, "{bad:?}");
        }
        assert_eq!(fraction(&"9".repeat(60)), None);
    }

    // the percent lowers the threshold and never raises it; one hundred and more than a hundred leave the normal one.
    #[test]
    fn the_percent_only_lowers() {
        let window = json!([{"autoCompactWindow": 433_000}]);
        let with = |text: &str| of(&[(PERCENT_VAR, text)], &window, None);
        assert_eq!(with("50"), Some(206_500));
        assert_eq!(with("50.5"), Some(208_565));
        assert_eq!(with("99"), Some(400_000));
        assert_eq!(with("100"), Some(400_000));
        for bad in ["0", "0.0", "101", "100.5", "abc", "+50", " 50", "50%", ""] {
            assert_eq!(with(bad), Some(400_000), "{bad:?}");
        }
    }

    // a declared window holds for a name that is not known, and for no other.
    #[test]
    fn a_declared_window_holds_for_a_name_that_is_not_known() {
        let none = json!([]);
        let with = |model: &str, extra: &[(&str, &str)]| {
            let mut pairs = vec![(DECLARED_VAR, "400000")];
            pairs.extend_from_slice(extra);
            of(&pairs, &none, Some(model))
        };
        assert_eq!(with("gateway", &[]), Some(367_000));
        assert_eq!(with("gateway[1m]", &[]), Some(967_000));
        assert_eq!(with("gateway[1M]", &[(NO_LARGE_VAR, "1")]), Some(367_000));
        assert_eq!(with("Claude-Opus", &[]), Some(967_000));
        assert_eq!(of(&[(DECLARED_VAR, "400000")], &none, None), Some(967_000));
        for bad in ["", "0", "abc", "-1", "+5", "4e5", "1234567890123"] {
            let pairs = [(DECLARED_VAR, bad)];
            assert_eq!(of(&pairs, &none, Some("gateway")), Some(967_000), "{bad:?}");
        }
        let twelve = [(DECLARED_VAR, "123456789012")];
        assert_eq!(
            of(&twelve, &none, Some("gateway")),
            Some(123_456_789_012 - 33_000)
        );
    }

    // the window of a model comes before the one of all in the same file, `auto` ends the search, and what is not a whole
    // number of 100000 or more is skipped.
    #[test]
    fn the_window_of_a_model_comes_first() {
        let files = json!([{"autoCompactWindow": 300_000, "modelSettings": {"m": {"autoCompactWindow": 200_000}}}]);
        assert_eq!(
            asked_by_settings(&settings(&files), Some("m")),
            Some(200_000)
        );
        assert_eq!(
            asked_by_settings(&settings(&files), Some("other")),
            Some(300_000)
        );
        let auto = json!([{"modelSettings": {"m": {"autoCompactWindow": "auto"}}}, {"autoCompactWindow": 300_000}]);
        assert_eq!(asked_by_settings(&settings(&auto), Some("m")), None);
        assert_eq!(
            asked_by_settings(&settings(&auto), Some("other")),
            Some(300_000)
        );
        let low = json!([{"autoCompactWindow": 99_999}, {"autoCompactWindow": 150_000.5}, {"autoCompactWindow": 100_000}]);
        assert_eq!(asked_by_settings(&settings(&low), None), Some(100_000));
    }

    // the first file that says it with a boolean decides whether the automatic compact is on.
    #[test]
    fn the_first_boolean_decides_whether_the_compact_is_on() {
        assert!(compact_is_on(&settings(&json!([]))));
        assert!(!compact_is_on(&settings(
            &json!([{"autoCompactEnabled": false}, {"autoCompactEnabled": true}])
        )));
        assert!(compact_is_on(&settings(
            &json!([{"autoCompactEnabled": "no"}, {"autoCompactEnabled": true}])
        )));
        assert!(compact_is_on(&settings(
            &json!([{"autoCompactEnabled": 0}, {}])
        )));
    }

    // the cut of the last automatic compact lowers the threshold, never raises it, and a threshold of zero is no threshold.
    #[test]
    fn a_cut_lowers_the_threshold_and_zero_is_none() {
        let window = json!([{"autoCompactWindow": 433_000}]);
        let low = |cut: Option<u64>| {
            compact_threshold(&env(&[]), &settings(&window), Seen { model: None, cut })
        };
        assert_eq!(low(Some(167_000)), Some(167_000));
        assert_eq!(low(Some(999_000)), Some(400_000));
        assert_eq!(low(Some(0)), None);
        assert_eq!(
            of(&[(DECLARED_VAR, "30000")], &json!([]), Some("gateway")),
            None
        );
    }
}
