//! A byte filter in front of the parser that bounds what it buffers and
//! repeats (ADR 0114). The parser keeps every byte of an OSC, a
//! hyperlink's URL among them, until its terminator, so an OSC is capped;
//! DCS, SOS, PM and APC it drops byte by byte, so they pass. A repeat
//! (`CSI n b`) runs the character before it up to 65535 times for a few
//! bytes, so one longer than a line can be is dropped. It follows the
//! parser's escape states byte by byte, so a string is cut where the
//! parser sees one and nowhere else; the text inside one passes untouched.
//! What one cell keeps is capped in [`crate::handler`].

use ensemblr_core::terminal::GridSize;

/// How many characters of one OSC pass; a multi-byte one counts once. A
/// longer string is cancelled with CAN, and the rest of it, its BEL
/// terminator included, dropped.
const MAX_STRING: usize = 2048;
/// How many bytes of one OSC pass, the most [`MAX_STRING`] characters
/// take: stray UTF-8 continuation bytes count here alone.
const MAX_STRING_BYTES: usize = 4 * MAX_STRING;
/// The longest repeat that passes: a program redrawing a line asks for no
/// more than its width.
const MAX_REPEAT: u16 = GridSize::MAX_COLS;
/// Closes a hyperlink: sent after any string cut short, since the parser
/// runs an OSC 8 it has on CAN and its URL is broken.
const HYPERLINK_END: &[u8] = b"\x1b]8;;\x07";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Ground,
    Esc,
    /// An ESC followed by intermediates (`ESC ( B`): no string starts.
    EscIntermediate,
    Csi,
    /// An OSC, until BEL or ST.
    Str,
    /// An ESC inside a string.
    StrEsc,
    /// The rest of a string over the cap; the parser is in ground.
    Discard,
}

#[derive(Debug)]
pub(crate) struct StringCap {
    state: State,
    /// The characters of the string now open.
    len: usize,
    /// Its bytes.
    bytes: usize,
    /// The first parameter of the CSI now open, as the parser reads a
    /// repeat's count; `None` once an intermediate or a private marker
    /// makes it no repeat.
    repeat: Option<u32>,
    /// Whether that first parameter has ended.
    repeat_ended: bool,
}

impl StringCap {
    pub(crate) const fn new() -> Self {
        Self {
            state: State::Ground,
            len: 0,
            bytes: 0,
            repeat: None,
            repeat_ended: false,
        }
    }

    /// `input` with every string over the cap cut: `input` itself,
    /// uncopied, when nothing goes, else `out`.
    pub(crate) fn apply<'a>(&mut self, input: &'a [u8], out: &'a mut Vec<u8>) -> &'a [u8] {
        let mut copying = false;
        // The start of what is kept but not yet copied.
        let mut kept = 0;
        for (at, &byte) in input.iter().enumerate() {
            if self.state == State::Discard {
                if !self.discard_step(byte) {
                    skip(input, out, &mut kept, &mut copying, at);
                }
            } else if self.state == State::Str && self.over_cap(byte) {
                skip(input, out, &mut kept, &mut copying, at);
                out.push(0x18);
                out.extend_from_slice(HYPERLINK_END);
                self.state = State::Discard;
            } else if self.state == State::Csi
                && byte == b'b'
                && self
                    .repeat
                    .is_some_and(|count| count > u32::from(MAX_REPEAT))
            {
                // CAN in place of the final byte cancels the repeat.
                skip(input, out, &mut kept, &mut copying, at);
                out.push(0x18);
                self.state = State::Ground;
            } else {
                self.step(byte);
            }
        }
        if !copying {
            return input;
        }
        out.extend_from_slice(input.get(kept..).unwrap_or_default());
        out
    }

    /// Counts `byte` of the open string; whether it is past the cap. A
    /// terminator isn't counted, a UTF-8 continuation byte only as a byte.
    fn over_cap(&mut self, byte: u8) -> bool {
        if matches!(byte, 0x07 | 0x18 | 0x1a | 0x1b) {
            return false;
        }
        self.bytes = self.bytes.saturating_add(1);
        if byte & 0xc0 != 0x80 {
            self.len = self.len.saturating_add(1);
        }
        self.len > MAX_STRING || self.bytes > MAX_STRING_BYTES
    }

    /// Follows the first parameter of the open CSI through `byte`.
    fn track_repeat(&mut self, byte: u8) {
        match byte {
            b'0'..=b'9' if !self.repeat_ended => {
                self.repeat = self.repeat.map(|count| {
                    count
                        .saturating_mul(10)
                        .saturating_add(u32::from(byte - b'0'))
                });
            }
            b':' | b';' => self.repeat_ended = true,
            0x20..=0x2f | 0x3c..=0x3f => self.repeat = None,
            // Controls run, and DEL and non-ASCII are ignored, inside it.
            _ => {}
        }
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
                true
            }
            0x07 => {
                self.state = State::Ground;
                false
            }
            _ => false,
        }
    }

    /// Follows the parser's state through `byte`, as vte 0.15 moves.
    fn step(&mut self, byte: u8) {
        if self.state == State::Csi {
            self.track_repeat(byte);
        }
        let next = match (self.state, byte) {
            // CAN and SUB end any sequence, ST a string.
            (_, 0x18 | 0x1a) | (State::StrEsc, b'\\') => State::Ground,
            (State::Str, 0x1b) => State::StrEsc,
            (_, 0x1b) => State::Esc,
            (State::Esc, b'[') => {
                self.repeat = Some(0);
                self.repeat_ended = false;
                State::Csi
            }
            (State::Esc, b']') => {
                self.len = 0;
                self.bytes = 0;
                State::Str
            }
            (State::Esc | State::EscIntermediate, 0x20..=0x2f) => State::EscIntermediate,
            // Controls run inside an escape; DEL and non-ASCII are ignored.
            (State::Esc | State::EscIntermediate, 0x00..=0x1f | 0x7f..=0xff) => self.state,
            (State::Esc | State::EscIntermediate, _)
            | (State::Csi, 0x40..=0x7e)
            | (State::Str, 0x07) => State::Ground,
            (State::StrEsc, _) => {
                self.state = State::Esc;
                return self.step(byte);
            }
            (state, _) => state,
        };
        self.state = next;
    }
}

/// Leaves `src[at]` out of `out`: what was kept before it is copied, and
/// the copy goes on after it.
fn skip(src: &[u8], out: &mut Vec<u8>, kept: &mut usize, copying: &mut bool, at: usize) {
    if !*copying {
        out.clear();
        *copying = true;
    }
    out.extend_from_slice(src.get(*kept..at).unwrap_or_default());
    *kept = at + 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(cap: &mut StringCap, input: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        cap.apply(input, &mut out).to_vec()
    }

    #[test]
    fn text_inside_a_string_passes_untouched() {
        let title = "\x1b]0;Cafe\u{301} \u{1f469}\u{200d}\u{1f4bb} \u{2764}\u{fe0f}\x07";
        let out = filter(&mut StringCap::new(), title.as_bytes());
        assert_eq!(out, title.as_bytes());
    }

    #[test]
    fn a_string_after_a_deleted_escape_byte_is_still_capped() {
        let input = format!("\x1b\x7f]0;{}\x07", "x".repeat(10_000));
        let out = filter(&mut StringCap::new(), input.as_bytes());
        assert!(out.len() < MAX_STRING + 16, "{} bytes passed", out.len());
    }

    #[test]
    fn a_bracket_after_an_intermediate_opens_no_string() {
        let input = format!("\x1b(]{}", "x".repeat(10_000));
        let mut out = Vec::new();
        let mut cap = StringCap::new();
        assert!(std::ptr::eq(
            cap.apply(input.as_bytes(), &mut out),
            input.as_bytes()
        ));
    }

    #[test]
    fn a_string_over_the_cap_is_cancelled_and_the_rest_dropped() {
        let input = format!("\x1b]0;{}\x07after", "x".repeat(10_000));
        let out = String::from_utf8(filter(&mut StringCap::new(), input.as_bytes())).unwrap();
        assert_eq!(
            out,
            format!("\x1b]0;{}\x18\x1b]8;;\x07after", "x".repeat(MAX_STRING - 2))
        );
    }

    #[test]
    fn a_hyperlink_over_the_cap_is_closed_before_its_text() {
        let input = format!("\x1b]8;;https://e/{}\x1b\\link", "x".repeat(10_000));
        let out = String::from_utf8(filter(&mut StringCap::new(), input.as_bytes())).unwrap();
        assert!(out.ends_with("\x18\x1b]8;;\x07\x1b\\link"), "{out:?}");
        assert_eq!(out.matches('x').count(), MAX_STRING - "8;;https://e/".len());
        // A control the parser skips in its prefix still gets the close.
        let hidden = format!("\x1b]8\x0e;;https://e/{}\x07link", "x".repeat(10_000));
        let out = String::from_utf8(filter(&mut StringCap::new(), hidden.as_bytes())).unwrap();
        assert!(out.ends_with("\x18\x1b]8;;\x07link"), "{out:?}");
    }

    #[test]
    fn a_multi_byte_character_counts_once() {
        let input = format!("\x1b]0;{}\x07", "\u{e9}".repeat(MAX_STRING - 2));
        let out = filter(&mut StringCap::new(), input.as_bytes());
        assert_eq!(out, input.as_bytes());
    }

    #[test]
    fn stray_continuation_bytes_are_capped_across_reads() {
        let mut cap = StringCap::new();
        let mut passed = filter(&mut cap, b"\x1b]0;").len();
        for _ in 0..8 {
            passed += filter(&mut cap, &[0x80; MAX_STRING]).len();
        }
        assert!(passed < MAX_STRING_BYTES + 16, "{passed} bytes passed");
    }

    #[test]
    fn output_after_a_dcs_ended_by_a_c1_st_passes() {
        let mut input = b"\x1bPq\x9c".to_vec();
        input.extend_from_slice(&[b'x'; 10_000]);
        let mut out = Vec::new();
        let mut cap = StringCap::new();
        assert!(std::ptr::eq(cap.apply(&input, &mut out), input.as_slice()));
    }

    #[test]
    fn a_repeat_longer_than_a_line_is_cancelled() {
        let input = "a\x1b[65535bz\x1b[2000;1bz\x1b[1000b\x1b[?2000b";
        let out = String::from_utf8(filter(&mut StringCap::new(), input.as_bytes())).unwrap();
        assert_eq!(out, "a\x1b[65535\x18z\x1b[2000;1\x18z\x1b[1000b\x1b[?2000b");
    }

    #[test]
    fn plain_text_is_returned_uncopied() {
        let mut cap = StringCap::new();
        let input = "hello \x1b[31mw\u{f6}rld\x1b[m e\u{301}\r\n".as_bytes();
        let mut out = Vec::new();
        assert!(std::ptr::eq(cap.apply(input, &mut out), input));
    }
}
