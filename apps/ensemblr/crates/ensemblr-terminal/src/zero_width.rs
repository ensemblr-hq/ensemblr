//! A byte filter in front of the parser that caps how many zero-width
//! characters pile onto one cell: alacritty appends every one to the cell
//! left of the cursor, wherever that is, with no limit, so output of
//! millions of combining marks would grow the daemon's memory past the
//! scrollback cap and make one frame row arbitrarily large (ADR 0114). Only
//! marks that follow a printed character, with no escape or control between,
//! are kept: printing resets the cell it writes, so those land on a fresh
//! one. It also caps the strings (OSC, DCS, SOS, PM, APC) the parser buffers
//! whole, a hyperlink's URL among them, and notes the line feeds the parser
//! runs, since it knows which bytes are inside a string.

use unicode_width::UnicodeWidthChar;

/// How many zero-width characters one base character keeps.
const MAX_ZERO_WIDTH: usize = 32;
/// How many zero-width characters pass between two narrow printables. A
/// wide glyph that doesn't fit, with autowrap off, is dropped without
/// writing a cell, so the marks after each one pile on the same cell; this
/// bounds that cell.
const MAX_PILE: usize = 1024;
/// How many bytes of one string pass. A longer one is cancelled with CAN,
/// and the rest of it, its BEL terminator included, dropped.
const MAX_STRING: usize = 2048;
/// Closes a hyperlink: sent after an OSC 8 cut short, whose URL is broken.
const HYPERLINK_END: &[u8] = b"\x1b]8;;\x07";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Ground,
    Esc,
    Csi,
    /// OSC, DCS, SOS, PM or APC, until BEL or ST.
    Str,
    /// An ESC inside a string.
    StrEsc,
    /// The rest of a string over the cap; the parser is in ground.
    Discard,
}

/// What has come of the string now open.
#[derive(Debug, Clone, Copy)]
struct OpenString {
    /// Its characters: a multi-byte one counts once, so the bytes passed
    /// are four times the cap at most.
    len: usize,
    /// It is an OSC 8, as far as it has come.
    hyperlink: bool,
}

impl OpenString {
    /// Counts `byte` of the string; whether it is past the cap. A
    /// terminator isn't counted.
    fn over_cap(&mut self, byte: u8) -> bool {
        if matches!(byte, 0x07 | 0x18 | 0x1a | 0x1b) {
            return false;
        }
        self.len = self.len.saturating_add(1);
        if let Some(&expected) = b"8;".get(self.len - 1) {
            self.hyperlink &= byte == expected;
        }
        self.len > MAX_STRING
    }
}

#[derive(Debug)]
pub(crate) struct ZeroWidthCap {
    state: State,
    /// The head of a UTF-8 sequence cut by the end of the last input.
    pending: [u8; 3],
    pending_len: usize,
    /// Zero-width characters seen since the last printable one.
    run: usize,
    /// A printable character came last, in the ground state: the marks
    /// after it land on the cell it wrote. Any escape or control clears it.
    attached: bool,
    /// `attached` as it was when the escape now open began: an SGR, which
    /// leaves the cursor where it was, puts it back.
    resume: bool,
    /// Zero-width characters seen since the last narrow printable one.
    pile: usize,
    /// The string now open.
    string: OpenString,
    /// The parser ran a line feed since [`Self::take_line_feed`].
    line_feed: bool,
}

impl ZeroWidthCap {
    pub(crate) const fn new() -> Self {
        Self {
            state: State::Ground,
            pending: [0; 3],
            pending_len: 0,
            run: 0,
            attached: false,
            resume: false,
            pile: 0,
            string: OpenString {
                len: 0,
                hyperlink: false,
            },
            line_feed: false,
        }
    }

    /// Whether the parser ran a line feed (LF, VT or FF, not one inside a
    /// string) in what passed since the last call.
    pub(crate) fn take_line_feed(&mut self) -> bool {
        std::mem::take(&mut self.line_feed)
    }

    /// `input` without the zero-width characters over the cap: `input`
    /// itself, uncopied, when none goes, else `out`. A UTF-8 sequence cut by
    /// the end is held back until the next call.
    pub(crate) fn apply<'a>(&mut self, input: &'a [u8], out: &'a mut Vec<u8>) -> &'a [u8] {
        if self.pending_len == 0 {
            return if self.run(input, out, false) {
                out
            } else {
                input
            };
        }
        let mut joined = Vec::with_capacity(self.pending_len + input.len());
        joined.extend_from_slice(&self.pending[..self.pending_len]);
        joined.extend_from_slice(input);
        self.pending_len = 0;
        self.run(&joined, out, true);
        out
    }

    /// Filters `src` into `out` once the first byte goes; whether it did.
    fn run(&mut self, src: &[u8], out: &mut Vec<u8>, force_copy: bool) -> bool {
        let mut copying = force_copy;
        if copying {
            out.clear();
        }
        // The start of what is kept but not yet copied.
        let mut kept = 0;
        let mut i = 0;
        while i < src.len() {
            let byte = src[i];
            if self.state == State::Discard {
                if !self.discard_step(byte) {
                    skip(src, out, &mut kept, &mut copying, i, 1);
                }
                i += 1;
                continue;
            }
            if self.state == State::Str && self.string.over_cap(byte) {
                // The parser runs what it has on CAN; what it has is cut, so
                // a hyperlink it opened is closed before any text.
                skip(src, out, &mut kept, &mut copying, i, 1);
                out.push(0x18);
                if self.string.hyperlink {
                    out.extend_from_slice(HYPERLINK_END);
                }
                self.state = State::Discard;
                i += 1;
                continue;
            }
            if matches!(byte, 0x0a..=0x0c) {
                // The parser runs these in ground and inside CSI or ESC (an
                // ESC in a string has ended it there), never inside a string.
                self.line_feed |= self.state != State::Str;
            }
            if byte < 0x80 {
                self.ascii_step(byte);
                i += 1;
                continue;
            }
            let len = match byte {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => {
                    self.attached = false;
                    i += 1;
                    continue;
                }
            };
            let Some(seq) = src.get(i..i + len) else {
                let tail = &src[i..];
                if tail[1..].iter().all(|b| (0x80..=0xbf).contains(b)) {
                    if !copying {
                        out.clear();
                        copying = true;
                    }
                    out.extend_from_slice(&src[kept..i]);
                    kept = src.len();
                    self.pending[..tail.len()].copy_from_slice(tail);
                    self.pending_len = tail.len();
                    break;
                }
                self.attached = false;
                i += 1;
                continue;
            };
            let Some(c) = std::str::from_utf8(seq)
                .ok()
                .and_then(|text| text.chars().next())
            else {
                self.attached = false;
                i += 1;
                continue;
            };
            if !self.keeps(c) {
                skip(src, out, &mut kept, &mut copying, i, len);
            }
            i += len;
        }
        if copying {
            out.extend_from_slice(&src[kept..]);
        }
        copying
    }

    /// Counts `c`; whether it stays.
    fn keeps(&mut self, c: char) -> bool {
        if c.is_control() {
            self.attached = false;
            return true;
        }
        match c.width() {
            Some(0) => {
                self.run = self.run.saturating_add(1);
                self.pile = self.pile.saturating_add(1);
                self.attached && self.run <= MAX_ZERO_WIDTH && self.pile <= MAX_PILE
            }
            Some(width) => {
                if self.state == State::Ground {
                    if width == 1 {
                        self.narrow();
                    } else {
                        self.run = 0;
                        self.attached = true;
                    }
                }
                true
            }
            None => true,
        }
    }

    /// An ASCII byte, in any state but [`State::Discard`].
    fn ascii_step(&mut self, byte: u8) {
        if self.state != State::Ground {
            let was = self.state;
            self.attached = false;
            if byte < 0x20 {
                // A control runs inside the escape, and may move the cursor.
                self.resume = false;
            }
            self.escape_step(byte);
            if was == State::Csi && byte == b'm' && self.state == State::Ground {
                self.attached = self.resume;
            }
            return;
        }
        match byte {
            0x1b => {
                self.state = State::Esc;
                self.resume = self.attached;
                self.attached = false;
            }
            0x20..=0x7e => self.narrow(),
            0x7f => {}
            _ => self.attached = false,
        }
    }

    /// A narrow printable in ground: it writes a fresh cell wherever the
    /// cursor is.
    const fn narrow(&mut self) {
        self.run = 0;
        self.pile = 0;
        self.attached = true;
    }

    /// One byte of a string past the cap; whether it stays. CAN and SUB
    /// stay, as the parser in ground runs them; an ESC stays and starts what
    /// follows, an ST ending harmlessly.
    const fn discard_step(&mut self, byte: u8) -> bool {
        match byte {
            0x18 | 0x1a => {
                self.state = State::Ground;
                true
            }
            0x1b => {
                self.state = State::Esc;
                self.resume = false;
                true
            }
            0x07 => {
                self.state = State::Ground;
                false
            }
            _ => false,
        }
    }

    fn escape_step(&mut self, byte: u8) {
        let next = match (self.state, byte) {
            // CAN and SUB end any sequence, ST a string.
            (_, 0x18 | 0x1a) | (State::StrEsc, b'\\') => State::Ground,
            // Controls run inside an escape, and intermediates (`ESC ( B`)
            // go on with it, as in the parser, which also ignores DEL there.
            (State::Esc | State::Csi, 0x1b) | (State::Esc, 0x00..=0x2f | 0x7f) => State::Esc,
            (State::Str, 0x1b) => State::StrEsc,
            (State::Esc, b'[') => State::Csi,
            (State::Esc, b']' | b'P' | b'X' | b'^' | b'_') => State::Str,
            (State::Esc, _) | (State::Csi, 0x40..=0x7e) | (State::Str, 0x07) => State::Ground,
            (State::StrEsc, _) => {
                self.state = State::Esc;
                return self.escape_step(byte);
            }
            (state, _) => state,
        };
        if self.state == State::Esc && next == State::Str {
            self.string = OpenString {
                len: 0,
                hyperlink: byte == b']',
            };
        }
        self.state = next;
    }
}

/// Leaves `src[at..at + len]` out of `out`: what was kept before it is
/// copied, and the copy goes on after it.
fn skip(
    src: &[u8],
    out: &mut Vec<u8>,
    kept: &mut usize,
    copying: &mut bool,
    at: usize,
    len: usize,
) {
    if !*copying {
        out.clear();
        *copying = true;
    }
    out.extend_from_slice(&src[*kept..at]);
    *kept = at + len;
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: &str = "\u{301}";

    fn filter(cap: &mut ZeroWidthCap, input: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        cap.apply(input, &mut out).to_vec()
    }

    #[test]
    fn a_thousand_marks_after_a_base_keep_the_cap() {
        let input = format!("e{}", MARK.repeat(1000));
        let out = filter(&mut ZeroWidthCap::new(), input.as_bytes());
        assert_eq!(out, format!("e{}", MARK.repeat(MAX_ZERO_WIDTH)).as_bytes());
    }

    #[test]
    fn marks_after_a_colour_change_stay_on_their_letter_up_to_the_cap() {
        let input = format!("\x1b[1;31me\x1b[0m{MARK}");
        let out = filter(&mut ZeroWidthCap::new(), input.as_bytes());
        assert_eq!(out, input.as_bytes());
        let many = format!("e{}", format!("{MARK}\x1b[m").repeat(100));
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), many.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), MAX_ZERO_WIDTH);
        assert_eq!(out.matches("\x1b[m").count(), 100);
    }

    #[test]
    fn marks_after_a_colour_change_with_a_control_inside_are_dropped() {
        let input = format!("e\x1b[\r1m{}", MARK.repeat(10));
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), input.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), 0);
    }

    #[test]
    fn marks_after_wide_glyphs_alone_pile_no_higher_than_the_limit() {
        let input = format!("字{MARK}").repeat(2 * MAX_PILE);
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), input.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), MAX_PILE);
        let reset = format!("{input}a{MARK}");
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), reset.as_bytes())).unwrap();
        assert!(out.ends_with(&format!("a{MARK}")));
    }

    #[test]
    fn a_string_after_a_deleted_escape_byte_is_still_capped() {
        let input = format!("\x1b\x7f]0;{}\x07", "x".repeat(10_000));
        let out = filter(&mut ZeroWidthCap::new(), input.as_bytes());
        assert!(out.len() < MAX_STRING + 16, "{} bytes passed", out.len());
    }

    #[test]
    fn line_feeds_count_outside_strings_only() {
        let mut cap = ZeroWidthCap::new();
        filter(&mut cap, b"\x1b]0;a\nb\x07");
        assert!(!cap.take_line_feed());
        filter(&mut cap, b"x\x1b[\n1m");
        assert!(cap.take_line_feed());
        assert!(!cap.take_line_feed());
    }

    #[test]
    fn marks_after_a_charset_escape_or_a_cancelled_sequence_are_dropped() {
        let designate = format!("e{}", format!("{MARK}\x1b(B").repeat(100));
        let out =
            String::from_utf8(filter(&mut ZeroWidthCap::new(), designate.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), 1);
        let cancelled = format!("e\x1b[\x18{}", MARK.repeat(100));
        let out =
            String::from_utf8(filter(&mut ZeroWidthCap::new(), cancelled.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), 0);
    }

    #[test]
    fn marks_after_a_cursor_move_are_dropped() {
        let pass = format!("\x1b[1;10He\x1b[2;2H{}", MARK.repeat(MAX_ZERO_WIDTH));
        let input = pass.repeat(10);
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), input.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), 0);
    }

    #[test]
    fn a_string_over_the_cap_is_cancelled_and_the_rest_dropped() {
        let input = format!("\x1b]0;{}\x07after", "x".repeat(10_000));
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), input.as_bytes())).unwrap();
        assert_eq!(
            out,
            format!("\x1b]0;{}\x18after", "x".repeat(MAX_STRING - 2))
        );
    }

    #[test]
    fn a_hyperlink_over_the_cap_is_closed_before_its_text() {
        let input = format!("\x1b]8;;https://e/{}\x1b\\link", "x".repeat(10_000));
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), input.as_bytes())).unwrap();
        assert!(out.ends_with("\x18\x1b]8;;\x07\x1b\\link"), "{out:?}");
        assert_eq!(out.matches('x').count(), MAX_STRING - "8;;https://e/".len());
    }

    #[test]
    fn a_base_character_resets_the_run() {
        let input = format!("e{0}e{0}", MARK.repeat(40));
        let out = String::from_utf8(filter(&mut ZeroWidthCap::new(), input.as_bytes())).unwrap();
        assert_eq!(out.matches(MARK).count(), 2 * MAX_ZERO_WIDTH);
    }

    #[test]
    fn a_mark_split_across_two_calls_is_counted_and_dropped_whole() {
        let mut cap = ZeroWidthCap::new();
        let mut kept = filter(&mut cap, b"e");
        let mark = MARK.as_bytes();
        for _ in 0..MAX_ZERO_WIDTH {
            kept.extend(filter(&mut cap, mark));
        }
        kept.extend(filter(&mut cap, &mark[..1]));
        kept.extend(filter(&mut cap, &mark[1..]));
        assert_eq!(kept, format!("e{}", MARK.repeat(MAX_ZERO_WIDTH)).as_bytes());
    }

    #[test]
    fn plain_ascii_is_returned_uncopied() {
        let mut cap = ZeroWidthCap::new();
        let input = b"hello \x1b[31mworld\x1b[m\r\n";
        let mut out = Vec::new();
        assert!(std::ptr::eq(cap.apply(input, &mut out), input.as_slice()));
    }

    #[test]
    fn invalid_utf8_passes_through() {
        let input = b"a\xffb\xe2\x82";
        let mut cap = ZeroWidthCap::new();
        let out = filter(&mut cap, input);
        // The cut sequence is held for the next call; the rest is untouched.
        assert_eq!(out, b"a\xffb");
        assert_eq!(filter(&mut cap, b"\xac"), "\u{20ac}".as_bytes());
    }
}
