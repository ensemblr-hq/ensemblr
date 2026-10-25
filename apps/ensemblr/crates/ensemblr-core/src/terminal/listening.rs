//! The address a run script listens on, read from its output, for the
//! dock's Open :PORT: `localhost`, `127.0.0.1`, `0.0.0.0`, `[::1]` or
//! `[::]` then a colon and a port, with or without `http://`. Phase 9,
//! Builder B.
//!
//! The port is two to five digits ending at a byte that isn't a letter, a
//! digit or `_`; any byte above ASCII ends it too. Digits that run to the
//! end of a chunk wait for the next one, which may carry more of them: an
//! address that is the very last thing a script ever prints isn't found.

/// What the scanner keeps of the output before a chunk.
const CARRY: usize = 96;

/// The longest address with the byte after it, `127.0.0.1:65535/`: one that
/// starts in the carry ends this far into the next chunk.
const LONGEST: usize = 16;

/// The hosts, lower case.
const HOSTS: [&[u8]; 5] = [b"localhost", b"127.0.0.1", b"0.0.0.0", b"[::1]", b"[::]"];

/// Reads a run's output as it comes, a chunk at a time, keeping the end of
/// the last chunk so an address split across two is still found.
#[derive(Debug, Clone, Default)]
pub struct Scanner {
    /// The end of the last chunk, at most 96 bytes.
    carry: Vec<u8>,
}

impl Scanner {
    /// The first port from 1 to 65535 an address in `bytes` names, if one
    /// does. The caller stops feeding it after the first.
    #[must_use]
    pub fn feed(&mut self, bytes: &[u8]) -> Option<u16> {
        // An address that starts in the carry ends in the chunk's head.
        let head = bytes.get(..LONGEST).unwrap_or(bytes);
        let carried = self.carry.len();
        self.carry.extend_from_slice(head);
        let found = first_port(&self.carry).or_else(|| first_port(bytes));
        self.carry.truncate(carried);
        if found.is_some() {
            self.carry.clear();
        } else if let Some(tail) = bytes.last_chunk::<CARRY>() {
            self.carry.clear();
            self.carry.extend_from_slice(tail);
        } else {
            self.carry.extend_from_slice(bytes);
            let excess = self.carry.len().saturating_sub(CARRY);
            self.carry.drain(..excess);
        }
        found
    }
}

/// The first port an address in `text` names, leaving out one whose digits
/// reach its end.
fn first_port(text: &[u8]) -> Option<u16> {
    text.iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b':')
        .find_map(|(colon, _)| port_at(text, colon))
}

/// The port of the address whose colon is at `colon`, if it is one.
fn port_at(text: &[u8], colon: usize) -> Option<u16> {
    let before = text.get(..colon)?;
    if !HOSTS.iter().any(|host| {
        before
            .len()
            .checked_sub(host.len())
            .and_then(|start| before.get(start..))
            .is_some_and(|end| end.eq_ignore_ascii_case(host))
    }) {
        return None;
    }
    let after = text.get(colon + 1..)?;
    let digits = after
        .iter()
        .take(6)
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    // The byte after the digits must be in `text`, and end a word.
    let end = *after.get(digits)?;
    if !(2..=5).contains(&digits) || end.is_ascii_alphanumeric() || end == b'_' {
        return None;
    }
    let port: u32 = std::str::from_utf8(after.get(..digits)?)
        .ok()?
        .parse()
        .ok()?;
    u16::try_from(port).ok().filter(|port| *port > 0)
}
