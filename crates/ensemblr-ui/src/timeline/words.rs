//! The timeline's own words: durations, counts, the work line's headline,
//! and an answer as plain text. Words that name a Harness come from the app.

use std::time::Duration;

use super::model::WorkLine;

/// A call that waits for the user's answer, beside its diamond.
pub const WAITING_FOR_YOU: &str = "Waiting for you";

/// How long something took: "<0.1s", "0.4s", "12s", "2m 11s", "1h 2m",
/// as Ensemblr's ledger reads.
#[must_use]
pub fn duration(took: Duration) -> String {
    let ms = took.as_millis();
    let secs = ms / 1_000;
    match secs {
        0 if ms < 100 => "<0.1s".to_owned(),
        0..=9 => format!("{secs}.{}s", ms % 1_000 / 100),
        10..=59 => format!("{secs}s"),
        60..=3_599 => format!("{}m {}s", secs / 60, secs % 60),
        _ => format!("{}h {}m", secs / 3_600, secs % 3_600 / 60),
    }
}

/// How long a turn has run or worked, as a stopwatch reads: "12s",
/// "3m 05s", "1h 02m". Whole seconds: a turn's clock ticks once a second.
#[must_use]
pub fn elapsed(took: Duration) -> String {
    let secs = took.as_secs();
    match (secs / 3_600, secs / 60 % 60, secs % 60) {
        (0, 0, secs) => format!("{secs}s"),
        (0, minutes, secs) => format!("{minutes}m {secs:02}s"),
        (hours, minutes, _) => format!("{hours}h {minutes:02}m"),
    }
}

/// `n` and `noun`, plural unless there is one.
#[must_use]
pub fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// A diff summary's head: "3 files changed".
#[must_use]
pub fn files_changed(n: usize) -> String {
    if n == 1 {
        "1 file changed".to_owned()
    } else {
        format!("{n} files changed")
    }
}

/// The control under a folded file grid: "Show all 106 files".
#[must_use]
pub fn show_all_files(n: usize) -> String {
    if n == 2 {
        "Show both files".to_owned()
    } else {
        format!("Show all {n} files")
    }
}

/// The control under a file grid shown whole, which folds it again.
pub const SHOW_FEWER: &str = "Show fewer";

/// The tooltip of a file grid's controls once it shows whole.
pub const FOLD_FILES: &str = "Fold to the first row";

/// A settled turn's work line: "Worked for 9s · 4 tool calls", or only the
/// calls when the turn took under a second or its times aren't known.
#[must_use]
pub fn worked(work: &WorkLine) -> String {
    let calls = count(work.calls, "tool call");
    match work.worked.filter(|took| took.as_secs() >= 1) {
        Some(took) => format!("Worked for {} · {calls}", elapsed(took)),
        None => calls,
    }
}

/// What failed on the way, after the headline: "1 failed".
#[must_use]
pub fn failed_calls(work: &WorkLine) -> Option<String> {
    (work.failed_calls > 0).then(|| format!("{} failed", work.failed_calls))
}

/// What an image read's placeholder says while its picture is found.
pub const LOADING: &str = "Loading…";

/// A picture's size in pixels: "1920 × 1080".
#[must_use]
pub fn pixels((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}

/// A thinking block's line once it is done.
#[must_use]
pub fn thought_for(took: Option<Duration>) -> String {
    took.map_or_else(
        || "Thought".to_owned(),
        |took| format!("Thought for {}", duration(took)),
    )
}

/// A sub-agent card's facts: "14 steps · 2m 11s".
#[must_use]
pub fn sub_agent_facts(steps: usize, took: Option<Duration>) -> String {
    let steps = count(steps, "step");
    match took {
        Some(took) => format!("{steps} · {}", elapsed(took)),
        None => steps,
    }
}

/// The task list's line: "Tasks · 3 of 7 done".
#[must_use]
pub fn tasks(done: usize, all: usize) -> String {
    format!("Tasks · {done} of {all} done")
}

/// A test run's line: "612 passed · 2 failed".
#[must_use]
pub fn tests(passed: usize, failed: usize) -> String {
    if failed == 0 {
        format!("{passed} passed")
    } else {
        format!("{passed} passed · {failed} failed")
    }
}

/// The countdown to a rate limit's reset, `left` from now: "1:42:10", or
/// "4:05" under an hour.
#[must_use]
pub fn countdown(left: Duration) -> String {
    let left = left.as_secs();
    let (hours, minutes, seconds) = (left / 3_600, left % 3_600 / 60, left % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A rate limit's line while it counts down: "Resets in 1:42:10".
#[must_use]
pub fn resets_in(left: &str) -> String {
    format!("Resets in {left}")
}

/// What an answer cut short by a stop ends with.
pub const STOPPED: &str = "Stopped before it finished.";

/// What a prompt on its way says under it.
pub const SENDING: &str = "Sending…";

/// The label over a call's raw input in Concierge's preset.
pub const DETAILS: &str = "Details";

/// The labels over an opened call's parts.
pub const INPUT: &str = "Input";
/// See [`INPUT`].
pub const OUTPUT: &str = "Output";

/// What a call cut to its start says under it.
pub const SHOWN_FIRST: &str = "Showing the first 2 KB.";

/// A long prompt's way to the rest.
pub const SHOW_MORE: &str = "Show more";
/// See [`SHOW_MORE`].
pub const SHOW_LESS: &str = "Show less";

/// The final answer's actions.
pub const COPY: &str = "Copy";
/// See [`COPY`].
pub const COPIED: &str = "Copied";
/// See [`COPY`].
pub const COPY_PLAIN: &str = "Copy as Plain Text";
/// See [`COPY`].
pub const MORE_COPY: &str = "More ways to copy";

/// A checkpoint's action.
pub const RESTORE: &str = "Restore";

/// A branchable prompt's action.
pub const BRANCH: &str = "Branch from here";
/// [`BRANCH`]'s tooltip: what the press makes, in the glossary's term.
pub const BRANCH_TIP: &str =
    "Branch from here: a new Session branch that keeps the chat up to this prompt";
/// [`BRANCH`]'s accessible description.
pub const BRANCH_DESCRIPTION: &str =
    "Opens a Session branch in a new tab, keeping the chat up to this prompt";
/// A Session branch that didn't open, before why.
pub const BRANCH_FAILED: &str = "Couldn't branch from here";
/// Asks again for a branch that didn't open.
pub const TRY_AGAIN: &str = "Try again";

/// `markdown` as plain text, for Copy as plain text: the marks that format
/// it gone, its words, lines and list items kept.
#[must_use]
pub fn plain_text(markdown: &str) -> String {
    let mut fenced = false;
    let lines: Vec<String> = markdown
        .lines()
        .filter_map(|line| {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                return None;
            }
            if fenced {
                return Some(line.to_owned());
            }
            if is_rule(line) {
                return None;
            }
            Some(inline_plain(&block_plain(line)))
        })
        .collect();
    lines.join("\n").trim().to_owned()
}

/// `markdown` as one preview line, for a sidebar row or a card: the words
/// of [`plain_text`], without list markers, its lines joined by spaces. A
/// link cut short by an earlier cut keeps its text and loses its target.
#[must_use]
pub fn preview_line(markdown: &str) -> String {
    plain_text(markdown)
        .lines()
        .map(|line| without_list_marker(line.trim()))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `line` without a list item's bullet or number.
fn without_list_marker(line: &str) -> &str {
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(bullet) {
            return rest.trim_start();
        }
    }
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    if rest.len() < line.len()
        && let Some(item) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") "))
    {
        return item.trim_start();
    }
    line
}

/// Whether `line` is a table's rule or a thematic break.
fn is_rule(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty()
        && line
            .chars()
            .all(|c| matches!(c, '-' | '|' | ':' | ' ' | '*' | '_'))
        && line
            .chars()
            .filter(|c| matches!(c, '-' | '*' | '_'))
            .count()
            >= 3
}

/// `line` without a heading's hashes or a quote's marker; a table row's
/// pipes become tabs.
fn block_plain(line: &str) -> String {
    let trimmed = line.trim_start();
    if let Some(heading) = trimmed.strip_prefix('#') {
        return heading.trim_start_matches('#').trim().to_owned();
    }
    if let Some(quote) = trimmed.strip_prefix('>') {
        return quote.trim_start().to_owned();
    }
    if trimmed.starts_with('|') {
        return trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\t");
    }
    line.to_owned()
}

/// `text` without emphasis, inline code marks, or a link's target.
fn inline_plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '`' | '[' => {}
            '_' if out.is_empty()
                || out.ends_with(' ')
                || chars.peek().is_none_or(|n| *n == ' ') => {}
            '!' if chars.peek() == Some(&'[') => {}
            ']' if chars.peek() == Some(&'(') => {
                for skipped in chars.by_ref() {
                    if skipped == ')' {
                        break;
                    }
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// The tooltip and accessible name for focusing the chat tab called `title`.
pub(crate) fn focus_tab(title: &str) -> String {
    format!("Go to {title}")
}

/// What a Question left unanswered says in an answered-questions panel.
pub(crate) const NO_ANSWER: &str = "No answer";
