//! Listing what was saved last: the current memories of a place, the newest first, from a day on when one is given.

use crate::connection::Store;
use crate::error::Result;
use crate::search::{Hit, Scope, hit_from_row};
use crate::task_list::resolve_scope;

/// A list of the memories saved last.
#[derive(Clone, Copy, Debug)]
pub struct ListSaved<'a> {
    /// Where to look.
    pub scope: Scope<'a>,
    /// Only the memories saved on this day or later, a day written as `YYYY-MM-DD`; the day is the one of the clock in
    /// UTC.
    pub since: Option<&'a str>,
    /// How many memories to return at most.
    pub limit: usize,
}

/// The memories a list found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SavedListed {
    /// The drawer that was read, or `None` for every drawer but the personal one and the internal one.
    pub drawer: Option<String>,
    /// The memories, the newest first, up to the limit.
    pub hits: Vec<Hit>,
    /// How many more there are than the limit let through.
    pub more: usize,
}

/// The part of the query that says which memories count: the current ones of the place, as the caller may see them,
/// from the day given on.
const WHERE: &str = "FROM memory AS m WHERE m.state = 'current' \
     AND (?2 IS NOT NULL OR m.drawer IN (SELECT id FROM drawer WHERE class NOT IN ('personal', 'system'))) \
     AND (?2 IS NULL OR m.drawer = ?2) \
     AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = ?1) OR m.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = ?1)) \
     AND (?3 IS NULL OR substr(m.created_at, 1, 10) >= ?3)";

/// Whether `text` is a day of the calendar written as `YYYY-MM-DD`: four digits, two and two, with a month from 1 to 12
/// and a day that the month has, February 29 only in a leap year.
#[must_use]
pub fn is_day(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let digits = |part: &str, width: usize| {
        part.len() == width && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if !(digits(year, 4) && digits(month, 2) && digits(day, 2)) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<u32>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

impl Store {
    /// Lists the current memories of a place for `caller`, the newest first by the day they were saved and, on the same
    /// day, the greater number first. The place and who sees what are as in a search: an agent tied to some drawers does
    /// not see the others, and the personal drawer comes only when it is asked for.
    ///
    /// # Errors
    /// Returns an error when the caller is not registered, or the drawer cannot be used or the folder is in none.
    pub fn list_saved(&self, caller: &str, list: &ListSaved<'_>) -> Result<SavedListed> {
        let agent = self.agent(caller)?;
        let drawer = resolve_scope(&self.conn, &agent, list.scope)?;
        let limit = i64::try_from(list.limit).unwrap_or(i64::MAX);
        let mut statement = self.conn.prepare(&format!(
            "SELECT m.id, m.kind, m.drawer, m.owner, m.state, m.created_at, m.title, '', 0, m.task {WHERE} \
             ORDER BY m.created_at DESC, m.id DESC LIMIT ?4"
        ))?;
        let hits = statement
            .query_map((&agent.name, &drawer, list.since, limit), hit_from_row)?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let total: i64 = self.conn.query_row(
            &format!("SELECT count(*) {WHERE}"),
            (&agent.name, &drawer, list.since),
            |row| row.get(0),
        )?;
        let more = usize::try_from(total)
            .unwrap_or(0)
            .saturating_sub(hits.len());
        Ok(SavedListed { drawer, hits, more })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_four_digits_two_and_two_of_the_calendar() {
        for good in [
            "2031-02-07",
            "2031-12-31",
            "2031-01-01",
            "2032-02-29",
            "2000-02-29",
            "2031-04-30",
            "0001-01-01",
        ] {
            assert!(is_day(good), "{good}");
        }
        for bad in [
            "",
            "2031-2-7",
            "2031-02-7",
            "2031-02-30",
            "2031-02-29",
            "2100-02-29",
            "2031-04-31",
            "2031-13-01",
            "2031-00-01",
            "2031-01-00",
            "2031-01-32",
            "31-02-07",
            "20310207",
            "2031/02/07",
            "2031-02-07-01",
            "2031-02",
            "+031-02-07",
            "2031-02-0\u{663}",
            " 2031-02-07",
            "2031-02-07 ",
            "-031-02-07",
        ] {
            assert!(!is_day(bad), "{bad:?}");
        }
    }
}
