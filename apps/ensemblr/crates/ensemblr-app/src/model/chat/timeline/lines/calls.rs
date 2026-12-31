//! A tool call in the ledger's words (`Preset::ensemblr`): the verb in
//! ink, the target in mono, an edit's +/− and its diff, a test run's
//! counts. Codex and Pi name their tools as Claude Code does
//! (`ensemblr-codex`, `ensemblr-pi`), so a call reads the same whichever
//! Harness made it; the lower-case names are the raw ones some still send.

use ensemblr_ui::commands::one_line;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_lang::{Arg, TARGET_MARKER, split_at_target};
use ensemblr_ui::timeline::read_pictures::file_name;
use ensemblr_ui::timeline::{
    CallInput, CallState, DiffLine, ImageShown, OUTPUT_HEAD, ReadImage, RichResult, ToolCall,
    ToolKind, cut, image_read,
};
use gpui::SharedString;
use serde_json::Value;

use super::{edits, test_runs};

pub(super) mod control;
mod worktree;
use crate::model::chat::timeline::window::{SUBAGENT_TOOLS, TODO_WRITE};
use crate::model::workspaces::Store;
use crate::strings::{tr, tr_with};

/// The most lines of an input [`input_text`] keeps.
const INPUT_LINES: usize = 12;

/// The most characters of a failed call's first output line that say why.
const REASON_CHARS: usize = 120;

/// Where a call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    /// It runs: no result yet, in the turn that runs.
    Running,
    /// It returned, after `ms` milliseconds.
    Done(i64),
    /// It failed or was refused, after `ms` milliseconds.
    Failed(i64),
    /// The user refused approval before the call ran.
    Refused,
    /// It never returned: its turn ended first.
    Stopped,
}

impl Status {
    /// The status of the call `entry`, whose result is among `followers`,
    /// while `running` is the turn that runs.
    pub(crate) fn of(
        entry: &TimelineEntry,
        followers: &[TimelineEntry],
        running: Option<u32>,
    ) -> Self {
        match result(followers) {
            Some((at, Output { is_error, .. })) if is_error => Self::Failed(at - entry.at),
            Some((at, _)) => Self::Done(at - entry.at),
            None if running == Some(entry.turn) => Self::Running,
            None => Self::Stopped,
        }
    }
}

/// A call's result, as its line opens to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Output<'a> {
    /// What it returned.
    pub(crate) text: &'a str,
    /// Whether it failed.
    pub(crate) is_error: bool,
    /// Whether the daemon cut it.
    pub(crate) truncated: bool,
}

/// The result among `followers`, and when it came.
pub(crate) fn result(followers: &[TimelineEntry]) -> Option<(i64, Output<'_>)> {
    followers.iter().find_map(|follower| match &follower.kind {
        EntryKind::ToolResult {
            output,
            is_error,
            truncated,
            ..
        } => Some((
            follower.at,
            Output {
                text: output,
                is_error: *is_error,
                truncated: *truncated,
            },
        )),
        _ => None,
    })
}

/// Whether `tool` runs a command.
pub(crate) fn is_shell(tool: &str) -> bool {
    matches!(
        tool,
        "Bash" | "bash" | "shell" | "exec_command" | "local_shell"
    )
}

/// Whether a call of `tool` shows as something else: a Subagent's launch
/// is its card, a `TodoWrite` its task list.
pub(crate) fn is_shown_elsewhere(tool: &str) -> bool {
    SUBAGENT_TOOLS.contains(&tool) || tool == TODO_WRITE
}

/// The line of a call of `tool` with `input` in `status`, its result
/// `output`, opened when `open`. Paths show under `root`, failed tests
/// give their count, and the view loads pictures from image reads on expansion.
pub(crate) fn call(
    (tool, input): (&str, &Value),
    status: Status,
    output: Option<Output<'_>>,
    open: bool,
    root: Option<&Path>,
) -> ToolCall {
    let said = base(tool, input, root);
    let tests = output
        .filter(|_| said.call.kind == ToolKind::Shell)
        .and_then(|output| test_runs::read(output.text));
    let (mut state, duration) = state(status, output);
    if let (CallState::Failed { reason }, Some(run)) = (&mut state, &tests)
        && run.failed > 0
    {
        *reason = Some(crate::strings::chat::timeline::tests_failed(run.failed).into());
    }
    let image = said
        .call
        .file
        .as_deref()
        .filter(|file| {
            image_read::is_image_read(tool, Some(file), output.map(|output| output.text))
        })
        .map(|file| ReadImage {
            name: file_name(&file.to_string_lossy()),
            shown: ImageShown::Loading,
            details_open: false,
        });
    let shown = output.filter(|_| open).map(|output| {
        let (head, cut) = cut(output.text, OUTPUT_HEAD);
        (SharedString::from(head.to_owned()), cut || output.truncated)
    });
    let line = ToolCall {
        counts: said.diff.as_deref().map(edits::counts),
        rich: tests
            .map(RichResult::Tests)
            .or_else(|| said.diff.map(RichResult::Diff)),
        output_cut: shown.as_ref().is_some_and(|(_, cut)| *cut),
        output_head: shown.map(|(head, _)| head),
        open,
        state,
        duration,
        image,
        ..said.call
    };
    control::refine(line, tool, input, output)
}

/// `line`, made of a call of `tool` with `input` and `output`, its merge or
/// discard sentence naming the Child worktree by the name `store` has for it.
/// Only the id the call gave is looked up, so what its result says, a
/// recovery ref that holds the id included, stays as it is.
pub(crate) fn name_worktree(
    line: ToolCall,
    (tool, input): (&str, &Value),
    output: Option<Output<'_>>,
    store: Option<&Store>,
) -> ToolCall {
    match control::operation(tool).and_then(|op| worktree::named_input(op, input, store)) {
        Some(named) => ToolCall {
            verb: control::refine(line.clone(), tool, &named, output).verb,
            ..line
        },
        None => line,
    }
}

/// A call's state and duration from its status and result.
fn state(status: Status, output: Option<Output<'_>>) -> (CallState, Option<Duration>) {
    let took = |ms: i64| Some(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
    match status {
        Status::Running => (CallState::Running, None),
        Status::Done(ms) => (CallState::Done, took(ms)),
        Status::Failed(ms) => (
            CallState::Failed {
                reason: output.and_then(|output| reason(output.text)),
            },
            took(ms),
        ),
        Status::Refused => (CallState::Refused, None),
        Status::Stopped => (CallState::Stopped, None),
    }
}

/// Why a call failed, in a line: the first its output says that names an
/// error, or else its first.
fn reason(output: &str) -> Option<SharedString> {
    let mut lines = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let error = output
        .lines()
        .map(str::trim)
        .find(|line| line.to_lowercase().starts_with("error"));
    let line = error.or_else(|| lines.next())?;
    if line.chars().count() <= REASON_CHARS {
        return Some(line.to_owned().into());
    }
    // Cut on a whole word, so the line never ends mid-word ("…usable: ca").
    let head: String = line.chars().take(REASON_CHARS).collect();
    let whole = head
        .rsplit_once(' ')
        .map_or(head.as_str(), |(words, _)| words);
    Some(format!("{}…", whole.trim_end()).into())
}

/// A call's words before its state is known.
pub(crate) struct Said {
    /// The line, running, with nothing of its result.
    pub(crate) call: ToolCall,
    /// What it edits, for an edit or a write.
    pub(crate) diff: Option<Vec<DiffLine>>,
}

/// What a call of `tool` with `input` says, paths shown under `root`.
pub(crate) fn said(tool: &str, input: &Value, root: Option<&Path>) -> Said {
    let said = base(tool, input, root);
    Said {
        call: control::refine(said.call, tool, input, None),
        diff: said.diff,
    }
}

/// Returns the raw detail and default line of `tool` from `input`, with paths
/// relative to `root`. Directory listings display their path as plain text.
fn base(tool: &str, input: &Value, root: Option<&Path>) -> Said {
    let (kind, verb, target) = words(tool, input);
    let (target, target_full, file, line) = match target {
        Target::Path { path, .. } if path.is_empty() => (None, None, None, None),
        Target::Path { path, range, first } => {
            let shown = shorten(&path, root);
            let file = (!matches!(tool, "LS" | "ls")).then(|| PathBuf::from(&path));
            let full = (shown != path || range.is_some()).then(|| path.clone().into());
            (
                Some(format!("{shown}{range}", range = range.unwrap_or_default())),
                full,
                file,
                first,
            )
        }
        Target::Text(text) => (Some(text).filter(|text| !text.is_empty()), None, None, None),
        Target::Command(command) if command.trim().is_empty() => (None, None, None, None),
        Target::Command(command) => (
            Some(one_line(&command)),
            Some(command.trim().to_owned().into()),
            None,
            None,
        ),
    };
    let diff = edits::diff(tool, input);
    let shown_input = match (&kind, &diff) {
        (_, Some(lines)) => CallInput::Diff(lines.clone()),
        (ToolKind::Shell, None) => CallInput::Command(command(input).into()),
        (ToolKind::Web, None) => CallInput::Url(target.clone().unwrap_or_default().into()),
        _ => CallInput::Json(pretty(input).into()),
    };
    let (verb, verb_after) = if target.is_none() && verb.contains(TARGET_MARKER) {
        (tool.to_owned(), None)
    } else {
        cut_line(&verb, target.is_some())
    };
    let mut call = ToolCall::new(kind, verb);
    call.verb_after = verb_after.map(Into::into);
    call.target = target.map(Into::into);
    call.target_full = target_full;
    call.input = shown_input;
    call.file = file;
    call.line = line;
    Said { call, diff }
}

/// A line's message cut around its target's place: the words before it and,
/// for a language that puts some there, the words after.
///
/// The words before keep their own spacing unless a single space separates
/// them from the target and nothing follows, which is how the line has
/// always been drawn ("Read", then the target). Without a target the marker
/// goes and what is left is the whole line; a message with no marker (a
/// tool's own name) is the verb as it stands. A known tool's line with no
/// target never gets here: [`said`] shows the tool's own name instead.
fn cut_line(line: &str, has_target: bool) -> (String, Option<String>) {
    match (has_target, split_at_target(line)) {
        (true, Some((before, after))) if after.is_empty() && before.ends_with(' ') => {
            (before.trim_end().to_owned(), None)
        }
        (true, Some((before, after))) => (before.to_owned(), Some(after.to_owned())),
        (true, None) => (line.to_owned(), None),
        (false, _) => (line.replace(TARGET_MARKER, "").trim().to_owned(), None),
    }
}

/// The `target` argument of a line's message: the marker that holds the
/// target's place, which [`split_at_target`] cuts the text at.
fn target_place() -> [(&'static str, Arg); 1] {
    [("target", TARGET_MARKER.into())]
}

/// What a call acted on.
enum Target {
    /// A file, and the lines it read.
    Path {
        path: String,
        range: Option<String>,
        first: Option<u32>,
    },
    /// A shell command, as written.
    Command(String),
    /// Anything else.
    Text(String),
}

/// A call's kind, verb and target.
/// The file a call of `tool` edits or writes, as it names it; read
/// without working out the edit.
pub(crate) fn edited_file(tool: &str, input: &Value) -> Option<PathBuf> {
    match known(tool, input) {
        (Some(ToolKind::Edit | ToolKind::Write), _, Target::Path { path, .. })
            if !path.is_empty() =>
        {
            Some(PathBuf::from(path))
        }
        _ => None,
    }
}

fn words(tool: &str, input: &Value) -> (ToolKind, String, Target) {
    let (kind, verb, target) = known(tool, input);
    if let Some(kind) = kind {
        return (kind, verb, target);
    }
    let (kind, verb, target) = other(tool, input);
    (kind, verb, Target::Text(target))
}

/// A known tool's kind, verb and target; no kind for a tool the ledger
/// has no words for. The verb is its whole line with the target's place
/// marked, ready for [`cut_line`].
fn known(tool: &str, input: &Value) -> (Option<ToolKind>, String, Target) {
    let field = |names: &[&str]| first_text(input, names);
    let path = || Target::Path {
        path: field(&["file_path", "path", "notebook_path"]),
        range: None,
        first: None,
    };
    match tool {
        "Read" | "read" | "NotebookRead" => {
            let (range, first) = lines_read(input);
            (
                Some(ToolKind::Read),
                tr_with("chat-timeline-tool-read", &target_place()),
                Target::Path {
                    path: field(&["file_path", "path", "notebook_path"]),
                    range,
                    first,
                },
            )
        }
        "Write" | "write" => (
            Some(ToolKind::Write),
            tr_with("chat-timeline-tool-write", &target_place()),
            path(),
        ),
        "Edit" | "MultiEdit" | "edit" | "NotebookEdit" => (
            Some(ToolKind::Edit),
            tr_with("chat-timeline-tool-edit", &target_place()),
            path(),
        ),
        "apply_patch" => (
            Some(ToolKind::Edit),
            tr_with("chat-timeline-tool-patch", &target_place()),
            Target::Path {
                path: patched_file(input),
                range: None,
                first: None,
            },
        ),
        tool if is_shell(tool) => (
            Some(ToolKind::Shell),
            tr_with("chat-timeline-tool-bash", &target_place()),
            Target::Command(command(input)),
        ),
        "Grep" | "grep" => (
            Some(ToolKind::Search),
            tr_with("chat-timeline-tool-grep", &target_place()),
            Target::Text(grep_target(&field(&["pattern"]), &field(&["path"]))),
        ),
        "Glob" | "glob" | "find" => (
            Some(ToolKind::Search),
            tr_with("chat-timeline-tool-glob", &target_place()),
            Target::Text(field(&["pattern"])),
        ),
        "LS" | "ls" => (
            Some(ToolKind::Read),
            tr_with("chat-timeline-tool-list", &target_place()),
            path(),
        ),
        "WebFetch" => (
            Some(ToolKind::Web),
            tr_with("chat-timeline-tool-fetch", &target_place()),
            Target::Text(field(&["url"])),
        ),
        "WebSearch" => (
            Some(ToolKind::Web),
            tr_with("chat-timeline-tool-search", &target_place()),
            Target::Text(field(&["query"])),
        ),
        "Task" | "Agent" => (
            Some(ToolKind::SubAgent),
            tr_with("chat-timeline-tool-subagent", &target_place()),
            Target::Text(field(&["description"])),
        ),
        "TodoWrite" => (
            Some(ToolKind::Tasks),
            tr("chat-timeline-tool-tasks").to_owned(),
            Target::Text(String::new()),
        ),
        _ => (None, String::new(), Target::Text(String::new())),
    }
}

/// What a tool the ledger has no words for says: an MCP tool its name and
/// its server, anything else its name and its first text argument.
fn other(tool: &str, input: &Value) -> (ToolKind, String, String) {
    if let Some(rest) = tool.strip_prefix("mcp__")
        && let Some((server, name)) = rest.split_once("__")
    {
        let kind = ToolKind::Mcp {
            server: server.to_owned().into(),
        };
        return (kind, name.to_owned(), server.to_owned());
    }
    let target = input
        .as_object()
        .and_then(|fields| fields.values().find_map(Value::as_str))
        .map(first_line)
        .unwrap_or_default()
        .to_owned();
    (ToolKind::Other, tool.to_owned(), target)
}

/// The first of `names` `input` has, as one line of text.
fn first_text(input: &Value, names: &[&str]) -> String {
    names
        .iter()
        .find_map(|name| input.get(*name))
        .map(|value| match value {
            Value::String(text) => first_line(text).to_owned(),
            Value::Array(parts) => parts
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
            other => other.to_string(),
        })
        .unwrap_or_default()
}

/// Returns the displayed range and first preview line from `input`'s
/// offset and limit. A limit alone starts at one. Oversized line numbers
/// saturate at the largest line the preview can address.
fn lines_read(input: &Value) -> (Option<String>, Option<u32>) {
    let number = |name: &str| input.get(name).and_then(Value::as_u64);
    let (offset, limit) = (number("offset"), number("limit"));
    if offset.is_none() && limit.is_none() {
        return (None, None);
    }
    let start = offset.unwrap_or(1).max(1);
    let range = match limit {
        Some(limit) => format!(":{start}–{}", start.saturating_add(limit.saturating_sub(1))),
        None => format!(":{start}–"),
    };
    let first = u32::try_from(start).unwrap_or(u32::MAX);
    (Some(range), Some(first))
}

/// `path` relative to `root` when it is inside it.
fn shorten(path: &str, root: Option<&Path>) -> String {
    root.and_then(|root| Path::new(path).strip_prefix(root).ok())
        .map(|relative| relative.display().to_string())
        .filter(|relative| !relative.is_empty())
        .unwrap_or_else(|| path.to_owned())
}

/// A search's pattern, and where it looked when it says.
fn grep_target(pattern: &str, path: &str) -> String {
    if path.is_empty() {
        pattern.to_owned()
    } else {
        crate::strings::chat::timeline::grep_in(pattern, path)
    }
}

/// The first file a patch touches.
fn patched_file(input: &Value) -> String {
    let patch = input
        .get("input")
        .or_else(|| input.get("patch"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    patch
        .lines()
        .find_map(|line| {
            line.split_once("File: ")
                .map(|(_, path)| path.trim().to_owned())
        })
        .unwrap_or_default()
}

/// A shell call's whole command.
fn command(input: &Value) -> String {
    match input.get("command").or_else(|| input.get("cmd")) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

/// `input` as pretty JSON.
fn pretty(input: &Value) -> String {
    serde_json::to_string_pretty(input).unwrap_or_default()
}

/// The shell and login choice a shell call makes, as one line of JSON, or
/// nothing when it makes none. Either decides which profile files run first.
fn shell_choice(input: &Value) -> Option<String> {
    let chosen: serde_json::Map<_, _> = ["login", "shell"]
        .into_iter()
        .filter_map(|name| Some((name.to_owned(), input.get(name)?.clone())))
        .collect();
    (!chosen.is_empty()).then(|| Value::Object(chosen).to_string())
}

/// What a permission request shows of its input: a shell's command whole, below
/// its [`shell_choice`], anything else as pretty JSON; at most [`INPUT_LINES`]
/// lines.
pub(crate) fn input_text(tool: &str, input: &Value) -> String {
    let text = if is_shell(tool) {
        shell_choice(input)
            .into_iter()
            .chain([command(input)])
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        pretty(input)
    };
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= INPUT_LINES {
        return text;
    }
    let kept = lines.get(..INPUT_LINES).unwrap_or_default().join("\n");
    crate::strings::chat::timeline::input_more_lines(&kept, lines.len() - INPUT_LINES)
}

/// The fields a line shows, read from input JSON still being written:
/// each known field's text of `text` as far as it got.
pub(crate) fn partial_input(text: &str) -> Value {
    const FIELDS: [&str; 6] = ["command", "file_path", "path", "pattern", "url", "query"];
    let fields = FIELDS
        .iter()
        .filter_map(|name| {
            let start = text.find(&format!("\"{name}\""))?;
            let rest = text.get(start + name.len() + 2..)?;
            let value = rest
                .trim_start()
                .strip_prefix(':')?
                .trim_start()
                .strip_prefix('"')?;
            let end = value
                .char_indices()
                .scan(false, |escaped, (at, c)| {
                    let ends = c == '"' && !*escaped;
                    *escaped = c == '\\' && !*escaped;
                    Some((at, ends))
                })
                .find_map(|(at, ends)| ends.then_some(at))
                .unwrap_or(value.len());
            let value = unescaped(value.get(..end)?);
            Some(((*name).to_owned(), Value::String(value)))
        })
        .collect();
    Value::Object(fields)
}

/// `raw`, the inside of a JSON string still being written, with its quotes,
/// backslashes and newlines unescaped left to right. Any other escape, and a
/// backslash the text ends on, stays as written.
fn unescaped(raw: &str) -> String {
    let mut chars = raw.chars();
    let mut out = String::with_capacity(raw.len());
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(escaped @ ('"' | '\\')) => out.push(escaped),
            Some('n') => out.push('\n'),
            other => {
                out.push('\\');
                out.extend(other);
            }
        }
    }
    out
}

/// `text`'s first line.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

#[cfg(test)]
mod tests;
