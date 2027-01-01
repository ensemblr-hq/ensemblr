//! Takes secret values out of a terminal's output before its grid sees
//! them, so no row sent to the app, no saved scrollback, no control-layer
//! read and no detector holds one (ADR 0114). Phase 14 hands it the values
//! Infisical resolved; until then every terminal gets [`Redactor::none`].
//! The password prompt's echo mask reuses it. Best effort: a value split
//! by an escape sequence isn't found. Phase 9, Builder B.

use std::fmt;
use std::sync::Arc;

use aho_corasick::{AhoCorasick, Input, MatchKind};

/// A streaming search and replace over a terminal's output.
#[derive(Clone, Default)]
pub struct Redactor {
    /// Each value, by the name `[redacted:NAME]` shows; shared by every
    /// clone, so a redactor per string costs no copy of the table.
    values: Arc<[(String, Vec<u8>)]>,
    /// One automaton over `values`, in order, so a chunk is searched once
    /// however many there are. `None` when there are no values, or when the
    /// builder refused them: `earliest` then searches each by itself.
    automaton: Option<AhoCorasick>,
    /// A value the password field sent, masked until the next newline.
    echo: Option<Vec<u8>>,
    /// Bytes held back because a value may start in them.
    carry: Vec<u8>,
}

impl Redactor {
    /// One that changes nothing.
    #[must_use]
    pub fn none() -> Self {
        Self::default()
    }

    /// One that replaces each of `values`, by name, with
    /// `[redacted:NAME]`. Empty values are ignored.
    ///
    /// A value of several lines is also looked for as a terminal writes it:
    /// a PTY's `ONLCR` turns each `\n` into `\r\n`.
    ///
    /// Where two start together the longest wins (leftmost-longest), the
    /// order the search without an automaton chooses by too.
    #[must_use]
    pub fn with(values: Vec<(String, Vec<u8>)>) -> Self {
        let values: Vec<(String, Vec<u8>)> = values
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .flat_map(|(name, value)| {
                let written = value.contains(&b'\n').then(|| {
                    let value = value.split(|byte| *byte == b'\n').collect::<Vec<_>>();
                    (name.clone(), value.join(&b"\r\n"[..]))
                });
                [Some((name, value)), written].into_iter().flatten()
            })
            .collect();
        let automaton = AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostLongest)
            .build(values.iter().map(|(_, value)| value))
            .ok();
        Self {
            values: values.into(),
            automaton,
            ..Self::default()
        }
    }

    /// Whether it changes nothing, so the reader can pass its bytes on
    /// without a copy.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.echo.is_none() && self.carry.is_empty()
    }

    /// Masks `value` with a fixed run of `•` wherever the output echoes it,
    /// until the next newline passes; then forgets it.
    pub fn mask_echo(&mut self, value: Vec<u8>) {
        self.echo = Some(value).filter(|value| !value.is_empty());
    }

    /// Appends `input` to `out` with every value replaced, holding back at
    /// most the longest value's length less one byte for the next call.
    pub fn apply(&mut self, input: &[u8], out: &mut Vec<u8>) {
        if self.is_empty() {
            out.extend_from_slice(input);
            return;
        }
        let mut text = std::mem::take(&mut self.carry);
        text.extend_from_slice(input);
        self.process(text, out, false);
    }

    /// Replaces the matches in `text`, the held bytes and the new chunk, in
    /// one leftmost-longest pass. Everything before `hold` is decided: no
    /// value the next chunk finishes can start there, so a match starting
    /// there is the stream's own and plain bytes there are plain. From `hold`
    /// on (or from the end of a match past it) nothing goes out; those bytes
    /// are searched again with the next chunk. A final chunk holds nothing.
    fn process(&mut self, mut text: Vec<u8>, out: &mut Vec<u8>, final_chunk: bool) {
        // The echo is masked only before the first newline.
        let newline = text.iter().position(|byte| *byte == b'\n');
        let mut at = 0;
        let hold = if final_chunk {
            text.len()
        } else {
            self.hold(&text)
        };
        while let Some((start, length, mask)) = self.earliest(&text, at, newline) {
            if start >= hold {
                break;
            }
            out.extend_from_slice(text.get(at..start).unwrap_or_default());
            match mask {
                Mask::Value(index) => {
                    let name = self.values.get(index).map_or("", |(name, _)| name.as_str());
                    out.extend_from_slice(b"[redacted:");
                    out.extend_from_slice(name.as_bytes());
                    out.push(b']');
                }
                Mask::Echo => out.extend_from_slice(ECHO_MASK.as_bytes()),
            }
            at = start + length;
        }
        // Never past `hold` unscanned: a match that ran past it keeps the
        // rest, which the next pass searches with the next chunk.
        let keep = at.max(hold);
        out.extend_from_slice(text.get(at..keep).unwrap_or_default());
        if newline.is_some_and(|newline| newline < keep) {
            self.echo = None;
        }
        text.drain(..keep);
        self.carry = text;
    }

    /// Appends what it holds back, as the output ends.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        self.finish(&[], out);
    }

    /// Appends `input`, the last of the output, to `out` with every value
    /// replaced, then what it held back: [`Self::apply`] and [`Self::flush`]
    /// in one pass, without looking for a value the next chunk could finish.
    pub fn finish(&mut self, input: &[u8], out: &mut Vec<u8>) {
        let mut text = std::mem::take(&mut self.carry);
        text.extend_from_slice(input);
        self.process(text, out, true);
        self.echo = None;
    }

    /// The value, or the end of one, that `text`, an output whose start was
    /// cut, begins with: how many bytes it takes, at least `shortest`, and the
    /// value's name. The search for whole values never finds an end.
    #[must_use]
    pub fn cut_value(&self, text: &[u8], shortest: usize) -> Option<(usize, &str)> {
        self.values
            .iter()
            .filter_map(|(name, value)| {
                let length = (shortest..=value.len()).rev().find(|length| {
                    text.get(..*length)
                        .is_some_and(|start| value.ends_with(start))
                })?;
                Some((length, name.as_str()))
            })
            .max_by_key(|(length, _)| *length)
    }

    /// The first value in `text` from `at`, the longest of those that start
    /// there, as its start, length and mask; the echo counts only if it ends
    /// before `newline`.
    fn earliest(
        &self,
        text: &[u8],
        at: usize,
        newline: Option<usize>,
    ) -> Option<(usize, usize, Mask)> {
        let found = match &self.automaton {
            Some(automaton) => automaton
                .find(Input::new(text).span(at..text.len()))
                .map(|found| {
                    (
                        found.start(),
                        found.len(),
                        Mask::Value(found.pattern().as_usize()),
                    )
                }),
            None => self.earliest_value_slow(text, at),
        };
        let echo = self.echo.as_deref().and_then(|value| {
            let before_newline = text.get(at..newline.unwrap_or(text.len()))?;
            Some((at + find(before_newline, value)?, value.len(), Mask::Echo))
        });
        found
            .into_iter()
            .chain(echo)
            .min_by_key(|(start, length, _)| (*start, std::cmp::Reverse(*length)))
    }

    /// The same search without the automaton, one value at a time: what runs
    /// if the builder refused the values, so none is ever left unredacted.
    fn earliest_value_slow(&self, text: &[u8], at: usize) -> Option<(usize, usize, Mask)> {
        self.values
            .iter()
            .enumerate()
            .filter_map(|(index, (_, value))| {
                let start = at + find(text.get(at..)?, value)?;
                Some((start, value.len(), Mask::Value(index)))
            })
            .min_by_key(|(start, length, _)| (*start, std::cmp::Reverse(*length)))
    }

    /// The first position where the rest of `text` could be the start of a
    /// value (or the echo) that the next chunk finishes, else `text.len()`.
    /// Only a value's own last `len - 1` bytes can start it, so each value
    /// is tried there alone and one long value costs only its own length.
    fn hold(&self, text: &[u8]) -> usize {
        self.values
            .iter()
            .map(|(_, value)| value.as_slice())
            .chain(self.echo.as_deref())
            .filter_map(|value| {
                let first = text.len().saturating_sub(value.len().saturating_sub(1));
                (first..text.len()).find(|start| {
                    text.get(*start..)
                        .is_some_and(|rest| value.starts_with(rest))
                })
            })
            .min()
            .unwrap_or(text.len())
    }
}

/// What the echo of a password shows.
const ECHO_MASK: &str = "••••••••";

/// What a match is replaced with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mask {
    /// The value at this index, by name.
    Value(usize),
    /// The password's echo.
    Echo,
}

/// Where `needle` first starts in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Names only: the values are secrets.
impl fmt::Debug for Redactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.values.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Redactor")
            .field("values", &names)
            .field("masking_echo", &self.echo.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::Redactor;

    fn prefixes() -> Redactor {
        Redactor::with(vec![
            ("SHORT".to_owned(), b"abc".to_vec()),
            ("LONG".to_owned(), b"abcdef".to_vec()),
        ])
    }

    #[test]
    fn a_cut_output_gives_away_the_end_of_a_value() {
        let redactor = Redactor::with(vec![
            ("TOKEN".to_owned(), b"hunter2hunter2".to_vec()),
            ("KEY".to_owned(), b"first\nsecond\nhunter2".to_vec()),
        ]);
        let cut = |text: &str| redactor.cut_value(text.as_bytes(), 4);

        assert_eq!(cut("ter2hunter2 was sent"), Some((11, "TOKEN")));
        assert_eq!(cut("second\nhunter2\nready"), Some((14, "KEY")));
        assert_eq!(cut("hunter2hunter2 was sent"), Some((14, "TOKEN")));
        assert_eq!(cut("er2 was sent"), None);
        assert_eq!(cut("ready"), None);
    }

    #[test]
    fn prefixed_secrets_use_the_longest_complete_value_or_flush_at_eof() {
        struct Case {
            chunks: &'static [&'static [u8]],
            before_flush: Option<&'static [u8]>,
            expected: &'static [u8],
        }
        let cases = [
            Case {
                chunks: &[b"abc"],
                before_flush: Some(b""),
                expected: b"[redacted:SHORT]",
            },
            Case {
                chunks: &[b"before abc", b"def after"],
                before_flush: None,
                expected: b"before [redacted:LONG] after",
            },
        ];
        for case in cases {
            let mut redactor = prefixes();
            let mut out = Vec::new();
            for chunk in case.chunks {
                redactor.apply(chunk, &mut out);
            }
            if let Some(before_flush) = case.before_flush {
                assert_eq!(out, before_flush);
            }
            redactor.flush(&mut out);
            assert_eq!(out, case.expected);
        }
    }

    #[test]
    fn finishing_redacts_the_held_bytes_and_the_last_chunk_and_holds_nothing() {
        let mut redactor = prefixes();
        let mut out = Vec::new();
        redactor.apply(b"x ab", &mut out);
        redactor.finish(b"cdef abc ab", &mut out);
        assert_eq!(out, b"x [redacted:LONG] [redacted:SHORT] ab");
        redactor.flush(&mut out);
        assert_eq!(out, b"x [redacted:LONG] [redacted:SHORT] ab");
    }

    #[test]
    fn a_value_inside_a_longer_one_never_leaks_the_longer_one_across_a_split() {
        let redact = |chunks: &[&[u8]]| {
            let mut redactor = Redactor::with(vec![
                ("LONG".to_owned(), b"ABCDWXYZEFGH".to_vec()),
                ("SHORT".to_owned(), b"WXYZ".to_vec()),
            ]);
            let mut out = Vec::new();
            for chunk in chunks {
                redactor.apply(chunk, &mut out);
            }
            redactor.flush(&mut out);
            out
        };
        assert_eq!(redact(&[b"x ABCDWXYZEFGH y"]), b"x [redacted:LONG] y");
        assert_eq!(redact(&[b"x ABCDWXYZ", b"EFGH y"]), b"x [redacted:LONG] y");
        assert_eq!(redact(&[b"x ABCDWXYZ", b" y"]), b"x ABCD[redacted:SHORT] y");
    }

    #[test]
    fn every_split_of_the_output_redacts_as_one_chunk_does() {
        // Values inside, before and around each other, a repeating one, and
        // the echo, which only counts before the first newline.
        let values: &[(&str, &[u8])] = &[
            ("LONG", b"ABCDWXYZEFGH"),
            ("SHORT", b"WXYZ"),
            ("M1", b"QA"),
            ("PRE", b"abc"),
            ("PREFIXED", b"abcdef"),
            ("REP", b"aaaa"),
        ];
        let run = |chunks: &[&[u8]]| {
            let mut redactor = Redactor::with(
                values
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), value.to_vec()))
                    .collect(),
            );
            redactor.mask_echo(b"PASSWD".to_vec());
            let mut out = Vec::new();
            for chunk in chunks {
                redactor.apply(chunk, &mut out);
            }
            redactor.flush(&mut out);
            out
        };
        let mixed: &[u8] = b"x QABCDWXYZ y abcabcdef ABCDWXYZEFGH aaaaa PASSWD\nPASSWD WXYZQA";
        assert_eq!(
            String::from_utf8_lossy(&run(&[mixed])),
            "x [redacted:M1]BCD[redacted:SHORT] y [redacted:PRE][redacted:PREFIXED] \
             [redacted:LONG] [redacted:REP]a ••••••••\nPASSWD [redacted:SHORT][redacted:M1]"
        );
        let mut inputs: Vec<Vec<u8>> = values
            .iter()
            .map(|(_, value)| [b"x ".as_slice(), value, b" y"].concat())
            .collect();
        inputs.push(mixed.to_vec());
        for input in &inputs {
            let whole = run(&[input]);
            for (name, value) in values {
                assert!(super::find(&whole, value).is_none(), "{name} leaked");
            }
            for first in 0..=input.len() {
                for second in first..=input.len() {
                    let chunks = [&input[..first], &input[first..second], &input[second..]];
                    assert_eq!(run(&chunks), whole, "split at {first} and {second}");
                }
            }
        }
    }

    #[test]
    fn many_values_redact_a_repeated_one_and_ignore_one_that_never_occurs() {
        let mut values: Vec<(String, Vec<u8>)> = (0..50)
            .map(|index| {
                (
                    format!("NEVER{index}"),
                    format!("never-{index}-x").into_bytes(),
                )
            })
            .collect();
        values.push(("HIT".to_owned(), b"s3cret".to_vec()));
        let mut redactor = Redactor::with(values);
        let input = b"s3cret;".repeat(200);
        let mut out = Vec::new();
        redactor.apply(&input, &mut out);
        redactor.flush(&mut out);
        assert_eq!(out, b"[redacted:HIT];".repeat(200));
    }
}
