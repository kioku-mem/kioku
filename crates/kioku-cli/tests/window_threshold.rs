//! The threshold at which the platform compacts by itself, as the warning of a full window repeats it: the window of the
//! model less the room kept for the answer and a margin, moved by the variables of the environment, the percent, the
//! window that a gateway declares, the cut that the last automatic compact left in the record, and the switches that turn
//! the compact off. The warning is given at ninety percent of it, with whole numbers.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/window.rs"]
mod window;

use serde_json::json;
use window::{MODEL, Record, Res, Window, assistant, cut, said};

const ENV_WINDOW: &str = "CLAUDE_CODE_AUTO_COMPACT_WINDOW";
const PERCENT: &str = "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE";
const DECLARED: &str = "CLAUDE_CODE_MAX_CONTEXT_TOKENS";
const NO_1M: &str = "CLAUDE_CODE_DISABLE_1M_CONTEXT";

// the window of the settings less 20000 for the answer and 13000 of margin is the threshold, and with no window anywhere
// the model of one million gives 967000.
#[test]
fn the_threshold_is_the_window_less_the_reserve_and_the_margin() -> Res<()> {
    let win = Window::new()?;
    win.threshold_is(400_000, &[], MODEL)?;
    win.user("{}")?;
    win.threshold_is(967_000, &[], MODEL)
}

// a threshold that does not end in zero puts ninety percent in a fraction: the whole number that reaches it warns, and
// the one below does not.
#[test]
fn ninety_percent_is_counted_with_whole_numbers() -> Res<()> {
    let win = Window::new()?;
    win.user(r#"{"autoCompactWindow": 433001}"#)?;
    win.threshold_is(400_001, &[], MODEL)?;
    win.user(r#"{"autoCompactWindow": 433007}"#)?;
    win.threshold_is(400_007, &[], MODEL)
}

// a count that overflows when multiplied still warns: the comparison does not wrap.
#[test]
fn a_huge_count_warns_without_overflowing() -> Res<()> {
    let win = Window::new()?;
    let big = Record::default().with(&said(9_000_000_000_000_000_000));
    assert!(win.warns(window::PROMPT, &big, &[])?);
    Ok(())
}

// the window of the environment is read with its letter: `k` and `m` in both cases, with decimals, with blanks around;
// below 100000 it rises to 100000 and above one million it falls to it; what cannot be read is ignored.
#[test]
fn the_window_of_the_environment_is_read_as_the_platform_reads_it() -> Res<()> {
    let win = Window::new()?;
    for (value, threshold) in [
        ("300000", 267_000),
        ("500k", 467_000),
        ("500K", 467_000),
        ("1M", 967_000),
        ("1m", 967_000),
        ("2000000", 967_000),
        ("50000", 67_000),
        ("200", 67_000),
        (" 300000 ", 267_000),
        ("0.5M", 467_000),
        ("0.5m", 467_000),
        ("0.45m", 417_000),
        ("433k", 400_000),
        ("433K", 400_000),
        ("abc", 400_000),
        ("", 400_000),
        ("0", 400_000),
        ("-5", 400_000),
    ] {
        win.threshold_is(threshold, &[(ENV_WINDOW, value)], MODEL)
            .map_err(|e| format!("{value:?}: {e}"))?;
    }
    Ok(())
}

// the percent only lowers the threshold, is read with digits and at most one point, and is more than 0 and at most 100.
#[test]
fn the_percent_only_lowers_the_threshold() -> Res<()> {
    let win = Window::new()?;
    for (value, threshold) in [
        ("50", 206_500),
        ("50.5", 208_565),
        ("99", 400_000),
        ("100", 400_000),
        ("99.9", 400_000),
        ("100.0", 400_000),
    ] {
        win.threshold_is(threshold, &[(PERCENT, value)], MODEL)
            .map_err(|e| format!("{value:?}: {e}"))?;
    }
    for bad in [
        "abc", "0", "0.0", "101", "100.5", "-5", "+50", " 50", "50 ", "5e1", "50%", ".5", "50.",
        "5_0", "",
    ] {
        win.threshold_is(400_000, &[(PERCENT, bad)], MODEL)
            .map_err(|e| format!("{bad:?}: {e}"))?;
    }
    win.user("{}")?;
    win.threshold_is(490_000, &[(PERCENT, "50")], MODEL)
}

// the switches that turn the compact off give no threshold, in each form of yes and with blanks and capitals; any
// other value turns nothing off.
#[test]
fn the_switches_that_turn_the_compact_off_give_no_threshold() -> Res<()> {
    let win = Window::new()?;
    for name in ["DISABLE_AUTO_COMPACT", "DISABLE_COMPACT"] {
        for yes in ["1", "true", "yes", "on", "TRUE", "Yes", " on ", "ON"] {
            win.no_threshold(&[(name, yes)], MODEL)
                .map_err(|e| format!("{name}={yes:?}: {e}"))?;
        }
        for no in ["0", "false", "no", "off", "", "abc", "2"] {
            win.threshold_is(400_000, &[(name, no)], MODEL)
                .map_err(|e| format!("{name}={no:?}: {e}"))?;
        }
    }
    Ok(())
}

// the window of 200000 when the one of a million is turned off, also above the window of the settings and below the one
// that the environment asks for.
#[test]
fn the_window_of_two_hundred_thousand() -> Res<()> {
    let win = Window::new()?;
    win.user("{}")?;
    for yes in ["1", "true", "yes", "on", "TRUE", " on "] {
        win.threshold_is(167_000, &[(NO_1M, yes)], MODEL)
            .map_err(|e| format!("{yes:?}: {e}"))?;
    }
    for no in ["0", "false", "no", "off", ""] {
        win.threshold_is(967_000, &[(NO_1M, no)], MODEL)
            .map_err(|e| format!("{no:?}: {e}"))?;
    }
    win.user(r#"{"autoCompactWindow": 433000}"#)?;
    win.threshold_is(167_000, &[(NO_1M, "1")], MODEL)?;
    win.threshold_is(117_000, &[(NO_1M, "1"), (ENV_WINDOW, "150000")], MODEL)
}

// a window declared for a model the platform does not know: with a name that has no `claude` in it and no `[1m]` it holds
// by itself; with `[1m]` only when the window of a million is turned off; never for a name with `claude` in any case.
#[test]
fn a_declared_window_holds_for_a_model_that_is_not_recognised() -> Res<()> {
    let win = Window::new()?;
    win.user("{}")?;
    win.threshold_is(367_000, &[(DECLARED, "400000")], "my-gateway-model")?;
    win.threshold_is(117_000, &[(DECLARED, "150000")], "my-gateway-model")?;
    for bad in ["abc", "0", "-1", " 400000", "400000x", "4e5", ""] {
        win.threshold_is(967_000, &[(DECLARED, bad)], "my-gateway-model")
            .map_err(|e| format!("{bad:?}: {e}"))?;
    }
    win.threshold_is(
        367_000,
        &[(DECLARED, "400000"), (ENV_WINDOW, "900000")],
        "my-gateway-model",
    )?;
    win.threshold_is(967_000, &[(DECLARED, "400000")], "my-gateway-model[1m]")?;
    win.threshold_is(
        367_000,
        &[(DECLARED, "400000"), (NO_1M, "1")],
        "my-gateway-model[1M]",
    )?;
    win.threshold_is(967_000, &[(DECLARED, "150000")], MODEL)?;
    win.threshold_is(
        967_000,
        &[(DECLARED, "150000")],
        "Anthropic/Claude-Opus-5-5",
    )?;
    let none = Record::default().with(&json!({"type": "user", "message": {"content": "hi"}}));
    assert!(!win.warns(window::PROMPT, &none, &[(DECLARED, "150000")])?);
    Ok(())
}

// the last automatic cut of the record says at how many tokens the session compacts: the threshold is the lower of the
// two; a manual cut says nothing, an older cut is not the last, a cut above the threshold does not raise it and tokens
// that are not a whole number of one or more do not count.
#[test]
fn the_last_automatic_cut_lowers_the_threshold() -> Res<()> {
    let win = Window::new()?;
    let case = |record: Record, warns: bool, why: &str| -> Res<()> {
        assert_eq!(win.warns(window::PROMPT, &record, &[])?, warns, "{why}");
        Ok(())
    };
    let r = Record::default;
    case(
        r().with(&cut("auto", json!(167_000))).with(&said(150_300)),
        true,
        "auto 150300",
    )?;
    case(
        r().with(&cut("auto", json!(167_000))).with(&said(150_299)),
        false,
        "auto 150299",
    )?;
    case(
        r().with(&cut("manual", json!(167_000)))
            .with(&said(150_300)),
        false,
        "manual",
    )?;
    case(
        r().with(&cut("auto", json!(167_000)))
            .with(&said(100_000))
            .with(&cut("auto", json!(390_000)))
            .with(&said(150_300)),
        false,
        "the last one counts",
    )?;
    case(
        r().with(&cut("auto", json!(167_000)))
            .with(&said(100_000))
            .with(&cut("manual", json!(390_000)))
            .with(&said(150_300)),
        true,
        "a manual one after an automatic one does not hide it",
    )?;
    case(
        r().with(&cut("auto", json!(999_000))).with(&said(359_999)),
        false,
        "above 359999",
    )?;
    case(
        r().with(&cut("auto", json!(999_000))).with(&said(360_000)),
        true,
        "above 360000",
    )?;
    case(
        r().with(&cut("auto", json!(0))).with(&said(360_000)),
        true,
        "zero",
    )?;
    case(
        r().with(&cut("auto", json!("much"))).with(&said(150_300)),
        false,
        "text",
    )?;
    case(
        r().with(&cut("auto", json!(-5))).with(&said(150_300)),
        false,
        "negative",
    )?;
    case(
        r().with(&cut("auto", json!(1.5))).with(&said(150_300)),
        false,
        "decimal",
    )?;
    case(
        r().with(&assistant(150_300, MODEL))
            .with(&cut("auto", json!(100_000))),
        false,
        "after the cut nothing is used yet",
    )
}
