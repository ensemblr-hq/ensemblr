//! One side's text as the code surface reads it: its lines by byte offset,
//! each line as it is drawn (tabs to the next stop, hidden characters
//! marked), the map from a byte of the text to a byte of the drawing, and
//! a drawn line cut into segments of so many columns for wrap
//! (`unicode-width`: a wide character takes two). Monospace makes the
//! columns exact (plan §3.2).

use std::ops::Range;
use std::sync::Arc;

use unicode_width::UnicodeWidthChar as _;

/// Columns from one tab stop to the next.
pub(crate) const TAB: u32 = 4;

/// The most columns one drawn line holds with wrap off, so a minified
/// file's 200,000-character line doesn't shape for seconds.
/// shortcut: a longer line is cut with a mark; wrap shows all of it.
pub(crate) const MAX_COLUMNS: u32 = 2_000;

/// What a tab draws as, with hidden characters shown: the rest of its stop
/// is spaces.
const TAB_MARK: char = '→';
/// A trailing space, with hidden characters shown.
const SPACE_MARK: char = '·';
/// A line's end.
const LF_MARK: &str = "¬";
/// A Windows line's end.
const CRLF_MARK: &str = "␍¬";
/// Where a line too long to draw is cut.
const CUT_MARK: char = '…';

/// How a line ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    /// The text's last line, with no newline after it.
    None,
    /// `\n`.
    Lf,
    /// `\r\n`.
    CrLf,
}

/// A text and where each of its lines starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Lines {
    text: Arc<str>,
    /// Each line's first byte, then the text's length.
    starts: Vec<usize>,
}

impl Lines {
    /// `text`, split at its newlines. A text that ends with one has no
    /// empty line after it, as git counts.
    pub(crate) fn new(text: Arc<str>) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        if starts.last() == Some(&text.len()) && starts.len() > 1 {
            starts.pop();
        }
        starts.push(text.len());
        if text.is_empty() {
            starts = vec![0, 0];
        }
        Self { text, starts }
    }

    /// The whole text.
    pub(crate) const fn text(&self) -> &Arc<str> {
        &self.text
    }

    /// How many lines it has; an empty text has none.
    pub(crate) fn len(&self) -> u32 {
        if self.text.is_empty() {
            return 0;
        }
        u32::try_from(self.starts.len() - 1).unwrap_or(u32::MAX)
    }

    /// Where line `line` starts and ends in the text, its line end left out.
    pub(crate) fn span(&self, line: u32) -> Range<usize> {
        let index = usize::try_from(line).unwrap_or(usize::MAX);
        let (Some(&start), Some(&next)) = (self.starts.get(index), self.starts.get(index + 1))
        else {
            return 0..0;
        };
        let Some(raw) = self.text.get(start..next) else {
            return 0..0;
        };
        let body = raw
            .strip_suffix('\n')
            .map_or(raw, |raw| raw.strip_suffix('\r').unwrap_or(raw));
        start..start + body.len()
    }

    /// Line `line`, its line end left out; empty past the end.
    pub(crate) fn line(&self, line: u32) -> &str {
        self.text.get(self.span(line)).unwrap_or_default()
    }

    /// How line `line` ends.
    pub(crate) fn ending(&self, line: u32) -> Ending {
        let index = usize::try_from(line).unwrap_or(usize::MAX);
        let Some(&next) = self.starts.get(index + 1) else {
            return Ending::None;
        };
        let head = self.text.as_bytes().get(..next).unwrap_or_default();
        if head.ends_with(b"\r\n") {
            Ending::CrLf
        } else if head.ends_with(b"\n") {
            Ending::Lf
        } else {
            Ending::None
        }
    }
}

/// One line as it is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// What is drawn.
    pub(crate) text: String,
    /// Where a byte of the line moved to: `(line byte, drawn byte)` at each
    /// character drawn otherwise, in order; between two, a byte keeps its
    /// distance from the last.
    moves: Vec<(usize, usize)>,
    /// The drawn bytes that are marks, not text: hidden characters, the
    /// line end, a cut.
    pub(crate) marks: Vec<Range<usize>>,
    /// Columns drawn.
    pub(crate) columns: u32,
}

impl Drawn {
    /// `line` as drawn, its hidden characters shown when `hidden`, ending
    /// with `ending`'s mark then; cut at `max` columns.
    pub(crate) fn of(line: &str, ending: Ending, hidden: bool, max: u32) -> Self {
        let mut drawn = Self::default();
        let trailing = line.trim_end_matches([' ', '\t']).len();
        for (at, character) in line.char_indices() {
            if drawn.columns >= max {
                drawn.cut(at);
                return drawn;
            }
            match character {
                '\t' => drawn.tab(at, hidden),
                ' ' if hidden && at >= trailing => {
                    drawn.mark(at, SPACE_MARK.encode_utf8(&mut [0; 4]), 1);
                }
                character => {
                    drawn.text.push(character);
                    drawn.columns += width(character);
                }
            }
        }
        if hidden {
            let mark = match ending {
                Ending::None => "",
                Ending::Lf => LF_MARK,
                Ending::CrLf => CRLF_MARK,
            };
            if !mark.is_empty() {
                let at = drawn.text.len();
                drawn.text.push_str(mark);
                drawn.marks.push(at..drawn.text.len());
                drawn.columns += u32::try_from(mark.chars().count()).unwrap_or(0);
            }
        }
        drawn
    }

    /// A tab at line byte `at`: spaces to the next stop, its arrow first
    /// when hidden characters show.
    fn tab(&mut self, at: usize, hidden: bool) {
        let stop = TAB - self.columns % TAB;
        self.moves.push((at, self.text.len()));
        let start = self.text.len();
        if hidden {
            self.text.push(TAB_MARK);
            self.marks.push(start..self.text.len());
            self.text
                .extend(std::iter::repeat_n(' ', (stop - 1) as usize));
        } else {
            self.text.extend(std::iter::repeat_n(' ', stop as usize));
        }
        self.columns += stop;
        self.moves.push((at + 1, self.text.len()));
    }

    /// `mark` drawn for the one-byte character at line byte `at`.
    fn mark(&mut self, at: usize, mark: &str, columns: u32) {
        self.moves.push((at, self.text.len()));
        let start = self.text.len();
        self.text.push_str(mark);
        self.marks.push(start..self.text.len());
        self.columns += columns;
        self.moves.push((at + 1, self.text.len()));
    }

    /// The line cut at line byte `at`.
    fn cut(&mut self, at: usize) {
        self.moves.push((at, self.text.len()));
        let start = self.text.len();
        self.text.push(CUT_MARK);
        self.marks.push(start..self.text.len());
        self.columns += 1;
        // Every later byte clamps to the end, never inside the mark.
        self.moves.push((at + 1, self.text.len()));
    }

    /// Where line byte `at` is drawn.
    pub(crate) fn map(&self, at: usize) -> usize {
        let before = self.moves.partition_point(|(line, _)| *line <= at);
        let drawn = match before
            .checked_sub(1)
            .and_then(|index| self.moves.get(index))
        {
            Some(&(line, drawn)) => drawn + (at - line),
            None => at,
        };
        drawn.min(self.text.len())
    }

    /// Line bytes `range`, as drawn bytes.
    pub(crate) fn map_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.map(range.start);
        start..self.map(range.end).max(start)
    }
}

/// How many columns `character` takes: two for a wide one, none for a
/// combining one.
pub(crate) fn width(character: char) -> u32 {
    u32::try_from(character.width().unwrap_or(0)).unwrap_or(0)
}

/// `drawn` cut into pieces of at most `columns` columns, at character
/// boundaries; an empty line is one empty piece.
pub(crate) fn segments(drawn: &str, columns: u32) -> Vec<Range<usize>> {
    let columns = columns.max(1);
    let mut pieces = Vec::new();
    let (mut start, mut used) = (0, 0);
    for (at, character) in drawn.char_indices() {
        let width = width(character);
        if used + width > columns && at > start {
            pieces.push(start..at);
            start = at;
            used = 0;
        }
        used += width;
    }
    pieces.push(start..drawn.len());
    pieces
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Drawn, Ending, Lines, segments};

    #[test]
    fn lines_are_split_as_git_counts_them() {
        let lines = Lines::new(Arc::from("one\r\ntwo\nthree\n"));
        assert_eq!(lines.len(), 3);
        assert_eq!(lines.line(0), "one");
        assert_eq!(lines.line(2), "three");
        assert_eq!(lines.ending(0), Ending::CrLf);
        assert_eq!(lines.ending(1), Ending::Lf);
        assert_eq!(lines.line(9), "");
        let open = Lines::new(Arc::from("a\nb"));
        assert_eq!((open.len(), open.ending(1)), (2, Ending::None));
        assert_eq!(Lines::new(Arc::from("")).len(), 0);
    }

    #[test]
    fn a_tab_runs_to_the_next_stop_and_moves_what_follows() {
        let drawn = Drawn::of("a\tb", Ending::Lf, false, 100);
        assert_eq!(drawn.text, "a   b");
        assert_eq!(drawn.columns, 5);
        assert_eq!(drawn.map(2), 4);
        assert_eq!(drawn.map_range(0..3), 0..5);
        assert_eq!(drawn.marks, Vec::<std::ops::Range<usize>>::new());
    }

    #[test]
    fn hidden_characters_mark_tabs_trailing_spaces_and_the_line_end() {
        let drawn = Drawn::of("\tx  ", Ending::CrLf, true, 100);
        assert_eq!(drawn.text, "→   x··␍¬");
        assert_eq!(drawn.marks.len(), 4);
        // Inner spaces stay spaces.
        assert_eq!(Drawn::of("a b", Ending::None, true, 100).text, "a b");
    }

    #[test]
    fn a_line_past_the_limit_is_cut_with_a_mark() {
        let drawn = Drawn::of("abcdef", Ending::None, false, 3);
        assert_eq!(drawn.text, "abc…");
        assert_eq!(drawn.marks, vec![3..6]);
    }

    #[test]
    fn a_byte_past_the_cut_maps_to_the_end_not_into_the_mark() {
        let drawn = Drawn::of("abcdef", Ending::None, false, 3);
        for at in 4..=6 {
            assert_eq!(drawn.map(at), drawn.text.len());
        }
        assert_eq!(drawn.map(3), 3);
    }

    #[test]
    fn wrap_cuts_by_columns_and_a_wide_character_takes_two() {
        assert_eq!(segments("abcdefg", 3), vec![0..3, 3..6, 6..7]);
        assert_eq!(segments("", 3), vec![0..0]);
        // "日本" is four columns: one wide character a piece at three.
        assert_eq!(segments("日本", 3), vec![0..3, 3..6]);
    }
}
