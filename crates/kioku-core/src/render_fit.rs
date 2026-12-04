//! Fitting a line of the brief in the width a hook lets through: what a person wrote gives way first and ends in
//! dots, and what the program wrote around it stays.

use crate::brief_layout::LINE_UNITS;
use crate::render::escape_line;

const DOTS: &str = "...";

/// The units a note of a row keeps at the least when the row is too long: the note gives way first, down to these
/// units with its dots, and the title gives way after that.
pub(crate) const NOTE_UNITS: usize = 48;

/// A piece of a line.
pub(crate) struct Piece {
    text: String,
    rank: Option<u8>,
    raw: bool,
    /// The least units the piece keeps when it is cut, its dots included; `0` for no least.
    least: usize,
}

impl Piece {
    /// Text that stays whole.
    pub(crate) fn fixed(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            rank: None,
            raw: false,
            least: 0,
        }
    }

    /// Text a person wrote, as written: it is escaped here, and it may be cut. The lower the rank, the sooner it is cut.
    pub(crate) fn free(text: &str, rank: u8) -> Self {
        Self {
            text: text.to_owned(),
            rank: Some(rank),
            raw: true,
            least: 0,
        }
    }

    /// Text that is already escaped and may be cut.
    pub(crate) fn shown(text: impl Into<String>, rank: u8) -> Self {
        Self {
            text: text.into(),
            rank: Some(rank),
            raw: false,
            least: 0,
        }
    }

    /// The piece keeps at least `units` units when it is cut, its dots included: a text that is shorter than that is
    /// never cut, and a longer one is cut to those units at the least, even when the line then does not fit.
    pub(crate) fn keeping(mut self, units: usize) -> Self {
        self.least = units;
        self
    }

    fn whole(&self) -> String {
        if self.raw {
            escape_line(&self.text)
        } else {
            self.text.clone()
        }
    }

    /// The text cut to take `keep` units besides the dots, or the units that the piece has to keep, if they are more.
    fn cut(&self, keep: usize) -> String {
        let mut used = 0_usize;
        let mut out = String::new();
        for letter in self.text.chars() {
            let mut buffer = [0_u8; 4];
            let said = letter.encode_utf8(&mut buffer);
            let shown = if self.raw {
                escape_line(said)
            } else {
                said.to_owned()
            };
            let next = used.saturating_add(units(&shown));
            let enough = used.saturating_add(units(DOTS)) >= self.least;
            if next > keep && enough {
                break;
            }
            used = next;
            out.push_str(&shown);
        }
        out.push_str(DOTS);
        out
    }
}

/// How many UTF-16 units a text takes.
pub(crate) fn units(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// The start of `text` that takes `keep` units or fewer.
fn head(text: &str, keep: usize) -> String {
    let mut used = 0_usize;
    let mut out = String::new();
    for letter in text.chars() {
        let next = used.saturating_add(letter.len_utf16());
        if next > keep {
            break;
        }
        used = next;
        out.push(letter);
    }
    out
}

/// Puts the pieces together in one line of at most `LINE_UNITS` units. What does not fit is taken from the pieces
/// that may be cut, the lowest rank first, each one down to its dots, or down to the units it has to keep when it
/// keeps some; when that is not enough the end of the line is cut.
pub(crate) fn fit(pieces: &[Piece]) -> String {
    let mut shown: Vec<String> = pieces.iter().map(Piece::whole).collect();
    let mut order: Vec<(u8, usize)> = pieces
        .iter()
        .enumerate()
        .filter_map(|(at, piece)| piece.rank.map(|rank| (rank, at)))
        .collect();
    order.sort_unstable();
    for (_, at) in order {
        let excess = shown
            .iter()
            .map(|text| units(text))
            .sum::<usize>()
            .saturating_sub(LINE_UNITS);
        if excess == 0 {
            break;
        }
        let (Some(piece), Some(slot)) = (pieces.get(at), shown.get_mut(at)) else {
            continue;
        };
        let have = units(slot);
        let keep = have.saturating_sub(excess).saturating_sub(units(DOTS));
        let cut = piece.cut(keep);
        if units(&cut) < have {
            *slot = cut;
        }
    }
    let line = shown.concat();
    if units(&line) <= LINE_UNITS {
        return line;
    }
    let mut kept = head(&line, LINE_UNITS.saturating_sub(units(DOTS)));
    kept.push_str(DOTS);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_fits_is_left_alone() {
        let line = fit(&[Piece::fixed("a | "), Piece::free("title\n", 1)]);
        assert_eq!(line, "a | title\\n");
    }

    #[test]
    fn the_free_piece_with_the_lowest_rank_gives_way_first() {
        let long = "x".repeat(300);
        let line = fit(&[
            Piece::fixed("id | "),
            Piece::free(&long, 1),
            Piece::fixed(" | held by bo"),
        ]);
        assert_eq!(units(&line), LINE_UNITS);
        assert!(line.starts_with("id | xxx"));
        assert!(line.ends_with("... | held by bo"));
        let left = fit(&[
            Piece::fixed("id | "),
            Piece::free(&long, 1),
            Piece::fixed(" | left: "),
            Piece::free(&long, 2),
        ]);
        assert_eq!(units(&left), LINE_UNITS);
        assert!(left.contains("... | left: xxx"));
    }

    #[test]
    fn letters_of_two_units_and_escapes_are_never_split() {
        let smiles = "\u{1f600}".repeat(200);
        let line = fit(&[Piece::fixed("> "), Piece::free(&smiles, 1)]);
        assert!(units(&line) <= LINE_UNITS);
        assert!(line.ends_with("..."));
        let bells = "\u{1b}".repeat(100);
        let bell_line = fit(&[Piece::fixed("> "), Piece::free(&bells, 1)]);
        assert!(units(&bell_line) <= LINE_UNITS);
        let body = bell_line.trim_start_matches("> ").trim_end_matches("...");
        assert!(body.split("\\u{1b}").all(str::is_empty), "{bell_line}");
    }

    #[test]
    fn a_piece_that_keeps_units_is_cut_to_them_and_the_other_gives_way_after() {
        let long = "x".repeat(300);
        let line = fit(&[
            Piece::fixed("id | "),
            Piece::free(&long, 2),
            Piece::fixed(" | left: "),
            Piece::free(&long, 1).keeping(NOTE_UNITS),
        ]);
        assert_eq!(units(&line), LINE_UNITS);
        assert!(
            line.ends_with(&format!(" | left: {}...", "x".repeat(45))),
            "{line}"
        );
        let whole = fit(&[
            Piece::fixed("id | "),
            Piece::free(&long, 2),
            Piece::fixed(" | left: "),
            Piece::free(&"y".repeat(48), 1).keeping(NOTE_UNITS),
        ]);
        assert!(
            whole.ends_with(&format!(" | left: {}", "y".repeat(48))),
            "{whole}"
        );
        let wide = fit(&[
            Piece::fixed("id | "),
            Piece::free(&long, 2),
            Piece::fixed(" | left: "),
            Piece::free(&"\u{1f600}".repeat(100), 1).keeping(NOTE_UNITS),
        ]);
        let note = wide.rsplit(" | left: ").next().unwrap_or_default();
        assert!(
            units(note) >= NOTE_UNITS && units(note) <= NOTE_UNITS + 1,
            "{wide}"
        );
    }

    #[test]
    fn a_line_with_nothing_to_cut_loses_its_end() {
        let long = "y".repeat(300);
        let line = fit(&[Piece::fixed(long)]);
        assert_eq!(units(&line), LINE_UNITS);
        assert!(line.ends_with("..."));
    }
}
