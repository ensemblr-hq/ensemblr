//! The timeline's own words: durations, counts, the work line's headline,
//! and an answer as plain text. Words that name a Harness come from the app.

use std::time::Duration;

use ensemblr_lang::Msg;

use super::model::WorkLine;
use crate::words::{msg, tr, tr_with};

/// A call that waits for the user's answer, beside its diamond.
pub const WAITING_FOR_YOU: Msg = msg("ui-timeline-waiting-for-you");

/// How long something took: "<0.1s", "0.4s", "12s", "2m 11s", "1h 2m",
/// as Ensemblr's ledger reads.
#[must_use]
pub fn duration(took: Duration) -> String {
    let ms = took.as_millis();
    let secs = ms / 1_000;
    match secs {
        0 if ms < 100 => tr("ui-timeline-duration-under-a-tenth").to_owned(),
        0..=9 => {
            let args = [
                ("secs", secs.to_string().into()),
                ("tenth", (ms % 1_000 / 100).to_string().into()),
            ];
            tr_with("ui-timeline-duration-tenths", &args)
        }
        10..=59 => {
            let args = [("secs", secs.to_string().into())];
            tr_with("ui-timeline-duration-seconds", &args)
        }
        60..=3_599 => {
            let args = [
                ("minutes", (secs / 60).to_string().into()),
                ("secs", (secs % 60).to_string().into()),
            ];
            tr_with("ui-timeline-duration-minutes", &args)
        }
        _ => {
            let args = [
                ("hours", (secs / 3_600).to_string().into()),
                ("minutes", (secs % 3_600 / 60).to_string().into()),
            ];
            tr_with("ui-timeline-duration-hours", &args)
        }
    }
}

/// How long a turn has run or worked, as a stopwatch reads: "12s",
/// "3m 05s", "1h 02m". Whole seconds: a turn's clock ticks once a second.
#[must_use]
pub fn elapsed(took: Duration) -> String {
    let secs = took.as_secs();
    match (secs / 3_600, secs / 60 % 60, secs % 60) {
        (0, 0, secs) => {
            let args = [("secs", secs.to_string().into())];
            tr_with("ui-timeline-elapsed-seconds", &args)
        }
        (0, minutes, secs) => {
            let args = [
                ("minutes", minutes.to_string().into()),
                ("secs", format!("{secs:02}").into()),
            ];
            tr_with("ui-timeline-elapsed-minutes", &args)
        }
        (hours, minutes, _) => {
            let args = [
                ("hours", hours.to_string().into()),
                ("minutes", format!("{minutes:02}").into()),
            ];
            tr_with("ui-timeline-elapsed-hours", &args)
        }
    }
}

/// `n` tool calls, plural unless there is one.
#[must_use]
pub fn tool_calls(n: usize) -> String {
    tr_with("ui-timeline-tool-calls", &[("count", n.into())])
}

/// `n` steps, plural unless there is one.
#[must_use]
pub fn steps(n: usize) -> String {
    tr_with("ui-timeline-steps", &[("count", n.into())])
}

/// A diff summary's head: "3 files changed".
#[must_use]
pub fn files_changed(n: usize) -> String {
    tr_with("ui-timeline-files-changed", &[("count", n.into())])
}

/// The control under a folded file grid: "Show all 106 files".
#[must_use]
pub fn show_all_files(n: usize) -> String {
    tr_with("ui-timeline-show-all-files", &[("count", n.into())])
}

/// The chip that ends a folded diff summary's row of files, for those left
/// out: "9 more". No "+", which would read as an addition next to the tally.
#[must_use]
pub fn more_files(n: usize) -> String {
    tr_with("ui-timeline-more-files", &[("count", n.into())])
}

/// The control under a file grid shown whole, which folds it again.
pub const SHOW_FEWER: Msg = msg("ui-timeline-show-fewer");

/// The tooltip of a file grid's controls once it shows whole.
pub const FOLD_FILES: Msg = msg("ui-timeline-fold-files");

/// A settled turn's work line: "Worked for 9s · 4 tool calls", or only the
/// calls when the turn took under a second or its times aren't known.
#[must_use]
pub fn worked(work: &WorkLine) -> String {
    let calls = tool_calls(work.calls);
    match work.worked.filter(|took| took.as_secs() >= 1) {
        Some(took) => {
            let args = [("time", elapsed(took).into()), ("calls", calls.into())];
            tr_with("ui-timeline-worked", &args)
        }
        None => calls,
    }
}

/// What failed on the way, after the headline: "1 failed".
#[must_use]
pub fn failed_calls(work: &WorkLine) -> Option<String> {
    (work.failed_calls > 0)
        .then(|| tr_with("ui-timeline-failed", &[("count", work.failed_calls.into())]))
}

/// What an image read's placeholder says while its picture is found.
pub const LOADING: Msg = msg("ui-timeline-loading");

/// A picture's size in pixels: "1920 × 1080".
#[must_use]
pub fn pixels((width, height): (u32, u32)) -> String {
    let args = [("width", width.into()), ("height", height.into())];
    tr_with("ui-timeline-pixels", &args)
}

/// A thinking block's line once it is done.
#[must_use]
pub fn thought_for(took: Option<Duration>) -> String {
    took.map_or_else(
        || tr("ui-timeline-thought").to_owned(),
        |took| {
            let args = [("time", duration(took).into())];
            tr_with("ui-timeline-thought-for", &args)
        },
    )
}

/// A sub-agent card's facts: "14 steps · 2m 11s".
#[must_use]
pub fn sub_agent_facts(count: usize, took: Option<Duration>) -> String {
    let steps = steps(count);
    match took {
        Some(took) => {
            let args = [("steps", steps.into()), ("time", elapsed(took).into())];
            tr_with("ui-timeline-sub-agent-facts", &args)
        }
        None => steps,
    }
}

/// The task list's line: "Tasks · 3 of 7 done".
#[must_use]
pub fn tasks(done: usize, all: usize) -> String {
    let args = [("done", done.into()), ("all", all.into())];
    tr_with("ui-timeline-tasks", &args)
}

/// A test run's line: "612 passed · 2 failed".
#[must_use]
pub fn tests(passed: usize, failed: usize) -> String {
    if failed == 0 {
        tr_with("ui-timeline-tests-passed", &[("passed", passed.into())])
    } else {
        let args = [("passed", passed.into()), ("failed", failed.into())];
        tr_with("ui-timeline-tests-passed-failed", &args)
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
    tr_with("ui-timeline-resets-in", &[("left", left.into())])
}

/// What an answer cut short by a stop ends with.
pub const STOPPED: Msg = msg("ui-timeline-stopped");

/// What a prompt on its way says under it.
pub const SENDING: Msg = msg("ui-timeline-sending");

/// The label over a call's raw input in Concierge's preset.
pub const DETAILS: Msg = msg("ui-timeline-details");

/// The labels over an opened call's parts.
pub const INPUT: Msg = msg("ui-timeline-input");
/// See [`INPUT`].
pub const OUTPUT: Msg = msg("ui-timeline-output");

/// What a call cut to its start says under it.
pub const SHOWN_FIRST: Msg = msg("ui-timeline-shown-first");

/// A long prompt's way to the rest.
pub const SHOW_MORE: Msg = msg("ui-timeline-show-more");
/// See [`SHOW_MORE`].
pub const SHOW_LESS: Msg = msg("ui-timeline-show-less");

/// The final answer's actions.
pub const COPY: Msg = msg("ui-timeline-copy");
/// See [`COPY`].
pub const COPIED: Msg = msg("ui-timeline-copied");
/// See [`COPY`].
pub const COPY_PLAIN: Msg = msg("ui-timeline-copy-plain");
/// See [`COPY`].
pub const MORE_COPY: Msg = msg("ui-timeline-more-copy");

/// A checkpoint's action.
pub const RESTORE: Msg = msg("ui-timeline-restore");
/// [`RESTORE`]'s tooltip: what the press does to the files.
pub const RESTORE_TIP: Msg = msg("ui-timeline-restore-tip");

/// A branchable prompt's action.
pub const BRANCH: Msg = msg("ui-timeline-branch");
/// [`BRANCH`]'s tooltip: what the press makes, in the glossary's term.
pub const BRANCH_TIP: Msg = msg("ui-timeline-branch-tip");
/// [`BRANCH`]'s accessible description.
pub const BRANCH_DESCRIPTION: Msg = msg("ui-timeline-branch-description");
/// A Session branch that didn't open, before why.
pub const BRANCH_FAILED: Msg = msg("ui-timeline-branch-failed");
/// Asks again for a branch that didn't open.
pub const TRY_AGAIN: Msg = msg("ui-timeline-try-again");

/// `markdown` as plain text, for Copy as plain text: the marks that format
/// it gone, its words, lines and list items kept. Returns it.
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

/// `text` without emphasis, inline code marks, or a link's target. A `*`, a
/// backtick or a `[` that marks nothing is the words' own and stays, and code
/// between backticks is never read for marks. Returns the plain text.
fn inline_plain(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let code = code_spans(&chars);
    let emphasis = emphasis_marks(&chars, &code);
    let links = link_brackets(&chars, &code);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let next = chars.get(at + 1);
        match (c, code.get(at)) {
            (_, Some(Code::Delimiter)) => {}
            (_, Some(Code::Body)) => out.push(c),
            ('*', _) if emphasis.contains(&at) => {}
            ('_', _) if out.is_empty() || out.ends_with(' ') || next.is_none_or(|n| *n == ' ') => {}
            ('!', _) if next == Some(&'[') && links.contains(&(at + 1)) => {}
            ('[', _) if links.contains(&at) => {}
            (']', _) if links.contains(&at) => {
                at += chars
                    .iter()
                    .skip(at)
                    .position(|&c| c == ')')
                    .unwrap_or(chars.len());
            }
            _ => out.push(c),
        }
        at += 1;
    }
    out
}

/// What a character is to a code span.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Code {
    /// In no code span.
    Prose,
    /// A backtick that opens or closes one.
    Delimiter,
    /// The code itself.
    Body,
}

/// Which of `chars` are a code span's backticks and which its code: a run of
/// backticks opens one only where a run of the same length closes it. Returns
/// one entry for each character.
fn code_spans(chars: &[char]) -> Vec<Code> {
    let mut code = vec![Code::Prose; chars.len()];
    let run = |from: usize| chars.iter().skip(from).take_while(|&&c| c == '`').count();
    let mut at = 0;
    while at < chars.len() {
        let ticks = run(at);
        if ticks == 0 {
            at += 1;
            continue;
        }
        let mut end = at + ticks;
        while end < chars.len() && run(end) != ticks {
            end += run(end).max(1);
        }
        if end < chars.len() {
            for (index, kind) in code.iter_mut().enumerate().take(end + ticks).skip(at) {
                *kind = if index < at + ticks || index >= end {
                    Code::Delimiter
                } else {
                    Code::Body
                };
            }
            at = end;
        }
        at += ticks;
    }
    code
}

/// Where the `*`s of emphasis are in `chars`, outside the code `code` marks:
/// each run that opens before a word and the run of its length that closes it
/// after one, or one run that closes several nested ones at once. A glob such as `*.log` has no partner. Returns their places.
fn emphasis_marks(chars: &[char], code: &[Code]) -> std::collections::HashSet<usize> {
    let mut marks = std::collections::HashSet::new();
    let mut open: Vec<(usize, usize)> = Vec::new();
    let solid = |at: Option<usize>| {
        at.and_then(|at| chars.get(at))
            .is_some_and(|c| !c.is_whitespace())
    };
    let is_star = |at: usize| chars.get(at) == Some(&'*') && code.get(at) == Some(&Code::Prose);
    let mut at = 0;
    while at < chars.len() {
        let len = (at..chars.len()).take_while(|&i| is_star(i)).count();
        if len == 0 {
            at += 1;
            continue;
        }
        let closed = if solid(at.checked_sub(1)) {
            close_runs(&mut open, len)
        } else {
            Vec::new()
        };
        if !closed.is_empty() {
            marks.extend(closed.iter().flat_map(|&(start, len)| start..start + len));
            marks.extend(at..at + len);
        } else if solid(Some(at + len)) {
            open.push((at, len));
        }
        at += len;
    }
    marks
}

/// Takes from `open`, the runs of `*` not yet closed as place and length,
/// those a run of `len` closes: the latest of that length, dropping the ones
/// opened after it, else the latest ones whose lengths add up to it. Returns
/// the closed runs, none when the run closes nothing.
fn close_runs(open: &mut Vec<(usize, usize)>, len: usize) -> Vec<(usize, usize)> {
    if let Some(index) = open.iter().rposition(|&(_, opened)| opened == len) {
        return open.drain(index..).take(1).collect();
    }
    let mut sum = 0;
    let first = open.iter().rposition(|&(_, opened)| {
        sum += opened;
        sum >= len
    });
    match first {
        Some(index) if sum == len => open.split_off(index),
        _ => Vec::new(),
    }
}

/// Where the brackets of links are in `chars`, outside the code `code`
/// marks: each `[` and the `]` pairing it that a `(` follows. Returns their
/// places.
fn link_brackets(chars: &[char], code: &[Code]) -> std::collections::HashSet<usize> {
    let mut links = std::collections::HashSet::new();
    let mut open = Vec::new();
    for (at, (&c, &kind)) in chars.iter().zip(code).enumerate() {
        match c {
            '[' if kind == Code::Prose => open.push(at),
            ']' if kind == Code::Prose => {
                if let Some(start) = open.pop()
                    && chars.get(at + 1) == Some(&'(')
                {
                    links.extend([start, at]);
                }
            }
            _ => {}
        }
    }
    links
}

/// The tooltip and accessible name for focusing the chat tab called `title`.
pub(crate) fn focus_tab(title: &str) -> String {
    tr_with("ui-timeline-focus-tab", &[("title", title.into())])
}

/// The tooltip's first line on a path or picture that opens in a tab.
pub(crate) const OPEN_IN_TAB: Msg = msg("ui-timeline-open-in-tab");

/// The accessible name of the link that opens `path` in a tab.
pub(crate) fn open_file_in_tab(path: &str) -> String {
    tr_with("ui-timeline-open-file-in-tab", &[("path", path.into())])
}

/// What a Question left unanswered says in an answered-questions panel.
pub(crate) const NO_ANSWER: Msg = msg("ui-timeline-no-answer");
