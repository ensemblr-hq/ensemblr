//! Takes secret values out of a terminal's output before its grid sees
//! them, so no row sent to the app, no saved scrollback, no control-layer
//! read and no detector holds one (ADR 0114). Phase 14 hands it the values
//! Infisical resolved; until then every terminal gets [`Redactor::none`].
//! The password prompt's echo mask reuses it. Best effort: a value split
//! by an escape sequence isn't found. Phase 9, Builder B.

use std::fmt;

/// A streaming search and replace over a terminal's output.
#[derive(Clone, Default)]
pub struct Redactor {
    /// Each value, by the name `[redacted:NAME]` shows.
    values: Vec<(String, Vec<u8>)>,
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
    #[must_use]
    pub fn with(values: Vec<(String, Vec<u8>)>) -> Self {
        Self {
            values: values
                .into_iter()
                .filter(|(_, value)| !value.is_empty())
                .collect(),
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

    /// Replaces the matches in `text`. A non-final chunk retains a suffix
    /// that a later chunk could complete; a final one resolves every complete
    /// match before emitting the remainder.
    fn process(&mut self, mut text: Vec<u8>, out: &mut Vec<u8>, final_chunk: bool) {
        // The echo is masked only before the first newline.
        let newline = text.iter().position(|byte| *byte == b'\n');
        let mut at = 0;
        let mut keep = None;
        while let Some((start, length, mask)) = self.earliest(&text, at, newline) {
            // A longer value may start here and end in the next chunk.
            if !final_chunk
                && text
                    .get(start..)
                    .is_some_and(|rest| self.could_start(rest, length + 1))
            {
                keep = Some(start);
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
        let keep = keep.unwrap_or_else(|| {
            if final_chunk {
                text.len()
            } else {
                (at..text.len())
                    .find(|start| {
                        text.get(*start..)
                            .is_some_and(|rest| self.could_start(rest, 1))
                    })
                    .unwrap_or(text.len())
            }
        });
        out.extend_from_slice(text.get(at..keep).unwrap_or_default());
        if newline.is_some_and(|newline| newline < keep) {
            self.echo = None;
        }
        text.drain(..keep);
        self.carry = text;
    }

    /// Appends what it holds back, as the output ends.
    pub fn flush(&mut self, out: &mut Vec<u8>) {
        let text = std::mem::take(&mut self.carry);
        self.process(text, out, true);
        self.echo = None;
    }

    /// The first value in `text` from `at`, the longest of those that start
    /// there; the echo counts only if it ends before `newline`.
    fn earliest(
        &self,
        text: &[u8],
        at: usize,
        newline: Option<usize>,
    ) -> Option<(usize, usize, Mask)> {
        let values = self
            .values
            .iter()
            .enumerate()
            .map(|(index, (_, value))| (value.as_slice(), Mask::Value(index)));
        let echo = self
            .echo
            .as_deref()
            .map(|value| (value, Mask::Echo))
            .filter(|_| newline.is_none_or(|newline| newline >= at));
        values
            .chain(echo)
            .filter_map(|(value, mask)| {
                let start = at + find(text.get(at..)?, value)?;
                let ends_in_time = mask != Mask::Echo
                    || newline.is_none_or(|newline| start + value.len() <= newline);
                ends_in_time.then_some((start, value.len(), mask))
            })
            .min_by_key(|(start, length, _)| (*start, std::cmp::Reverse(*length)))
    }

    /// Whether `rest`, the end of the output so far, could be the start of
    /// a value at least `shortest` bytes long that the next chunk finishes.
    fn could_start(&self, rest: &[u8], shortest: usize) -> bool {
        let values = self.values.iter().map(|(_, value)| value.as_slice());
        values
            .chain(self.echo.as_deref())
            .any(|value| value.len() >= shortest.max(rest.len() + 1) && value.starts_with(rest))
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
    fn a_secret_that_prefixes_another_is_redacted_at_eof() {
        let mut redactor = prefixes();
        let mut out = Vec::new();

        redactor.apply(b"abc", &mut out);
        assert_eq!(out.as_slice(), b"");
        redactor.flush(&mut out);

        assert_eq!(out, b"[redacted:SHORT]");
    }

    #[test]
    fn a_longer_secret_split_across_chunks_uses_its_own_name() {
        let mut redactor = prefixes();
        let mut out = Vec::new();

        redactor.apply(b"before abc", &mut out);
        redactor.apply(b"def after", &mut out);
        redactor.flush(&mut out);

        assert_eq!(out, b"before [redacted:LONG] after");
    }
}
