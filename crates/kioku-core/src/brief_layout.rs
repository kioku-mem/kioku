//! The shape of the brief: how wide and how long it may be, how many rows each work section shows and, for the whole
//! contract, the order of the sections with the most lines each one may take.

/// The most UTF-16 units a line may have; a letter outside the basic plane takes two.
pub const LINE_UNITS: usize = 160;
/// The most UTF-16 units the whole brief may have; each line break counts one.
pub const TOTAL_UNITS: usize = 10_000;
/// The most lines of the brief when only the sections of the first delivery are there.
pub const FIRST_LINES: usize = 27;
/// The most lines of the brief with every section there.
pub const MOST_LINES: usize = 62;

/// How many active tasks the brief shows.
pub const ACTIVE_ROWS: usize = 3;
/// How many parked tasks the brief shows.
pub const PARKED_ROWS: usize = 3;
/// How many open tasks the brief shows.
pub const OPEN_ROWS: usize = 2;
/// How many tasks where the caller wrote last the brief shows.
pub const LAST_ROWS: usize = 3;
/// How many commits the brief shows.
pub const COMMIT_ROWS: usize = 3;
/// How many areas the brief shows.
pub const AREA_ROWS: usize = 3;
/// How many tasks that wait for the owner the brief shows.
pub const OWNER_ROWS: usize = 3;
/// How many oks of the owner the brief shows.
pub const OK_ROWS: usize = 3;
/// How many tasks with every part closed the brief shows.
pub const MOTHER_ROWS: usize = 3;
/// How many quiet tasks the brief shows.
pub const QUIET_ROWS: usize = 3;
/// How many tasks from a memory that no longer counts the brief shows.
pub const STALE_ROWS: usize = 3;

/// A section of the brief: its name and the most lines it may take, header and rest line included.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slot {
    /// What the section is called here.
    pub name: &'static str,
    /// The most lines it may take.
    pub lines: usize,
    /// Whether the brief builds it yet.
    pub built: bool,
}

const fn slot(name: &'static str, lines: usize, built: bool) -> Slot {
    Slot { name, lines, built }
}

/// Every section of the brief in the order it comes out, with its most lines. A section that is not built has its
/// place and its limit reserved, so that adding it changes no other.
pub const LAYOUT: [Slot; 13] = [
    slot("top", 6, true),
    slot("active", 5, true),
    slot("parked", 5, true),
    slot("open", 4, true),
    slot("last", 4, true),
    slot("areas", 7, true),
    slot("parents", 5, true),
    slot("commits", 4, true),
    slot("owner", 5, true),
    slot("owner ok", 5, true),
    slot("quiet", 5, true),
    slot("decisions", 5, true),
    slot("foot", 2, true),
];

/// The most lines of the sections that are built.
#[must_use]
pub fn built_lines() -> usize {
    LAYOUT
        .iter()
        .filter(|slot| slot.built)
        .fold(0, |sum, slot| sum.saturating_add(slot.lines))
}

/// The most lines of every section.
#[must_use]
pub fn all_lines() -> usize {
    LAYOUT
        .iter()
        .fold(0, |sum, slot| sum.saturating_add(slot.lines))
}

/// The most lines of the section called `name`.
#[must_use]
pub fn lines_of(name: &str) -> usize {
    LAYOUT
        .iter()
        .find(|slot| slot.name == name)
        .map_or(0, |slot| slot.lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_of_the_sections_add_up_to_the_limits_of_the_brief() {
        assert_eq!(all_lines(), MOST_LINES);
        assert_eq!(built_lines(), MOST_LINES);
        assert!(MOST_LINES.saturating_mul(LINE_UNITS) <= TOTAL_UNITS);
    }

    #[test]
    fn a_work_section_has_room_for_its_rows_its_header_and_its_rest() {
        for (name, rows) in [
            ("active", ACTIVE_ROWS),
            ("parked", PARKED_ROWS),
            ("open", OPEN_ROWS),
            ("last", LAST_ROWS),
            ("commits", COMMIT_ROWS),
            ("parents", MOTHER_ROWS),
            ("owner", OWNER_ROWS),
            ("owner ok", OK_ROWS),
            ("quiet", QUIET_ROWS),
            ("decisions", STALE_ROWS),
        ] {
            assert!(lines_of(name) >= rows.saturating_add(1), "{name}");
        }
        assert!(lines_of("areas") >= AREA_ROWS.saturating_add(4));
    }
}
