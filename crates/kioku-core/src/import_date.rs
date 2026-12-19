//! Strict parsing and UTC normalization of dates for imported memories.

use crate::error::{Error, Result};

/// The earliest year accepted for an imported memory.
const MIN_YEAR: i32 = 2000;
/// Milliseconds per second.
const MS_PER_SEC: i64 = 1_000;
/// Seconds per day.
const SECS_PER_DAY: i64 = 86_400;

/// What a raw date string means for import.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedDate {
    /// A valid UTC timestamp formatted as `YYYY-MM-DDTHH:MM:SS.fffZ`.
    Utc(String),
    /// A zero-time placeholder (`0001-01-01...`, common in Go exports); callers date it today with a note.
    ZeroTime,
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> Option<u32> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => Some(if is_leap(year) { 29 } else { 28 }),
        _ => None,
    }
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year).saturating_sub(i64::from(month <= 2));
    let era = if y >= 0 { y } else { y.saturating_sub(399) } / 400;
    let yoe = y.saturating_sub(era.saturating_mul(400));
    let m = i64::from(month);
    let m_adj = if m > 2 {
        m.saturating_sub(3)
    } else {
        m.saturating_add(9)
    };
    let doy = (153_i64.saturating_mul(m_adj).saturating_add(2) / 5)
        .saturating_add(i64::from(day).saturating_sub(1));
    let doe = yoe
        .saturating_mul(365)
        .saturating_add(yoe / 4)
        .saturating_sub(yoe / 100)
        .saturating_add(doy);
    era.saturating_mul(146_097)
        .saturating_add(doe)
        .saturating_sub(719_468)
}

/// Civil `(year, month, day)` from days since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days.saturating_add(719_468);
    let era = if z >= 0 { z } else { z.saturating_sub(146_096) } / 146_097;
    let doe = z.saturating_sub(era.saturating_mul(146_097));
    let yoe = (doe
        .saturating_sub(doe / 1_460)
        .saturating_add(doe / 36_524)
        .saturating_sub(doe / 146_096))
        / 365;
    let y = yoe.saturating_add(era.saturating_mul(400));
    let doy = doe.saturating_sub(
        yoe.saturating_mul(365)
            .saturating_add(yoe / 4)
            .saturating_sub(yoe / 100),
    );
    let mp = (5_i64.saturating_mul(doy).saturating_add(2)) / 153;
    let d = doy
        .saturating_sub((153_i64.saturating_mul(mp).saturating_add(2)) / 5)
        .saturating_add(1);
    let m = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let year = y.saturating_add(i64::from(m <= 2));
    (
        year,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

fn parse_u32_exact(text: &str, len: usize) -> Option<u32> {
    if text.len() != len || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

fn format_utc_ms(epoch_ms: i64) -> Option<String> {
    let secs = epoch_ms.div_euclid(MS_PER_SEC);
    let ms = epoch_ms.rem_euclid(MS_PER_SEC);
    let days = secs.div_euclid(SECS_PER_DAY);
    let sod = secs.rem_euclid(SECS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    if !(i64::from(MIN_YEAR)..=9999).contains(&year) {
        return None;
    }
    let hour = sod / 3_600;
    let min = (sod % 3_600) / 60;
    let sec = sod % 60;
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}.{ms:03}Z"
    ))
}

fn parse_date_part(part: &str) -> Option<(i32, u32, u32)> {
    let mut pieces = part.split('-');
    let y = parse_u32_exact(pieces.next()?, 4)?;
    let m = parse_u32_exact(pieces.next()?, 2)?;
    let d = parse_u32_exact(pieces.next()?, 2)?;
    if pieces.next().is_some() {
        return None;
    }
    let year = i32::try_from(y).ok()?;
    let max_day = days_in_month(year, m)?;
    if d == 0 || d > max_day {
        return None;
    }
    Some((year, m, d))
}

fn parse_offset_secs(tz: &str) -> Option<i64> {
    if tz.is_empty() || tz == "Z" || tz == "z" {
        return Some(0);
    }
    let bytes = tz.as_bytes();
    let sign: i64 = match bytes.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = tz.get(1..)?;
    let (h_str, m_str) = rest.split_once(':')?;
    let h = parse_u32_exact(h_str, 2)?;
    let m = parse_u32_exact(m_str, 2)?;
    if h > 23 || m > 59 {
        return None;
    }
    let total = i64::from(h)
        .checked_mul(3_600)?
        .checked_add(i64::from(m).checked_mul(60)?)?;
    total.checked_mul(sign)
}

fn parse_millis(frac: &str) -> Option<i64> {
    if frac.is_empty() || frac.len() > 9 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut ms: i64 = 0;
    let bytes = frac.as_bytes();
    for pos in 0..3 {
        let digit = bytes
            .get(pos)
            .map_or(0_i64, |b| i64::from(b.saturating_sub(b'0')));
        ms = ms.checked_mul(10)?.checked_add(digit)?;
    }
    Some(ms)
}

fn parse_time_and_tz(rest: &str) -> Option<(u32, u32, u32, i64, i64)> {
    let h = parse_u32_exact(rest.get(0..2)?, 2)?;
    if rest.as_bytes().get(2) != Some(&b':') {
        return None;
    }
    let m = parse_u32_exact(rest.get(3..5)?, 2)?;
    if rest.as_bytes().get(5) != Some(&b':') {
        return None;
    }
    let s = parse_u32_exact(rest.get(6..8)?, 2)?;
    if h > 23 || m > 59 || s > 59 {
        return None;
    }
    let after = rest.get(8..)?;
    let (ms, tz_str) = if let Some(after_dot) = after.strip_prefix('.') {
        let digits = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        let frac = after_dot.get(..digits)?;
        let tz = after_dot.get(digits..)?;
        (parse_millis(frac)?, tz)
    } else {
        (0, after)
    };
    let offset = parse_offset_secs(tz_str)?;
    Some((h, m, s, ms, offset))
}

fn check_not_future(formatted: &str, now_utc: &str, raw: &str) -> Result<String> {
    if formatted > now_utc {
        return Err(Error::Usage(format!(
            "date '{}' is in the future (after {}); imported memories cannot be dated in the future",
            crate::render::escape_line(raw),
            now_utc
        )));
    }
    Ok(formatted.to_owned())
}

/// Parses an ISO 8601 / RFC 3339 date string and normalizes it to UTC (`YYYY-MM-DDTHH:MM:SS.fffZ`).
///
/// Accepts `YYYY-MM-DD`, `YYYY-MM-DD HH:MM:SS[.fff]`, and `YYYY-MM-DDTHH:MM:SS[.fff][Z|+HH:MM|-HH:MM]`.
/// Rejects ambiguous formats, invalid calendar dates, dates before 2000-01-01 (except Go's `0001-01-01`
/// zero-time placeholder, returned as `ParsedDate::ZeroTime`), and dates after `now_utc`.
///
/// # Errors
/// Returns `Usage` when the date cannot be parsed or falls outside `[2000-01-01, now_utc]`.
pub fn parse_import_date(raw: &str, now_utc: &str) -> Result<ParsedDate> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(Error::Usage("empty date string".to_owned()));
    }
    let (date_part, time_part) = if trimmed.len() == 10 {
        (trimmed, None)
    } else {
        let sep = trimmed.as_bytes().get(10).copied();
        if !matches!(sep, Some(b'T' | b't' | b' ')) {
            return Err(Error::Usage(format!(
                "invalid or ambiguous date '{}': expected ISO 8601 (YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ)",
                crate::render::escape_line(raw)
            )));
        }
        let d = trimmed.get(..10).unwrap_or_default();
        let t = trimmed.get(11..).unwrap_or_default();
        (d, Some(t))
    };

    let Some((year, month, day)) = parse_date_part(date_part) else {
        return Err(Error::Usage(format!(
            "invalid date '{}': expected a valid calendar date in YYYY-MM-DD form",
            crate::render::escape_line(raw)
        )));
    };

    let (h, m, s, ms, offset) = match time_part {
        None => (0, 0, 0, 0, 0),
        Some(rest) => match parse_time_and_tz(rest) {
            Some(parts) => parts,
            None => {
                return Err(Error::Usage(format!(
                    "invalid time or timezone in date '{}': expected HH:MM:SS[.fff][Z|+HH:MM|-HH:MM]",
                    crate::render::escape_line(raw)
                )));
            }
        },
    };

    if year == 1 && month == 1 && day == 1 && h == 0 && m == 0 && s == 0 && ms == 0 {
        return Ok(ParsedDate::ZeroTime);
    }

    let out_of_range = || {
        Error::Usage(format!(
            "date '{}' is out of range",
            crate::render::escape_line(raw)
        ))
    };
    let days = days_from_civil(year, month, day);
    let secs = days
        .checked_mul(SECS_PER_DAY)
        .and_then(|v| v.checked_add(i64::from(h).saturating_mul(3_600)))
        .and_then(|v| v.checked_add(i64::from(m).saturating_mul(60)))
        .and_then(|v| v.checked_add(i64::from(s)))
        .and_then(|v| v.checked_sub(offset))
        .ok_or_else(out_of_range)?;
    let epoch_ms = secs
        .checked_mul(MS_PER_SEC)
        .and_then(|v| v.checked_add(ms))
        .ok_or_else(out_of_range)?;
    let formatted = format_utc_ms(epoch_ms).ok_or_else(|| {
        Error::Usage(format!(
            "date '{}' is before {MIN_YEAR}-01-01; imported memories must be from {MIN_YEAR} onwards",
            crate::render::escape_line(raw)
        ))
    })?;
    Ok(ParsedDate::Utc(check_not_future(&formatted, now_utc, raw)?))
}

/// Converts a Unix timestamp in milliseconds to a normalized UTC date string and checks it is not in the future.
///
/// # Errors
/// Returns `Usage` when the timestamp is before `2000-01-01` or after `now_utc`.
pub fn from_epoch_ms(epoch_ms: i64, now_utc: &str) -> Result<String> {
    let raw = epoch_ms.to_string();
    let formatted = format_utc_ms(epoch_ms).ok_or_else(|| {
        Error::Usage(format!(
            "epoch timestamp {epoch_ms} is outside the allowed range ({MIN_YEAR}-01-01 to present)"
        ))
    })?;
    check_not_future(&formatted, now_utc, &raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-19T12:00:00.000Z";

    #[test]
    fn normalizes_supported_iso_and_sqlite_dates() {
        assert_eq!(
            parse_import_date("2025-03-14", NOW).ok(),
            Some(ParsedDate::Utc("2025-03-14T00:00:00.000Z".to_owned()))
        );
        assert_eq!(
            parse_import_date("2025-03-14 09:20:30", NOW).ok(),
            Some(ParsedDate::Utc("2025-03-14T09:20:30.000Z".to_owned()))
        );
        assert_eq!(
            parse_import_date("2025-04-01T14:00:00.5+02:00", NOW).ok(),
            Some(ParsedDate::Utc("2025-04-01T12:00:00.500Z".to_owned()))
        );
        assert_eq!(
            parse_import_date("2025-01-01T00:30:00-02:00", NOW).ok(),
            Some(ParsedDate::Utc("2025-01-01T02:30:00.000Z".to_owned()))
        );
        assert_eq!(
            parse_import_date("2024-02-29T23:59:59.123456Z", NOW).ok(),
            Some(ParsedDate::Utc("2024-02-29T23:59:59.123Z".to_owned()))
        );
        assert_eq!(
            parse_import_date("0001-01-01T00:00:00Z", NOW).ok(),
            Some(ParsedDate::ZeroTime)
        );
    }

    #[test]
    fn rejects_ambiguous_invalid_pre_2000_and_future_dates() {
        for bad in [
            "",
            "12/10/2025",
            "10-12-2025",
            "2025-02-29",
            "2025-13-01",
            "2025-01-01T25:00:00Z",
            "1999-12-31T23:59:59Z",
            "2026-12-19T12:00:00.001Z",
            "2099-01-01T00:00:00Z",
        ] {
            assert!(parse_import_date(bad, NOW).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn epoch_ms_converts_to_utc() {
        // 2025-01-01T00:00:00.250Z = 1735689600250
        assert_eq!(
            from_epoch_ms(1_735_689_600_250, NOW).ok().as_deref(),
            Some("2025-01-01T00:00:00.250Z")
        );
        assert!(from_epoch_ms(0, NOW).is_err());
    }
}
