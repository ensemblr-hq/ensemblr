//! A tool call (the design note's ledger): one 28 px line, the tool's icon,
//! the verb in ink, what it acted on in mono, and at the right edge the
//! duration in tabular figures; a mark only where the call failed or still
//! runs. Expanded, the call's input (the command, a compact −/+ for an edit,
//! pretty JSON otherwise) and the first 2 KB of its output, on the sunken
//! step under the line. A call shown elsewhere draws nothing: a Subagent's
//! launch is its card, a `TodoWrite` its task list.

use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    StyleRefinement, Styled, div, px, rgb, transparent_black,
};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};
use serde_json::Value;

use super::frame::{self, INDENT, SMALL};
use super::menu;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;

/// The most of a tool's output an expanded call shows (2 KiB).
const OUTPUT_SHOWN: usize = 2 * 1024;
/// The most lines of an input or of an edit's side shown.
const INPUT_LINES: usize = 12;
/// The parts of a row an expanded call's input and output are, in the
/// timeline's text cache.
const INPUT_PART: u32 = 1;
const OUTPUT_PART: u32 = 2;

/// Where a tool call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    /// It runs: no result yet, in the turn that runs.
    Running,
    /// It returned, after `ms` milliseconds.
    Done(i64),
    /// It failed or was refused, after `ms` milliseconds.
    Failed(i64),
    /// It never returned: its turn ended first.
    Stopped,
}

impl Status {
    /// The status of the call `entry`, whose result is among `followers`,
    /// while `running` is the turn that runs.
    pub(super) fn of(
        entry: &TimelineEntry,
        followers: &[TimelineEntry],
        running: Option<u32>,
    ) -> Self {
        let result = followers.iter().find_map(|follower| match &follower.kind {
            EntryKind::ToolResult { is_error, .. } => Some((follower.at, *is_error)),
            _ => None,
        });
        match result {
            Some((at, false)) => Self::Done(at - entry.at),
            Some((at, true)) => Self::Failed(at - entry.at),
            None if running == Some(entry.turn) => Self::Running,
            None => Self::Stopped,
        }
    }
}

/// Whether `tool` runs a command, which its line shows.
pub(super) fn is_shell(tool: &str) -> bool {
    matches!(
        tool,
        "Bash" | "bash" | "shell" | "exec_command" | "local_shell"
    )
}

/// Whether a call of `tool` shows as something else: a Subagent's launch
/// is its card, a `TodoWrite` its task list (the daemon's normalizer makes
/// both entries).
pub(super) fn is_shown_elsewhere(tool: &str) -> bool {
    matches!(tool, "Task" | "Agent" | "TodoWrite")
}

/// The row of a tool call.
pub(super) fn call(
    entry: &EntryRow,
    (tool, input): (&str, &Value),
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let seq = entry.entry.seq;
    let read = timeline.read(cx);
    let status = Status::of(&entry.entry, &entry.followers, frame::running_turn(read));
    let open = read.is_expanded(seq);
    let line = ledger_line(("tool", seq.0), tool, input, status, Some(open), cx);
    let line = frame::toggles(line, timeline, seq, cx);
    if !open {
        return line.into_any_element();
    }
    let output = entry
        .followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::ToolResult {
                output, truncated, ..
            } => Some((output.as_str(), *truncated)),
            _ => None,
        });
    v_flex()
        .w_full()
        .child(line)
        .child(detail(seq, tool, input, output, timeline, cx))
        .into_any_element()
}

/// One ledger line for a call of `tool` with `input`: also a Subagent's
/// steps and the live row's running input. `open` is whether it shows its
/// detail, for a line that opens.
pub(super) fn ledger_line(
    id: impl Into<gpui::ElementId>,
    tool: &str,
    input: &Value,
    status: Status,
    open: Option<bool>,
    cx: &App,
) -> gpui::Stateful<Div> {
    let (verb, target) = describe(tool, input);
    // A path's end names the file; a command's start says what it does.
    let path = matches!(verb.as_str(), "Read" | "Write" | "Edit" | "List");
    let end = h_flex()
        .flex_none()
        .gap_2()
        .map(|end| match status {
            Status::Running => end.child(frame::working(cx)),
            Status::Done(ms) => end.child(duration(ms, cx)),
            Status::Failed(ms) => end.child(frame::failed_mark(cx)).child(duration(ms, cx)),
            Status::Stopped => end.child(frame::figure(words::STOPPED, cx)),
        })
        .when_some(open, |end, open| end.child(frame::chevron(open, cx)));
    frame::line(id, cx)
        .child(frame::icon(ensemblr_ui::parts::tool_icon(tool), cx))
        .child(frame::strong(verb, cx))
        .child(
            frame::mono(target, cx)
                .flex_1()
                .when(path, Styled::text_ellipsis_start),
        )
        .child(end)
}

/// A duration, right-aligned in its slot so a run of calls ends on one
/// edge.
fn duration(ms: i64, cx: &App) -> Div {
    frame::figure(words::duration(ms), cx)
        .min_w(px(36.))
        .text_right()
}

/// What an expanded call shows under its line.
fn detail(
    seq: TimelineSeq,
    tool: &str,
    input: &Value,
    output: Option<(&str, bool)>,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let input_part = if let Some(edit) = edit(tool, input) {
        diff(&edit, cx)
    } else {
        let text = input_text(tool, input);
        selectable(seq, INPUT_PART, &text, timeline, cx)
    };
    let output_part = output.map(|(output, truncated)| {
        let (shown, cut) = cut(output, OUTPUT_SHOWN);
        let note = if truncated {
            Some(words::TRUNCATED)
        } else if cut {
            Some(words::SHOWN_FIRST)
        } else {
            None
        };
        (selectable(seq, OUTPUT_PART, shown, timeline, cx), note)
    });
    let label = |text: &'static str, cx: &App| {
        div()
            .text_size(px(SMALL))
            .text_color(cx.theme().muted_foreground)
            .child(text)
    };
    let theme = cx.theme();
    v_flex()
        .ml(px(INDENT))
        .mt_0p5()
        .mb_1p5()
        .px_2p5()
        .py_2()
        .gap_2()
        .rounded_lg()
        .bg(theme.muted)
        .child(label(words::INPUT, cx))
        .child(input_part)
        .when_some(output_part, |detail, (output, note)| {
            detail
                .child(label(words::OUTPUT, cx))
                .child(output)
                .when_some(note, |detail, note| detail.child(label(note, cx)))
        })
        .into_any_element()
}

/// `text` in mono, selectable, as a code block drawn on the detail's own
/// surface.
fn selectable(
    seq: TimelineSeq,
    part: u32,
    text: &str,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> AnyElement {
    let state = timeline.update(cx, |timeline, cx| {
        timeline.text(seq, part, &ensemblr_ui::markdown::verbatim(text), cx)
    });
    let block = StyleRefinement::default()
        .p_0()
        .bg(transparent_black())
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(SMALL))
        .text_color(cx.theme().foreground);
    let body = div()
        .id(("tool-text", seq.0 * 4 + u64::from(part)))
        .text_size(px(SMALL))
        .line_height(px(17.))
        .child(
            TextView::new(&state)
                .selectable(true)
                .style(TextViewStyle::default().code_block(block)),
        );
    menu::with_menu(body, state, None, None).into_any_element()
}

/// An edit's two sides: the lines taken out and the lines put in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Edit {
    removed: Vec<String>,
    added: Vec<String>,
}

/// The −/+ an edit or a write shows, from its input; `None` for any other
/// call. Each side keeps its first lines, the count of the rest said after.
pub(super) fn edit(tool: &str, input: &Value) -> Option<Edit> {
    let lines = |text: &str| {
        let all: Vec<&str> = text.lines().collect();
        let mut kept: Vec<String> = all
            .iter()
            .take(INPUT_LINES)
            .map(|line| (*line).to_owned())
            .collect();
        if all.len() > INPUT_LINES {
            kept.push(format!("… {} more", all.len() - INPUT_LINES));
        }
        kept
    };
    let field = |name: &str| input.get(name).and_then(Value::as_str);
    match tool {
        "Edit" | "edit" => Some(Edit {
            removed: lines(field("old_string").or_else(|| field("oldText"))?),
            added: lines(
                field("new_string")
                    .or_else(|| field("newText"))
                    .unwrap_or_default(),
            ),
        }),
        "Write" | "write" => Some(Edit {
            removed: Vec::new(),
            added: lines(field("content")?),
        }),
        _ => None,
    }
}

/// An edit's lines, each with its sign, on the design language's diff
/// tints (phase 10 draws the full diff).
fn diff(edit: &Edit, cx: &App) -> AnyElement {
    let colors = DiffColors::of(cx);
    let line = |sign: &'static str, text: &str, sign_color: Hsla, background: Hsla| {
        h_flex()
            .gap_2()
            .px_1p5()
            .bg(background)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(SMALL))
            .line_height(px(18.))
            .child(div().flex_none().text_color(sign_color).child(sign))
            .child(div().min_w_0().truncate().child(text.to_owned()))
    };
    v_flex()
        .children(
            edit.removed
                .iter()
                .map(|text| line("−", text, colors.removed, colors.removed_line)),
        )
        .children(
            edit.added
                .iter()
                .map(|text| line("+", text, colors.added, colors.added_line)),
        )
        .into_any_element()
}

/// The design language's diff colours (§2.4), for the compact −/+.
struct DiffColors {
    added: Hsla,
    added_line: Hsla,
    removed: Hsla,
    removed_line: Hsla,
}

impl DiffColors {
    fn of(cx: &App) -> Self {
        let hex = |value: u32| -> Hsla { rgb(value).into() };
        if cx.theme().is_dark() {
            Self {
                added: hex(0x006c_cf87),
                added_line: hex(0x0028_372b),
                removed: hex(0x00ff_8c92),
                removed_line: hex(0x003f_2c2c),
            }
        } else {
            Self {
                added: hex(0x001c_6e37),
                added_line: hex(0x00e6_eee7),
                removed: hex(0x00b0_212e),
                removed_line: hex(0x00f4_e6e6),
            }
        }
    }
}

/// What a tool call says on its line: a verb and what it acted on.
pub(super) fn describe(tool: &str, input: &Value) -> (String, String) {
    let field = |names: &[&str]| {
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
    };
    let path = || field(&["file_path", "path", "notebook_path"]);
    let (verb, target) = match tool {
        "Read" | "read" | "NotebookRead" => ("Read", path()),
        "Write" | "write" => ("Write", path()),
        "Edit" | "MultiEdit" | "edit" | "NotebookEdit" => ("Edit", path()),
        "Bash" => ("Bash", field(&["command"])),
        "bash" | "shell" | "exec_command" | "local_shell" => ("Run", field(&["command", "cmd"])),
        "Grep" | "grep" => ("Grep", grep_target(&field(&["pattern"]), &path())),
        "Glob" | "glob" | "find" => ("Glob", field(&["pattern"])),
        "LS" | "ls" => ("List", path()),
        "WebFetch" => ("Fetch", field(&["url"])),
        "WebSearch" => ("Search", field(&["query"])),
        "apply_patch" => ("Patch", patched_file(input)),
        tool => return other(tool, input),
    };
    (verb.to_owned(), target)
}

/// A search's pattern, and where it looked when it says.
fn grep_target(pattern: &str, path: &str) -> String {
    if path.is_empty() {
        pattern.to_owned()
    } else {
        format!("{pattern} in {path}")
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

/// A tool the ledger has no words for: an MCP tool by its name and server,
/// anything else by its name and its first text argument.
fn other(tool: &str, input: &Value) -> (String, String) {
    if let Some(rest) = tool.strip_prefix("mcp__")
        && let Some((server, name)) = rest.split_once("__")
    {
        return (name.to_owned(), server.to_owned());
    }
    let target = input
        .as_object()
        .and_then(|fields| fields.values().find_map(Value::as_str))
        .map(first_line)
        .unwrap_or_default()
        .to_owned();
    (tool.to_owned(), target)
}

/// What an expanded call or a permission request shows of its input: a
/// shell's command whole, anything else as pretty JSON; at most
/// [`INPUT_LINES`] lines.
pub(crate) fn input_text(tool: &str, input: &Value) -> String {
    let command = is_shell(tool)
        .then(|| input.get("command").and_then(Value::as_str))
        .flatten();
    let text = command.map_or_else(
        || serde_json::to_string_pretty(input).unwrap_or_default(),
        str::to_owned,
    );
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= INPUT_LINES {
        return text;
    }
    let kept = lines.get(..INPUT_LINES).unwrap_or_default().join("\n");
    format!("{kept}\n… {} more lines", lines.len() - INPUT_LINES)
}

/// `text`'s first line.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// At most `max` bytes of `text`, cut on a character boundary, and whether
/// it was cut.
pub(super) fn cut(text: &str, max: usize) -> (&str, bool) {
    if text.len() <= max {
        return (text, false);
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text.get(..end).unwrap_or_default(), true)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
    use serde_json::json;

    use super::{Status, cut, describe, edit, is_shown_elsewhere};

    fn entry(seq: u64, turn: u32, at: i64, kind: EntryKind) -> TimelineEntry {
        TimelineEntry {
            seq: TimelineSeq(seq),
            turn,
            at,
            parent_call: None,
            kind,
        }
    }

    #[test]
    fn a_call_reads_as_its_verb_and_what_it_acted_on() {
        let says = |tool: &str, input: serde_json::Value| describe(tool, &input);
        assert_eq!(
            says("Read", json!({"file_path": "src/lib.rs"})),
            ("Read".to_owned(), "src/lib.rs".to_owned())
        );
        assert_eq!(
            says("Bash", json!({"command": "cargo test\necho done"})),
            ("Bash".to_owned(), "cargo test".to_owned())
        );
        assert_eq!(
            says("shell", json!({"command": ["git", "status"]})),
            ("Run".to_owned(), "git status".to_owned())
        );
        assert_eq!(
            says("Grep", json!({"pattern": "TRAFFIC", "path": "crates/"})),
            ("Grep".to_owned(), "TRAFFIC in crates/".to_owned())
        );
        assert_eq!(
            says("mcp__linear__create_issue", json!({"title": "x"})),
            ("create_issue".to_owned(), "linear".to_owned())
        );
        assert_eq!(
            says("Frobnicate", json!({"level": 3, "what": "the thing"})),
            ("Frobnicate".to_owned(), "the thing".to_owned())
        );
        assert!(is_shown_elsewhere("Task") && is_shown_elsewhere("TodoWrite"));
        assert!(!is_shown_elsewhere("Bash"));
    }

    #[test]
    fn a_call_is_done_failed_running_or_stopped_by_its_result_and_turn() {
        let call = entry(
            5,
            2,
            1_000,
            EntryKind::ToolCall {
                call: "c".to_owned(),
                tool: "Bash".to_owned(),
                input: json!({}),
            },
        );
        let result = |is_error| {
            entry(
                6,
                2,
                15_200,
                EntryKind::ToolResult {
                    call: "c".to_owned(),
                    output: String::new(),
                    is_error,
                    truncated: false,
                },
            )
        };
        assert_eq!(
            Status::of(&call, &[result(false)], None),
            Status::Done(14_200)
        );
        assert_eq!(
            Status::of(&call, &[result(true)], Some(2)),
            Status::Failed(14_200)
        );
        assert_eq!(Status::of(&call, &[], Some(2)), Status::Running);
        assert_eq!(Status::of(&call, &[], Some(3)), Status::Stopped);
        assert_eq!(Status::of(&call, &[], None), Status::Stopped);
    }

    #[test]
    fn an_edit_shows_its_two_sides_and_a_long_side_says_how_much_more() {
        let long = (1..=15)
            .map(|n| format!("line {n}"))
            .collect::<Vec<_>>()
            .join("\n");
        let shown = edit("Edit", &json!({"old_string": "a", "new_string": long})).unwrap();
        assert_eq!(shown.removed, ["a"]);
        assert_eq!(shown.added.len(), 13);
        assert_eq!(shown.added.last().unwrap(), "… 3 more");
        assert_eq!(edit("Bash", &json!({"command": "ls"})), None);
    }

    #[test]
    fn output_is_cut_on_a_character_boundary() {
        assert_eq!(cut("abc", 8), ("abc", false));
        assert_eq!(cut("aé", 2), ("a", true));
    }
}
