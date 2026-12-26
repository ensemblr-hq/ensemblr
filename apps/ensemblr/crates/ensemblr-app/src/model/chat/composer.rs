//! The composer's rules as plain data (phase 8, Builder C), with byte
//! offsets as Concierge's `model/composer.rs` has them: which popup the
//! text at the caret opens (`@` files, `/` slash commands, `#` issues),
//! what a pick replaces, what a long paste turns into
//! ([`ensemblr_core::attachment::AUTO_CONVERT_CHARS`]), the message the
//! field and its tokens make, a refused message given back, the thinking
//! levels ⌥T steps through, when the context gauge shows, and the `!`
//! shell command ([`shell`]).

use std::ops::Range;

use ensemblr_client::{ContextUsage, SlashCommandInfo};
use ensemblr_core::attachment::{AUTO_CONVERT_CHARS, Attachment};
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::message::{Message, Token};
use ensemblr_core::{HarnessId, ThinkingLevel};

/// The share of the context window past which the gauge shows even when
/// config.json says to show it only when it matters.
pub(crate) const GAUGE_FROM: f64 = 0.7;

/// The most rows a popup lists.
pub(crate) const POPUP_MAX: usize = 50;

/// What a popup lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sigil {
    /// `@`: the Workspace's other Sessions ([`chats`]), then its files and
    /// folders.
    Files,
    /// `/`: the Harness's slash commands, at the start of the message.
    Commands,
    /// `#`: Tracker issues and the Project's pull requests ([`references`]).
    Issues,
}

/// The word at the caret that opens a popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Trigger {
    /// Which popup.
    pub(crate) sigil: Sigil,
    /// Where its sigil is, a byte offset.
    pub(crate) at: usize,
    /// What follows the sigil up to the caret.
    pub(crate) query: String,
}

impl Trigger {
    /// The bytes a pick replaces: the sigil and the query.
    pub(crate) const fn range(&self) -> Range<usize> {
        self.at..self.at + 1 + self.query.len()
    }
}

/// The popup the word ending at byte `cursor` of `text` opens: a word that
/// starts with `@` or `#` after a space or at the start, or with `/` at the
/// start of the message. Nothing inside an attachment's token (`tokens`,
/// their byte ranges) opens one, nor anything in a shell command
/// ([`shell`]), where `@`, `#` and `/` are the shell's: a draft that
/// starts with `!` and has no token and an empty tray (`tray_empty`).
pub(crate) fn trigger_at(
    text: &str,
    cursor: usize,
    tokens: &[Range<usize>],
    tray_empty: bool,
) -> Option<Trigger> {
    if text.starts_with(shell::SIGIL) && tokens.is_empty() && tray_empty {
        return None;
    }
    let before = text.get(..cursor)?;
    let start = before
        .char_indices()
        .rev()
        .find(|(_, character)| character.is_whitespace())
        .map_or(0, |(at, character)| at + character.len_utf8());
    let word = before.get(start..)?;
    let sigil = match word.chars().next()? {
        '@' => Sigil::Files,
        '#' => Sigil::Issues,
        '/' if before
            .get(..start)
            .is_some_and(|ahead| ahead.trim().is_empty()) =>
        {
            Sigil::Commands
        }
        _ => return None,
    };
    if tokens
        .iter()
        .any(|token| token.start < cursor && start < token.end)
    {
        return None;
    }
    Some(Trigger {
        sigil,
        at: start,
        query: word.get(1..).unwrap_or_default().to_owned(),
    })
}

/// The slash commands that match `query`, by index: names that start with
/// it first, then names that hold it, each in the Harness's order.
pub(crate) fn commands(commands: &[SlashCommandInfo], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let names: Vec<String> = commands.iter().map(|c| c.name.to_lowercase()).collect();
    let starting = names
        .iter()
        .enumerate()
        .filter(|(_, n)| n.starts_with(&query));
    let holding = names
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.starts_with(&query) && n.contains(&query));
    starting
        .chain(holding)
        .map(|(index, _)| index)
        .take(POPUP_MAX)
        .collect()
}

/// Whether pasting `text` puts it in the tray rather than the field:
/// config.json's `autoConvertLongText` is `on` and it is longer than
/// [`AUTO_CONVERT_CHARS`].
pub(crate) fn converts(text: &str, on: bool) -> bool {
    on && text.chars().nth(AUTO_CONVERT_CHARS).is_some()
}

/// What an attachment's token holds in the field's text: its name, on one
/// line (a token's text can't hold a control character).
pub(crate) fn token_text(attachment_name: &str) -> String {
    let text: String = attachment_name
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let text = text.trim();
    if text.is_empty() {
        "attachment".to_owned()
    } else {
        text.to_owned()
    }
}

/// The message `text` makes with its `spans` (each token's byte range and
/// its attachment, `None` while it is still being stored) and the `tray`.
/// A token still being stored leaves the message, its text with it.
pub(crate) fn message<'a>(
    text: &str,
    spans: impl IntoIterator<Item = (Range<usize>, Option<&'a Attachment>)>,
    tray: Vec<Attachment>,
) -> Message {
    let mut out = String::with_capacity(text.len());
    let mut tokens = Vec::new();
    let mut copied = 0;
    for (range, attachment) in spans {
        let (Some(before), Some(own)) = (text.get(copied..range.start), text.get(range.clone()))
        else {
            continue;
        };
        out.push_str(before);
        if let Some(attachment) = attachment {
            let start = offset(out.len());
            out.push_str(own);
            tokens.push(Token {
                range: start..offset(out.len()),
                attachment: attachment.clone(),
            });
        }
        copied = range.end;
    }
    out.push_str(text.get(copied..).unwrap_or_default());
    Message {
        text: out,
        tokens,
        tray,
    }
}

/// `back`, a message the daemon refused, given back to a draft that holds
/// `current`: after it, a blank line between, its tray after the draft's. A
/// blank `back` leaves `current` as it is.
pub(crate) fn appended(current: Message, back: Message) -> Message {
    if back.is_blank() {
        return current;
    }
    if current.is_blank() {
        let mut tray = current.tray;
        for kept in back.tray {
            if !tray.contains(&kept) {
                tray.push(kept);
            }
        }
        return Message { tray, ..back };
    }
    let mut text = current.text;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push('\n');
    let shift = offset(text.len());
    text.push_str(&back.text);
    let mut tokens = current.tokens;
    tokens.extend(back.tokens.into_iter().map(|token| Token {
        range: token.range.start + shift..token.range.end + shift,
        ..token
    }));
    let mut tray = current.tray;
    for kept in back.tray {
        if !tray.contains(&kept) {
            tray.push(kept);
        }
    }
    Message { text, tokens, tray }
}

/// The thinking level after `now` among `levels`, round to the first;
/// `None` when the model has none.
pub(crate) fn next_level(
    levels: &[ThinkingLevel],
    now: Option<ThinkingLevel>,
) -> Option<ThinkingLevel> {
    let at = now.and_then(|now| levels.iter().position(|level| *level == now));
    match at {
        Some(at) => levels.get((at + 1) % levels.len()).copied(),
        None => levels.first().copied(),
    }
}

/// Whether the picker offers `entry` to a tab whose Session is pinned to
/// `pinned`'s Harness once it has sent (`None`: a draft tab, anything).
pub(crate) fn pickable(entry: &ModelEntry, pinned: Option<HarnessId>) -> bool {
    pinned.is_none_or(|harness| harness == entry.harness)
}

/// The catalogue's entry for `model`, or its default model for `None`:
/// the one the picker's button shows.
pub(crate) fn find_model<'a>(
    catalogue: &'a Catalogue,
    model: Option<&str>,
) -> Option<&'a ModelEntry> {
    catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .find(|entry| model.map_or(entry.is_default, |model| entry.id == model))
}

/// How full `usage` is, from 0 to 1.
#[expect(
    clippy::cast_precision_loss,
    reason = "a token count is far below 2^52"
)]
pub(crate) fn fullness(usage: ContextUsage) -> f64 {
    if usage.window == 0 {
        0.
    } else {
        (usage.used as f64 / usage.window as f64).clamp(0., 1.)
    }
}

/// Whether the gauge shows: once the Session has used some of its context
/// window, always while config.json's `alwaysShowContextUsage` is on, else
/// past [`GAUGE_FROM`]. An empty ring read as an unchecked radio button.
pub(crate) fn shows_gauge(usage: Option<ContextUsage>, always: bool) -> bool {
    usage.is_some_and(|usage| usage.used > 0 && (always || fullness(usage) > GAUGE_FROM))
}

/// A byte offset as a token's.
fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

mod chats;
mod matching;
mod references;
pub(crate) mod shell;

pub(crate) use chats::{CHAT_MARK, ChatRef, chats};
pub(crate) use references::{
    Found, ISSUE_MARK, LINEAR_MARK, Own, PULL_MARK, PullState, Reference, ReferenceKind, own_issue,
    own_pull, references,
};

#[cfg(test)]
mod tests;
