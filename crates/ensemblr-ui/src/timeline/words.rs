//! The timeline's own words: durations, counts, the work line's headline,
//! and an answer as plain text. Words that name a Harness come from the app.

use std::ops::Range;
use std::time::Duration;

use ::markdown::mdast::Node;
use ::markdown::{ParseOptions, to_mdast};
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

/// The tooltip of a running sub-agent's own Stop button.
pub const STOP_SUB_AGENT: Msg = msg("ui-timeline-stop-sub-agent");

/// The button that moves the command of a running call to the background.
pub const MOVE_TO_BACKGROUND: Msg = msg("ui-timeline-move-to-background");
/// [`MOVE_TO_BACKGROUND`]'s tooltip: what the press does.
pub const MOVE_TO_BACKGROUND_TIP: Msg = msg("ui-timeline-move-to-background-tip");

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
/// it gone, its words, lines and list items kept. Only what the Markdown
/// parser reads as formatting goes, so a `*` in prose or in inline code
/// stays.
#[must_use]
pub fn plain_text(markdown: &str) -> String {
    let marks = marks(markdown);
    let marked = |at: usize| marks.iter().any(|mark| mark.range.contains(&at));
    let lines = plain_lines(markdown, marked, |piece| {
        without_marks(markdown, &marks, &piece)
    });
    lines.trim().to_owned()
}

/// `markdown` as plain text for a preview, which may be cut short anywhere:
/// every character that could be a mark goes, paired or not, and a link
/// without its end loses its target.
pub(crate) fn preview_text(markdown: &str) -> String {
    let lines = plain_lines(
        markdown,
        |_| false,
        |piece| inline_plain(markdown.get(piece).unwrap_or_default()),
    );
    lines.trim().to_owned()
}

/// `markdown` as one preview line, for a sidebar row or a card: the words
/// of [`preview_text`], without list markers, its lines joined by spaces. A
/// link cut short by an earlier cut keeps its text and loses its target.
#[must_use]
pub fn preview_line(markdown: &str) -> String {
    preview_text(markdown)
        .lines()
        .map(|line| without_list_marker(line.trim()))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines of `markdown` without what formats a whole line: fences, rules,
/// heading and quote marks. A table row's cells are joined by tabs. `marked`
/// says whether a byte is part of a mark, so a pipe there ends no cell, and
/// `inline` reads each piece of a line outside a fence, given where it is.
fn plain_lines(
    markdown: &str,
    marked: impl Fn(usize) -> bool,
    inline: impl Fn(Range<usize>) -> String,
) -> String {
    let mut fenced = false;
    let mut lines: Vec<String> = Vec::new();
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if fenced {
            lines.push(line.to_owned());
        } else if !is_rule(line) {
            let start = offset(markdown, line);
            let pieces = block_pieces(line, |at| marked(start + at));
            let plain = pieces.into_iter().map(|piece| {
                let at = offset(markdown, piece);
                inline(at..at + piece.len())
            });
            lines.push(plain.collect::<Vec<_>>().join("\t"));
        }
    }
    lines.join("\n")
}

/// Where `part`, a slice of `text`, starts in it.
fn offset(text: &str, part: &str) -> usize {
    part.as_ptr().addr() - text.as_ptr().addr()
}

/// A part of a Markdown text that formats its words.
#[derive(Debug, PartialEq, Eq)]
struct Mark {
    /// Where it is, in bytes.
    range: Range<usize>,
    /// What plain text has in its place: nothing, or the words inside.
    shown: String,
}

/// The marks of the emphasis, links, pictures and inline code in `markdown`,
/// in order. None overlap. Text the parser refuses has none.
fn marks(markdown: &str) -> Vec<Mark> {
    let mut marks = Vec::new();
    let mut nodes: Vec<Node> = to_mdast(markdown, &ParseOptions::gfm())
        .into_iter()
        .collect();
    while let Some(mut node) = nodes.pop() {
        let children = node.children_mut().map(std::mem::take).unwrap_or_default();
        if let Some(range) = range_of(&node) {
            match node {
                Node::Emphasis(_) | Node::Strong(_) | Node::Link(_) | Node::LinkReference(_) => {
                    let inside = children.first().and_then(range_of);
                    let end = children.last().and_then(range_of);
                    let start = inside.map_or(range.end, |first| first.start);
                    let end = end.map_or(range.end, |last| last.end);
                    marks.extend([range.start..start, end..range.end].map(|range| Mark {
                        range,
                        shown: String::new(),
                    }));
                }
                Node::Image(image) => marks.push(Mark {
                    range,
                    shown: image.alt,
                }),
                Node::ImageReference(image) => marks.push(Mark {
                    range,
                    shown: image.alt,
                }),
                Node::InlineCode(code) => marks.push(Mark {
                    range,
                    shown: code.value,
                }),
                _ => {}
            }
        }
        nodes.extend(children);
    }
    marks.retain(|mark| !mark.range.is_empty());
    marks.sort_by_key(|mark| mark.range.start);
    marks
}

/// Where `node` is in its text, in bytes, when the parser says.
fn range_of(node: &Node) -> Option<Range<usize>> {
    let position = node.position()?;
    Some(position.start.offset..position.end.offset)
}

/// The words of `markdown` in `piece` without its `marks`, which are in
/// order. A mark that starts before `piece` shows its words there, not here.
fn without_marks(markdown: &str, marks: &[Mark], piece: &Range<usize>) -> String {
    let mut out = String::with_capacity(piece.len());
    let mut at = piece.start;
    let within = marks
        .iter()
        .skip_while(|mark| mark.range.end <= piece.start)
        .take_while(|mark| mark.range.start < piece.end);
    for mark in within {
        out.push_str(markdown.get(at..mark.range.start).unwrap_or_default());
        if mark.range.start >= piece.start {
            out.push_str(&mark.shown);
        }
        at = mark.range.end;
    }
    out.push_str(markdown.get(at..piece.end).unwrap_or_default());
    out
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

/// The pieces of `line` that hold its words, without a heading's hashes or a
/// quote's marker: one, or a table row's cells. A pipe where `marked` is part
/// of a cell.
fn block_pieces(line: &str, marked: impl Fn(usize) -> bool) -> Vec<&str> {
    let trimmed = line.trim_start();
    if let Some(heading) = trimmed.strip_prefix('#') {
        return vec![heading.trim_start_matches('#').trim()];
    }
    if let Some(quote) = trimmed.strip_prefix('>') {
        return vec![quote.trim_start()];
    }
    if !trimmed.starts_with('|') {
        return vec![line];
    }
    let row = trimmed.trim_matches('|');
    let start = offset(line, row);
    let mut cells = Vec::new();
    let mut from = 0;
    let pipes = row.match_indices('|').map(|(at, _)| at);
    for pipe in pipes.filter(|at| !marked(start + at)) {
        cells.push(row.get(from..pipe).unwrap_or_default().trim());
        from = pipe + 1;
    }
    cells.push(row.get(from..).unwrap_or_default().trim());
    cells
}

/// `text`, which may be cut short, without any character that marks emphasis,
/// inline code or a link, and without a link's target.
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
