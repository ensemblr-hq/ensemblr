//! How a tool call reads in Concierge's timeline (`docs/timeline.md`,
//! the plain preset): one sentence in the past tense once it is done and
//! the present while it runs, "Read march.pdf", "Searched Gmail for
//! invoices", "Created totals.csv", with files named from the Task's
//! Folders. The raw input waits behind Details, pretty.

use std::path::{Path, PathBuf};

use ensemblr_lang::{TARGET_MARKER, split_at_target};
use ensemblr_ui::timeline::{CallInput, DiffLine, DiffSide, ToolKind, shell_words, unified_lines};
use serde_json::Value;

use crate::model::timeline::{ToolCall, is_subagent_tool};
use crate::words::{tr, tr_with};

/// What a call's line says, and what it opens to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Words {
    /// The kind of tool.
    pub(crate) kind: ToolKind,
    /// The words before the target, in the tense of the call's state. With
    /// a target they carry their own spacing ("Read "); without one they
    /// are the whole line.
    pub(crate) verb: String,
    /// The words after the target, for a language that puts some there.
    pub(crate) verb_after: String,
    /// What it acted on.
    pub(crate) target: Option<String>,
    /// The tooltip over the line: a path in full, a command's description.
    pub(crate) full: Option<String>,
    /// Its input, as Details shows it.
    pub(crate) input: CallInput,
    /// The file it read, wrote or edited.
    pub(crate) file: Option<PathBuf>,
}

/// A line's message cut around its target's place: the words before and the
/// words after. Without a target the marker goes and what is left is the
/// whole line; a message that lost its marker keeps its words before the
/// target, a space apart.
fn cut_line(line: &str, has_target: bool) -> (String, String) {
    match (has_target, split_at_target(line)) {
        (true, Some((before, after))) => (before.to_owned(), after.to_owned()),
        (true, None) => (format!("{line} "), String::new()),
        (false, _) => (
            line.replace(TARGET_MARKER, "").trim().to_owned(),
            String::new(),
        ),
    }
}

/// The `target` argument of a line's message: the marker that holds the
/// target's place, which [`split_at_target`] cuts the text at.
fn target() -> [(&'static str, ensemblr_lang::Arg); 1] {
    [("target", TARGET_MARKER.into())]
}

/// The most lines of a write's content Details shows.
const WRITE_LINES: usize = 12;

/// `call`'s words, `running` while it has no result, with files named from
/// `folders`.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per tool the plain preset has words for"
)]
pub(crate) fn words(call: &ToolCall, running: bool, folders: &[PathBuf]) -> Words {
    let input: Value = serde_json::from_str(&call.input).unwrap_or(Value::Null);
    let field = |name: &str| input.get(name).and_then(Value::as_str).map(str::to_owned);
    let tense = |now: &str, then: &str| if running { now } else { then }.to_owned();
    let file = field("file_path")
        .or_else(|| field("notebook_path"))
        .map(PathBuf::from);
    let named = file.as_deref().map(|path| folder_name(path, folders));
    let full = file.as_ref().map(|path| path.display().to_string());
    let json = CallInput::Json(pretty(&call.input).into());
    let (kind, verb, target, input_shown) = match call.tool.as_str() {
        "Read" => (
            ToolKind::Read,
            tense(
                &tr_with("tools-reading", &target()),
                &tr_with("tools-read", &target()),
            ),
            named,
            json,
        ),
        "Write" => (
            ToolKind::Write,
            tense(
                &tr_with("tools-creating", &target()),
                &tr_with("tools-created", &target()),
            ),
            named,
            written(field("content").as_deref()),
        ),
        "Edit" | "MultiEdit" | "NotebookEdit" => (
            ToolKind::Edit,
            tense(
                &tr_with("tools-changing", &target()),
                &tr_with("tools-changed", &target()),
            ),
            named,
            edited(&input),
        ),
        "Bash" | "BashOutput" | "KillShell" => shell(&input, running),
        "Glob" => (
            ToolKind::Search,
            tense(
                &tr_with("tools-looking-for", &target()),
                &tr_with("tools-looked-for", &target()),
            ),
            field("pattern"),
            json,
        ),
        "Grep" => (
            ToolKind::Search,
            tense(
                &tr_with("tools-searching-for", &target()),
                &tr_with("tools-searched-for", &target()),
            ),
            field("pattern").map(|pattern| tr_with("tools-quoted", &[("text", pattern.into())])),
            json,
        ),
        "WebSearch" => (
            ToolKind::Web,
            tense(
                &tr_with("tools-searching-web-for", &target()),
                &tr_with("tools-searched-web-for", &target()),
            ),
            field("query"),
            CallInput::Url(field("query").unwrap_or_default().into()),
        ),
        "WebFetch" => (
            ToolKind::Web,
            tense(
                &tr_with("tools-reading", &target()),
                &tr_with("tools-read", &target()),
            ),
            field("url").map(|url| host_and_path(&url)),
            CallInput::Url(field("url").unwrap_or_default().into()),
        ),
        "TodoWrite" => (
            ToolKind::Tasks,
            tense(
                tr("tools-verb-updating-task-list"),
                tr("tools-verb-updated-task-list"),
            ),
            None,
            json,
        ),
        "Skill" => (
            ToolKind::Other,
            tense(
                &tr_with("tools-using-skill", &target()),
                &tr_with("tools-used-skill", &target()),
            ),
            field("skill").or_else(|| field("command")),
            json,
        ),
        tool if is_subagent_tool(tool) => (
            ToolKind::SubAgent,
            tense(
                &tr_with("tools-asking-helper", &target()),
                &tr_with("tools-asked-helper", &target()),
            ),
            field("description"),
            json,
        ),
        tool => other_tool(tool, call, &input, running, json),
    };
    // A command's tooltip is the command in full, its secrets masked.
    let full = match &input_shown {
        CallInput::Command(command) if !command.trim().is_empty() => Some(command.to_string()),
        _ => full.or_else(|| field("description")),
    };
    let (verb, verb_after) = cut_line(&verb, target.is_some());
    Words {
        kind,
        verb,
        verb_after,
        target,
        full,
        input: input_shown,
        file,
    }
}

/// A call of a tool the table above doesn't name: an MCP tool, in the words
/// of its server, or any other by its own name.
fn other_tool(
    tool: &str,
    call: &ToolCall,
    input: &Value,
    running: bool,
    json: CallInput,
) -> (ToolKind, String, Option<String>, CallInput) {
    match mcp(tool) {
        Some((server, name)) => {
            if let Some((verb, target)) = agents_words(&server, &name, input, running) {
                return (ToolKind::SubAgent, verb, target, json);
            }
            let (verb, target) = mcp_words(&server, &name, input, running);
            (
                ToolKind::Mcp {
                    server: server_name(&server).into(),
                },
                verb,
                target,
                json,
            )
        }
        None => (
            ToolKind::Other,
            format!("{} {TARGET_MARKER}", call.tool),
            Some(call.summary()),
            json,
        ),
    }
}

/// The name of the server whose tools start and steer agents on any Harness
/// (ADR 0325). Pi writes it with an underscore.
const AGENTS_SERVER: &str = "concierge-agents";

/// A call of the tool `name` of `server` in words, when it is one of
/// Concierge's that start and steer agents: the line's words, `running` while
/// it has no result, and what stands in the target's place, from `input`.
fn agents_words(
    server: &str,
    name: &str,
    input: &Value,
    running: bool,
) -> Option<(String, Option<String>)> {
    if server.replace('_', "-") != AGENTS_SERVER {
        return None;
    }
    let asked = match name {
        "start_agent" => "description",
        "send_to_agent" => "message",
        _ => return steered(name, running).map(|words| (words.to_owned(), None)),
    };
    let words = if running {
        tr_with("tools-asking-helper", &target())
    } else {
        tr_with("tools-asked-helper", &target())
    };
    let work = input.get(asked).and_then(Value::as_str);
    let line = work.and_then(|work| work.lines().map(str::trim).find(|line| !line.is_empty()));
    Some((words, Some(line.unwrap_or_default().to_owned())))
}

/// A call of `name`, one of the tools that wait for, stop or list agents, in
/// words: `running` while it has no result.
fn steered(name: &str, running: bool) -> Option<&'static str> {
    Some(match (name, running) {
        ("wait_for_agents", true) => tr("tools-waiting-for-subagents"),
        ("wait_for_agents", false) => tr("tools-waited-for-subagents"),
        ("stop_agent", true) => tr("tools-stopping-subagent"),
        ("stop_agent", false) => tr("tools-stopped-subagent"),
        ("list_harnesses", true) => tr("tools-listing-agents"),
        ("list_harnesses", false) => tr("tools-listed-agents"),
        _ => return None,
    })
}

/// A shell call's kind, verb, target and Details: what it ran, in a few
/// words, or the Harness's description of it; never a secret, not even
/// behind Details.
fn shell(input: &Value, running: bool) -> (ToolKind, String, Option<String>, CallInput) {
    let field = |name: &str| input.get(name).and_then(Value::as_str);
    let command = shell_words::mask(field("command").unwrap_or_default());
    let (verb, target) = shell_words::line(&command, field("description"), running);
    (
        ToolKind::Shell,
        verb,
        target,
        CallInput::Command(command.into()),
    )
}

/// What a call of `tool` is doing, in words, for the working row: "Running
/// a command", "Reading a file", "Using Gmail".
pub(crate) fn under_way(tool: &str) -> String {
    let words = match tool {
        "Bash" | "BashOutput" | "KillShell" => tr("tools-under-way-command"),
        "Read" => tr("tools-under-way-read"),
        "Write" => tr("tools-under-way-write"),
        "Edit" | "MultiEdit" | "NotebookEdit" => tr("tools-under-way-edit"),
        "Glob" | "Grep" => tr("tools-under-way-search-files"),
        "WebSearch" => tr("tools-under-way-search-web"),
        "WebFetch" => tr("tools-under-way-fetch"),
        "TodoWrite" => tr("tools-under-way-task-list"),
        tool => {
            return match mcp(tool) {
                Some((server, name)) if server.replace('_', "-") == AGENTS_SERVER => {
                    steered(&name, true)
                        .unwrap_or(tr("tools-under-way-subagent"))
                        .to_owned()
                }
                Some((server, _)) => tr_with(
                    "tools-under-way-server",
                    &[("server", server_name(&server).into())],
                ),
                None => tr_with("tools-under-way-tool", &[("tool", tool.into())]),
            };
        }
    };
    words.to_owned()
}

/// `path` named from the Task's Folders: relative to the Folder it is in,
/// or its file name when it is in none.
pub(crate) fn folder_name(path: &Path, folders: &[PathBuf]) -> String {
    folders
        .iter()
        .filter_map(|folder| path.strip_prefix(folder).ok())
        .filter(|inside| !inside.as_os_str().is_empty())
        .min_by_key(|inside| inside.components().count())
        .map_or_else(
            || ensemblr_ui::parts::file_name(path),
            |inside| inside.display().to_string(),
        )
}

/// An MCP tool's server and name: Claude Code names it
/// `mcp__<server>__<tool>`.
fn mcp(tool: &str) -> Option<(String, String)> {
    let (server, name) = tool.strip_prefix("mcp__")?.split_once("__")?;
    Some((server.to_owned(), name.to_owned()))
}

/// An MCP call in words: a search with a query is "Searched Gmail for
/// invoices"; anything else is "Used GitHub: create issue".
///
/// `server` and `name` are the tool's, `input` what it was called with, and
/// `running` whether it has no result yet. Returns the line's words and what
/// stands in the target's place.
fn mcp_words(server: &str, name: &str, input: &Value, running: bool) -> (String, Option<String>) {
    let server = server_name(server);
    let query = ["query", "q", "search", "text"]
        .iter()
        .find_map(|field| input.get(field).and_then(Value::as_str));
    let searches = name.starts_with("search") || name.starts_with("find");
    let arguments = [("server", server.as_str().into()), target()[0].clone()];
    match query.filter(|_| searches) {
        Some(query) => (
            if running {
                tr_with("tools-mcp-searching", &arguments)
            } else {
                tr_with("tools-mcp-searched", &arguments)
            },
            Some(query.to_owned()),
        ),
        None => (
            if running {
                tr_with("tools-mcp-using", &arguments)
            } else {
                tr_with("tools-mcp-used", &arguments)
            },
            Some(name.replace(['_', '-'], " ")),
        ),
    }
}

/// An MCP server's name as a person reads it.
fn server_name(server: &str) -> String {
    match server.to_ascii_lowercase().as_str() {
        "github" => "GitHub".to_owned(),
        "gmail" => "Gmail".to_owned(),
        "gdrive" | "google_drive" | "google-drive" => "Google Drive".to_owned(),
        "gcal" | "google_calendar" | "google-calendar" => "Google Calendar".to_owned(),
        _ => {
            let words = server.replace(['_', '-'], " ");
            let mut chars = words.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        }
    }
}

/// A URL's host and path, without its scheme.
fn host_and_path(url: &str) -> String {
    let bare = url.split_once("://").map_or(url, |(_, rest)| rest);
    bare.trim_end_matches('/').to_owned()
}

/// `input` as pretty JSON, or as it is when it isn't JSON.
pub(crate) fn pretty(input: &str) -> String {
    serde_json::from_str::<Value>(input)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| input.to_owned())
}

/// A write's content as added lines.
fn written(content: Option<&str>) -> CallInput {
    let Some(content) = content else {
        return CallInput::None;
    };
    CallInput::Diff(
        content
            .lines()
            .take(WRITE_LINES)
            .map(|line| DiffLine {
                side: DiffSide::Added,
                text: line.to_owned().into(),
            })
            .collect(),
    )
}

/// An edit as a compact −/+ diff.
///
/// `input` is an edit tool's input: Codex's `Edit` carries a unified `diff`,
/// Claude Code's `Edit` and `NotebookEdit` carry what they take out and put
/// in, and `MultiEdit` a list of those in `edits`. Returns the diff, or
/// [`CallInput::None`] when the input changes no line.
fn edited(input: &Value) -> CallInput {
    let lines = match input.get("diff").and_then(Value::as_str) {
        Some(diff) => unified_lines(diff),
        None => replaced_lines(input),
    };
    if lines.is_empty() {
        CallInput::None
    } else {
        CallInput::Diff(lines)
    }
}

/// What each edit in `input` took out, then what it put in. Returns the lines
/// of every entry of `edits`, or of `input` itself when it has none.
fn replaced_lines(input: &Value) -> Vec<DiffLine> {
    let edits: Vec<&Value> = match input.get("edits").and_then(Value::as_array) {
        Some(edits) => edits.iter().collect(),
        None => vec![input],
    };
    let side = |value: &Value, field: &str, side: DiffSide| -> Vec<DiffLine> {
        value
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .lines()
            .map(|line| DiffLine {
                side,
                text: line.to_owned().into(),
            })
            .collect()
    };
    edits
        .iter()
        .flat_map(|edit| {
            let new = if edit.get("new_source").is_some() {
                "new_source"
            } else {
                "new_string"
            };
            side(edit, "old_string", DiffSide::Removed)
                .into_iter()
                .chain(side(edit, new, DiffSide::Added))
        })
        .collect()
}

/// The panel heading for `total` questions, of which the user `answered` some or all.
pub(crate) fn answered_questions(answered: usize, total: usize) -> String {
    if answered == 0 {
        tr_with("tools-questions-unanswered", &[("total", total.into())])
    } else if answered == total {
        tr_with("tools-questions-answered-all", &[("total", total.into())])
    } else {
        tr_with(
            "tools-questions-answered-some",
            &[("answered", answered.into()), ("total", total.into())],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(tool: &str, input: &str) -> ToolCall {
        ToolCall {
            call: "c".to_owned(),
            tool: tool.to_owned(),
            input: input.to_owned(),
            result: None,
            agent: None,
        }
    }

    fn sentence(words: &Words) -> String {
        match &words.target {
            Some(target) => format!("{}{target}{}", words.verb, words.verb_after),
            None => words.verb.clone(),
        }
    }

    #[test]
    fn the_tools_that_steer_agents_read_as_what_they_do() {
        let agents = |name: &str| format!("mcp__concierge-agents__{name}");
        let said = |tool: &str, input: &str, running: bool| {
            sentence(&words(&call(tool, input), running, &[]))
        };
        let refused = said(&agents("start_agent"), r#"{"description": "Check"}"#, false);
        assert_eq!(refused, "Asked a helper: Check");
        let told = said(
            &agents("send_to_agent"),
            r#"{"agent": "agent-1", "message": "\nNow April.\nAll of it."}"#,
            true,
        );
        assert_eq!(told, "Asking a helper: Now April.");
        let waits = agents("wait_for_agents");
        assert_eq!(said(&waits, "{}", true), "Waiting for Subagents");
        assert_eq!(said(&waits, "{}", false), "Waited for Subagents");
        assert_eq!(under_way(&waits), "Waiting for Subagents");
        assert_eq!(
            said("mcp__concierge_agents__stop_agent", "{}", false),
            "Stopped a Subagent"
        );
        assert_eq!(under_way(&agents("start_agent")), "Starting a Subagent");
    }

    #[test]
    fn a_line_with_its_target_first_cuts_around_it() {
        let line = format!("{TARGET_MARKER}を読み取りました");
        assert_eq!(
            cut_line(&line, true),
            (String::new(), "を読み取りました".to_owned())
        );
        let english = format!("Read {TARGET_MARKER}");
        assert_eq!(
            cut_line(&english, true),
            ("Read ".to_owned(), String::new())
        );
        assert_eq!(
            cut_line(&english, false),
            ("Read".to_owned(), String::new())
        );
    }

    #[test]
    fn a_read_names_the_file_from_its_folder() {
        let folders = [PathBuf::from("/home/u/Taxes")];
        let read = call("Read", r#"{"file_path": "/home/u/Taxes/2026/march.pdf"}"#);
        let done = words(&read, false, &folders);
        assert_eq!(sentence(&done), "Read 2026/march.pdf");
        assert_eq!(done.full.as_deref(), Some("/home/u/Taxes/2026/march.pdf"));
        assert_eq!(
            sentence(&words(&read, true, &folders)),
            "Reading 2026/march.pdf"
        );
    }

    #[test]
    fn a_file_outside_the_folders_is_named_by_its_file_name() {
        let write = call(
            "Write",
            r#"{"file_path": "/tmp/s/totals.csv", "content": "a,b"}"#,
        );
        let done = words(&write, false, &[]);
        assert_eq!(sentence(&done), "Created totals.csv");
        assert_eq!(done.file.as_deref(), Some(Path::new("/tmp/s/totals.csv")));
        assert!(matches!(done.input, CallInput::Diff(ref lines) if lines.len() == 1));
    }

    #[test]
    fn an_mcp_search_reads_as_a_sentence() {
        let search = call("mcp__gmail__search_emails", r#"{"query": "invoices"}"#);
        let done = words(&search, false, &[]);
        assert_eq!(sentence(&done), "Searched Gmail for invoices");
        assert_eq!(
            done.kind,
            ToolKind::Mcp {
                server: "Gmail".into()
            }
        );
        let issue = call("mcp__github__create_issue", r#"{"title": "x"}"#);
        assert_eq!(
            sentence(&words(&issue, false, &[])),
            "Used GitHub: create issue"
        );
    }

    #[test]
    fn a_command_reads_as_its_description_and_keeps_its_text_behind_details() {
        let bash = call(
            "Bash",
            r#"{"command": "ls -la", "description": "List the files"}"#,
        );
        let running = words(&bash, true, &[]);
        assert_eq!(sentence(&running), "Listing the files");
        assert_eq!(running.input, CallInput::Command("ls -la".into()));
        assert_eq!(running.full.as_deref(), Some("ls -la"));
        assert_eq!(sentence(&words(&bash, false, &[])), "Listed the files");
    }

    #[test]
    fn a_command_without_a_description_reads_as_what_it_ran_its_secrets_masked() {
        let bash = call(
            "Bash",
            r#"{"command": "cd ~/work && GH_TOKEN=x1 gh pr list --token abc"}"#,
        );
        let done = words(&bash, false, &[]);
        assert_eq!(sentence(&done), "Ran gh pr list");
        let masked = "cd ~/work && GH_TOKEN=••• gh pr list --token •••";
        assert_eq!(done.full.as_deref(), Some(masked));
        assert_eq!(done.input, CallInput::Command(masked.into()));
        let empty = call("BashOutput", r#"{"bash_id": "1"}"#);
        assert_eq!(sentence(&words(&empty, false, &[])), "Ran a command");
    }

    #[test]
    fn an_edit_opens_as_a_diff() {
        let edit = call(
            "Edit",
            r#"{"file_path": "/a/notes.md", "old_string": "one", "new_string": "two\nthree"}"#,
        );
        let CallInput::Diff(lines) = words(&edit, false, &[]).input else {
            panic!("no diff");
        };
        let sides: Vec<DiffSide> = lines.iter().map(|line| line.side).collect();
        assert_eq!(sides, [DiffSide::Removed, DiffSide::Added, DiffSide::Added]);
    }

    #[test]
    fn a_codex_edit_opens_as_its_unified_diff() {
        let edit = call(
            "Edit",
            r#"{"file_path": "/a/notes.md", "diff": "@@ -1,2 +1,2 @@\n kept\n-one\n+two\n\\ No newline at end of file\n"}"#,
        );
        let CallInput::Diff(lines) = words(&edit, false, &[]).input else {
            panic!("no diff");
        };
        let shown: Vec<(DiffSide, &str)> = lines
            .iter()
            .map(|line| (line.side, line.text.as_ref()))
            .collect();
        assert_eq!(
            shown,
            [
                (DiffSide::Context, "kept"),
                (DiffSide::Removed, "one"),
                (DiffSide::Added, "two"),
            ]
        );
    }

    #[test]
    fn the_working_row_says_what_is_under_way_in_words() {
        assert_eq!(under_way("Bash"), "Running a command");
        assert_eq!(under_way("mcp__gmail__search_emails"), "Using Gmail");
        assert_eq!(under_way("Frobnicate"), "Running Frobnicate");
    }

    #[test]
    fn other_input_opens_as_pretty_json() {
        assert_eq!(pretty(r#"{"a":1}"#), "{\n  \"a\": 1\n}");
        assert_eq!(pretty("not json"), "not json");
    }

    #[test]
    fn web_calls_name_what_they_read_or_asked() {
        let fetch = call("WebFetch", r#"{"url": "https://example.com/rates/"}"#);
        assert_eq!(
            sentence(&words(&fetch, false, &[])),
            "Read example.com/rates"
        );
        let search = call("WebSearch", r#"{"query": "ECB rates"}"#);
        assert_eq!(
            sentence(&words(&search, false, &[])),
            "Searched the web for ECB rates"
        );
    }
}
