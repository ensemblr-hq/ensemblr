//! The text the daemon asks a model for (ADR 0147): today a Session's
//! title, made by the Text generation model rather than the Session's own.
//! This module holds the pure parts: which model is the default, the
//! prompt, and how an answer becomes a title.

use crate::catalogue::{Catalogue, ModelEntry};
use crate::naming;
use crate::session::HarnessId;

/// The most characters of the user's title instructions that reach the
/// prompt; the Settings field says so past it.
pub const INSTRUCTIONS_MAX: usize = 500;

/// The most characters of a first message a title prompt sends: as much
/// as Claude Code reads when it titles its own sessions.
pub const MESSAGE_MAX: usize = 1000;

/// The Harnesses a default may come from, in the order they are asked:
/// Claude Code's Haiku first, then Codex's small model, then Pi's, then
/// Muse Code's.
const ORDER: [HarnessId; 4] = [
    HarnessId::ClaudeCode,
    HarnessId::Codex,
    HarnessId::Pi,
    HarnessId::Muse,
];

/// The words a small model's id or name carries: the families each
/// Harness reports for its quick, cheap models. Matched against the
/// models a Harness reports, so a newer `gpt-7-luna` or Haiku is found
/// without a change here.
const SMALL: [&str; 7] = ["haiku", "luna", "mini", "nano", "flash", "lite", "ember"];

/// The model text generation runs on when the user picked none: the first
/// small model of the first Harness in [`ORDER`] that offers one, from the
/// models the Ready Harnesses report. `None` when none does; the caller
/// then uses the Session's own model.
#[must_use]
pub fn default_model(catalogue: &Catalogue) -> Option<&ModelEntry> {
    let models = || catalogue.groups.iter().flat_map(|group| &group.models);
    ORDER
        .into_iter()
        .find_map(|harness| models().find(|entry| entry.harness == harness && is_small(entry)))
}

/// Whether `entry`'s id or name holds one of [`SMALL`]'s words as a word
/// of its own: `gemini` holds `mini` and is no smaller for it.
fn is_small(entry: &ModelEntry) -> bool {
    [&entry.id, &entry.display_name].into_iter().any(|text| {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| SMALL.contains(&word))
    })
}

/// The user's title instructions as the prompt takes them: trimmed, and
/// cut to [`INSTRUCTIONS_MAX`] characters.
#[must_use]
pub fn instructions(raw: &str) -> &str {
    cut(raw.trim(), INSTRUCTIONS_MAX)
}

/// The one-shot prompt that titles a Session whose first message is
/// `message`. The rules come first and hold; the user's `instructions`,
/// when there are any, follow as preferences inside the prompt, never in
/// place of its rules.
#[must_use]
pub fn title_prompt(message: &str, instructions: &str) -> String {
    let message = cut(message.trim(), MESSAGE_MAX);
    let mut prompt = String::from(
        "Write a short title for a coding chat that starts with the message below. \
         Reply with the title only: one line of at most six words, in the message's \
         language, with no quotes and no full stop. Don't answer the message, and \
         don't use any tools.\n\n",
    );
    let theirs = self::instructions(instructions);
    if !theirs.is_empty() {
        prompt.push_str(
            "The user's preferences for titles follow. Apply them where they don't \
             conflict with the rules above.\n<preferences>\n",
        );
        prompt.push_str(theirs);
        prompt.push_str("\n</preferences>\n\n");
    }
    prompt.push_str("<message>\n");
    prompt.push_str(message);
    prompt.push_str("\n</message>");
    prompt
}

/// A title from the model's `answer`: its first line, without quotes, a
/// `Title:` label or a full stop, cut at a word like a first-line tab
/// name. `None` when nothing is left.
#[must_use]
pub fn title(answer: &str) -> Option<String> {
    let line = answer
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    let line = line
        .strip_prefix("Title:")
        .or_else(|| line.strip_prefix("title:"))
        .unwrap_or(line)
        .trim()
        .trim_end_matches('.')
        .trim_matches(|c| matches!(c, '"' | '\'' | '`' | '*'))
        .trim_end_matches('.')
        .trim();
    naming::tab_title(line)
}

/// `text` cut to `max` characters.
#[must_use]
pub fn cut(text: &str, max: usize) -> &str {
    text.char_indices()
        .nth(max)
        .map_or(text, |(end, _)| text.get(..end).unwrap_or(text))
}

#[cfg(test)]
pub(crate) mod tests;
