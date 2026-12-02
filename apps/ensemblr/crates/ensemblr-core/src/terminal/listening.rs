//! The address a run script listens on, read from the text its terminal
//! shows, for the dock's Open :PORT. Phase 9, Builder B.
//!
//! The scanner reads printed text only: the terminal's parser hands it what
//! it prints, so styles and links around an address are gone by then (Vite
//! bolds its port). Three forms name a port:
//!
//! - a host then a colon: `localhost`, `127.0.0.1`, `0.0.0.0`, `[::1]` or
//!   `[::]`, bare or after `http://` or `https://` (Vite, Next.js, Django,
//!   Rails); after any other scheme it is a database's or a debugger's
//!   (`jdbc:postgresql://localhost:5432`, `ws://127.0.0.1:9229`);
//! - `on port` or `at port`, perhaps `port(s)` and a `:` or `=` after it
//!   (Express's "listening on port 3000", Spring Boot's "Tomcat started on
//!   port(s): 8080");
//! - `on :` or `at :` (Gin's "Listening and serving HTTP on :8080").
//!
//! A line that says, before the port, that it is taken or failed, or that
//! it belongs to a helper, names none: Create React App's `Something is
//! already running on port 3000`, Spring Boot's `LiveReload server is
//! running on port 35729`, Prisma's `PostgreSQL database ... at
//! "localhost:5432"`. The words count whole, in any case.
//!
//! The port is two to five digits ending at a byte that isn't a letter, a
//! digit or `_`; any byte above ASCII ends it too. Digits that run to the
//! end of a chunk wait for the next one, which may carry more of them: an
//! address that is the very last thing a script ever prints isn't found.

use std::mem;

/// The most the scanner keeps of the text before a chunk: the line that
/// text ends in, so a word early on the line still passes a port over, up
/// to this.
const CARRY: usize = 512;

/// The hosts, lower case.
const HOSTS: [&[u8]; 5] = [b"localhost", b"127.0.0.1", b"0.0.0.0", b"[::1]", b"[::]"];

/// The words before `port` or `:` that say a server listens there.
const LISTENERS: [&[u8]; 2] = [b"on", b"at"];

/// Whole words that, earlier on the port's line, say it isn't the app's:
/// taken or failed, or a helper's.
const PASSED_OVER: [&[u8]; 11] = [
    b"already",
    b"in use",
    b"error",
    b"fail",
    b"failed",
    b"failure",
    b"unable",
    b"cannot",
    b"could not",
    b"livereload",
    b"database",
];

/// The schemes an address the app serves may have.
const WEB_SCHEMES: [&[u8]; 2] = [b"http://", b"https://"];

/// The most spaces or tabs a form allows between its parts.
const MAX_SPACES: usize = 3;

/// Reads a run's printed text as it comes, a chunk at a time, keeping the
/// end of the text before so an address split across two is still found.
#[derive(Debug, Clone, Default)]
pub struct Scanner {
    /// The end of the text read so far, at most `CARRY` bytes.
    carry: Vec<u8>,
    /// The carry and the chunk being read, reused.
    text: Vec<u8>,
}

impl Scanner {
    /// The first port from 1 to 65535 named in `bytes`, read on from the
    /// text fed before. The caller stops feeding it after the first.
    #[must_use]
    pub fn feed(&mut self, bytes: &[u8]) -> Option<u16> {
        let mut text = mem::take(&mut self.text);
        text.clear();
        text.extend_from_slice(&self.carry);
        text.extend_from_slice(bytes);
        let found = first_port(&text, self.carry.len());
        self.carry.clear();
        if found.is_none() {
            let line = text.len() - line_end(&text).len();
            let kept = line.max(text.len().saturating_sub(CARRY));
            self.carry
                .extend_from_slice(text.get(kept..).unwrap_or_default());
        }
        self.text = text;
        found
    }
}

/// The first port named in `text` whose digits end at `from` or later; one
/// that ended before `from` was read with the text before.
fn first_port(text: &[u8], from: usize) -> Option<u16> {
    text.iter()
        .enumerate()
        .filter(|&(at, byte)| {
            byte.is_ascii_digit()
                && !at
                    .checked_sub(1)
                    .and_then(|before| text.get(before))
                    .is_some_and(u8::is_ascii_digit)
        })
        .find_map(|(start, _)| port_at(text, start, from))
}

/// The port whose digits start at `start` in `text`, if a form names it
/// and no word earlier on its line passes it over. The byte after the
/// digits must be in `text`, at `from` or later, and end a word. The form
/// is checked first, since it reads only the end of the text before.
fn port_at(text: &[u8], start: usize, from: usize) -> Option<u16> {
    let digits = text
        .get(start..)?
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let end = start + digits;
    let after = *text.get(end)?;
    if end < from || !(2..=5).contains(&digits) || after.is_ascii_alphanumeric() || after == b'_' {
        return None;
    }
    let before = text.get(..start)?;
    if !names_port(before)
        || PASSED_OVER
            .iter()
            .any(|word| mentions(line_end(before), word))
    {
        return None;
    }
    let port: u32 = std::str::from_utf8(text.get(start..end)?)
        .ok()?
        .parse()
        .ok()?;
    u16::try_from(port).ok().filter(|port| *port > 0)
}

/// The part of `before` on its last line: after its last line feed or
/// carriage return.
fn line_end(before: &[u8]) -> &[u8] {
    before
        .rsplit(|byte| matches!(byte, b'\n' | b'\r'))
        .next()
        .unwrap_or(before)
}

/// Whether `line` ends in one of the three forms, so the digits after it
/// are a port.
fn names_port(line: &[u8]) -> bool {
    let colon = line.strip_suffix(b":");
    colon.is_some_and(|host| {
        HOSTS
            .iter()
            .filter_map(|name| strip_suffix(host, name))
            .any(served)
    }) || colon
        .and_then(|rest| trim_spaces(rest, 1))
        .is_some_and(ends_in_listener)
        || before_port_word(line)
            .and_then(|rest| trim_spaces(rest, 1))
            .is_some_and(ends_in_listener)
}

/// What comes before the word `port` at the end of `line`, read back over
/// the spaces, the `:` or `=`, and the `(s)` that may follow it.
fn before_port_word(line: &[u8]) -> Option<&[u8]> {
    let rest = trim_spaces(line, 0)?;
    let rest = rest
        .strip_suffix(b":")
        .or_else(|| rest.strip_suffix(b"="))
        .unwrap_or(rest);
    let rest = trim_spaces(rest, 0)?;
    let rest = strip_suffix(rest, b"(s)").unwrap_or(rest);
    strip_suffix(rest, b"port")
}

/// Whether a host that `before` leads up to is one the app serves: bare,
/// or after a web scheme, and never after user info (`user:pass@`), which
/// a dev server's own address doesn't carry and a database's often does.
fn served(before: &[u8]) -> bool {
    if before.ends_with(b"@") {
        return false;
    }
    !before.ends_with(b"://")
        || WEB_SCHEMES
            .iter()
            .filter_map(|scheme| strip_suffix(before, scheme))
            .any(|rest| !rest.last().is_some_and(u8::is_ascii_alphanumeric))
}

/// Whether `text` ends in a whole `on` or `at`, in any case.
fn ends_in_listener(text: &[u8]) -> bool {
    LISTENERS
        .iter()
        .filter_map(|word| strip_suffix(text, word))
        .any(|before| !before.last().is_some_and(u8::is_ascii_alphanumeric))
}

/// `text` without the spaces and tabs at its end, if there are from `min`
/// to `MAX_SPACES` of them.
fn trim_spaces(text: &[u8], min: usize) -> Option<&[u8]> {
    let spaces = text
        .iter()
        .rev()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count();
    (min..=MAX_SPACES)
        .contains(&spaces)
        .then(|| text.get(..text.len() - spaces))
        .flatten()
}

/// `text` without `suffix` at its end, matched in any case.
fn strip_suffix<'a>(text: &'a [u8], suffix: &[u8]) -> Option<&'a [u8]> {
    let start = text.len().checked_sub(suffix.len())?;
    text.get(start..)?
        .eq_ignore_ascii_case(suffix)
        .then(|| text.get(..start))
        .flatten()
}

/// Whether `line` holds `word` as a whole word, in any case.
fn mentions(line: &[u8], word: &[u8]) -> bool {
    line.windows(word.len())
        .enumerate()
        .filter(|(_, window)| window.eq_ignore_ascii_case(word))
        .any(|(at, _)| {
            let starts = !at
                .checked_sub(1)
                .and_then(|before| line.get(before))
                .is_some_and(u8::is_ascii_alphanumeric);
            let ends = !line
                .get(at + word.len())
                .is_some_and(u8::is_ascii_alphanumeric);
            starts && ends
        })
}
