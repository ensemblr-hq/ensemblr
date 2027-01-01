//! Bounded, streaming plain-text tails for Codex command output.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ensemblr_harness::BackgroundOutput;
use tokio::time::Instant;

const TAIL_BYTES: usize = 8 * 1024;
const SESSION_TAILS: usize = 16;
const DAEMON_TAILS: usize = 2 * 1024 * 1024 / TAIL_BYTES;
const FINAL_TAIL_LIFETIME: Duration = Duration::from_secs(30);
static RESERVED: AtomicUsize = AtomicUsize::new(0);

/// Tail slots keyed by command item id, including candidates that have not been listed yet.
#[derive(Debug, Default)]
pub(super) struct Tails(HashMap<String, Tail>);

impl Tails {
    /// Appends an output `delta` for `item`, returning whether a tail had room to track it.
    pub(super) fn append(&mut self, item: &str, process: Option<&str>, delta: &str) -> bool {
        if !self.0.contains_key(item) {
            if self.0.len() == SESSION_TAILS {
                let expendable = self
                    .0
                    .iter()
                    .find(|(_, tail)| tail.expires.is_some())
                    .or_else(|| {
                        process.and_then(|_| self.0.iter().find(|(_, tail)| tail.process.is_none()))
                    });
                let Some((old, _)) = expendable else {
                    return false;
                };
                let old = old.clone();
                self.0.remove(&old);
            }
            let Some(tail) = Tail::reserve(process) else {
                return false;
            };
            self.0.insert(item.to_owned(), tail);
        }
        if let Some(tail) = self.0.get_mut(item)
            && tail.expires.is_none()
        {
            tail.append(delta);
        }
        true
    }

    /// Maps a provisional tail for `item` onto its listed `process`.
    pub(super) fn identify(&mut self, item: &str, process: &str) {
        if let Some(tail) = self.0.get_mut(item) {
            tail.process = Some(process.to_owned());
        }
    }

    /// Keeps the final tail for a listed `item` and drops output for an ordinary completed command.
    pub(super) fn finish(&mut self, item: &str) {
        if let Some(tail) = self.0.get_mut(item)
            && tail.process.is_some()
        {
            tail.expires = Some(Instant::now() + FINAL_TAIL_LIFETIME);
        } else {
            self.0.remove(item);
        }
    }

    /// Returns the earliest expiration of a final tail, if any.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.0.values().filter_map(|tail| tail.expires).min()
    }

    /// Releases final tails whose display window ended by `now`.
    pub(super) fn expire(&mut self, now: Instant) {
        self.0
            .retain(|_, tail| tail.expires.is_none_or(|deadline| deadline > now));
    }

    /// Whether a retained tail identifies the process `id`.
    pub(super) fn knows(&self, id: &str) -> bool {
        self.0
            .values()
            .any(|tail| tail.process.as_deref() == Some(id))
    }

    /// Copies the retained plain text and accounting for process `id`.
    pub(super) fn output(&self, id: &str) -> Option<BackgroundOutput> {
        self.0
            .values()
            .find(|tail| tail.process.as_deref() == Some(id))
            .map(Tail::output)
    }

    /// The same for the command `item`, whose process id another command may
    /// have had before it.
    pub(super) fn of_item(&self, item: &str) -> Option<BackgroundOutput> {
        self.0.get(item).map(Tail::output)
    }
}

/// One fixed-size output buffer and its control-sequence state across notifications.
#[derive(Debug)]
struct Tail {
    bytes: VecDeque<u8>,
    total: u64,
    cut: bool,
    process: Option<String>,
    state: Control,
    expires: Option<Instant>,
}

impl Tail {
    /// Copies the retained plain text and its accounting.
    fn output(&self) -> BackgroundOutput {
        let bytes: Vec<u8> = self.bytes.iter().copied().collect();
        BackgroundOutput {
            text: String::from_utf8_lossy(&bytes).into_owned(),
            total_bytes: self.total,
            truncated: self.cut,
        }
    }

    /// Reserves one daemon-wide slot for the new tail, optionally identified by `process`.
    fn reserve(process: Option<&str>) -> Option<Self> {
        RESERVED
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |slots| {
                (slots < DAEMON_TAILS).then_some(slots + 1)
            })
            .ok()?;
        Some(Self {
            bytes: VecDeque::new(),
            total: 0,
            cut: false,
            process: process.map(str::to_owned),
            state: Control::Text,
            expires: None,
        })
    }

    /// Retains up to 8 KiB of sanitized `delta` and accounts for its original byte length.
    fn append(&mut self, delta: &str) {
        self.total = self.total.saturating_add(delta.len() as u64);
        for ch in delta.chars().filter(|ch| self.state.text(*ch)) {
            while self.bytes.len() + ch.len_utf8() > TAIL_BYTES {
                self.bytes.pop_front();
                while self.bytes.front().is_some_and(|byte| byte & 0xc0 == 0x80) {
                    self.bytes.pop_front();
                }
                self.cut = true;
            }
            self.bytes.extend(ch.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
}

impl Drop for Tail {
    /// Returns this tail's slot to the daemon-wide budget.
    fn drop(&mut self) {
        RESERVED.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Terminal control sequences may span separate output deltas.
#[derive(Debug, Clone, Copy)]
enum Control {
    Text,
    Escape,
    Intermediate,
    Csi,
    String { osc: bool, escaped: bool },
}

impl Control {
    /// Advances the terminal sequence state for `ch` and reports whether the character is printable.
    fn text(&mut self, ch: char) -> bool {
        *self = match (*self, ch) {
            (Self::String { osc: true, .. }, '\x07')
            | (Self::String { escaped: true, .. }, '\\')
            | (Self::String { .. }, '\u{009c}')
            | (_, '\x18' | '\x1a') => Self::Text,
            (Self::String { osc, .. }, ch) => Self::String {
                osc,
                escaped: ch == '\x1b',
            },
            (_, '\x1b') => Self::Escape,
            (Self::Escape, '[') | (_, '\u{009b}') | (Self::Csi, ' '..='?') => Self::Csi,
            (Self::Escape, ']') | (_, '\u{009d}') => Self::String {
                osc: true,
                escaped: false,
            },
            (Self::Escape, 'P' | 'X' | '^' | '_')
            | (_, '\u{0090}' | '\u{0098}' | '\u{009e}' | '\u{009f}') => Self::String {
                osc: false,
                escaped: false,
            },
            (Self::Escape | Self::Intermediate, ' '..='/') => Self::Intermediate,
            (Self::Text, ch) => return ch == '\n' || ch == '\t' || !ch.is_control(),
            _ => Self::Text,
        };
        false
    }
}
