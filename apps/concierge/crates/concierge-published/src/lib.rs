//! The page of a Published copy (ADR 0095, 0098): the document a reader's
//! browser decrypts, rendered on the Machine from the copy the daemon built.
//!
//! [`reader_document`] is the JSON the Sync server's reader page expects:
//! `{"version":1,"title","body","files"}`. `body` is an HTML fragment with
//! the title header and the Task's turns, folded as ADR 0095 describes.
//! Files are named by number: `<img data-file=n>` shows one, `<a
//! data-file=n>` opens it and `<a data-file=n data-download>` downloads it.
//! Everything from the Task is escaped, and Markdown links go only to
//! `http`, `https` and `mailto`.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

use chrono::{DateTime, Utc};
use ensemblr_base::Harness;
use ensemblr_sync::wire::{PublishedCopy, PublishedEntry, PublishedEntryKind};

mod files;
mod markdown;
mod rich;
#[cfg(test)]
mod tests;

pub use files::{media_type, preview};
pub use markdown::escape;

/// The version of the document [`reader_document`] writes, which the
/// reader page checks.
const VERSION: u32 = 1;

/// What a copy's page is rendered from.
#[derive(Debug)]
pub struct CopyPage<'a> {
    /// When it was published, in milliseconds since the Unix epoch.
    pub published: i64,
    /// The copy.
    pub copy: &'a PublishedCopy,
    /// What the page shows of each of `copy.files`, by the same place.
    pub previews: &'a [Preview],
}

/// What the page shows of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// A picture the browser draws inline.
    Picture,
    /// Text, with its first lines shown on the page.
    Text(String),
    /// Anything else, which downloads.
    Other,
    /// A file whose bytes aren't in the copy.
    Missing,
}

/// The document the reader page decrypts, as JSON: the title, the body
/// fragment, and the files that have bytes, each with its number, name,
/// type and size.
#[must_use]
pub fn reader_document(page: &CopyPage<'_>) -> String {
    serde_json::json!({
        "version": VERSION,
        "title": title(page.copy),
        "body": body(page),
        "files": files::manifest(page),
    })
    .to_string()
}

fn title(copy: &PublishedCopy) -> &str {
    copy.title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled Task")
}

/// The page's body: the title header, then each turn.
fn body(page: &CopyPage<'_>) -> String {
    let title = title(page.copy);
    let mut html = String::new();
    let date = DateTime::<Utc>::from_timestamp_millis(page.published).map_or_else(
        || "unknown date".to_owned(),
        |date| date.format("%-d %B %Y, %H:%M UTC").to_string(),
    );
    let _ = write!(
        html,
        "<header><h1>{}</h1><p>Published {}</p><p class=quiet>Read-only copy from Concierge.</p></header>",
        escape(title),
        escape(&date)
    );
    let entries = &page.copy.entries;
    let context = Context::new(entries, rich::Pictures::of(page));
    let mut turns = entries
        .chunk_by(|_, next| {
            next.subagent.is_some() || !matches!(next.kind, PublishedEntryKind::UserMessage { .. })
        })
        .peekable();
    while let Some(turn) = turns.next() {
        let finished = !page.copy.working || turns.peek().is_some();
        render_turn(page, &context, turn, finished, &mut html);
    }
    if page.copy.working {
        html.push_str("<p class=quiet>Claude was still working when this copy was published.</p>");
    }
    html
}

/// Writes one turn of `page` to `html`: the user's message that starts it,
/// its work folded away, what stays in view and its Outputs. `context` holds
/// what the whole copy's entries say of one another, `turn` is the turn's
/// entries and `finished` says whether Claude is done with it.
fn render_turn(
    page: &CopyPage<'_>,
    context: &Context<'_>,
    turn: &[PublishedEntry],
    finished: bool,
    html: &mut String,
) {
    html.push_str("<section class=turn>");
    let start = if let Some(message) = turn
        .first()
        .filter(|entry| matches!(entry.kind, PublishedEntryKind::UserMessage { .. }))
    {
        render_message(message, html);
        1
    } else {
        0
    };
    let (calls, end) = if finished {
        fold_boundary(context, turn, start)
    } else {
        (Vec::new(), None)
    };
    let last_words = end.and_then(|last| last_words(turn, start, last));
    let (work, in_view) = render_steps(context, turn, start, end, last_words, !finished);
    if let Some(&last_call) = calls.last() {
        render_work(turn, calls.len(), last_call, &work, html);
    }
    html.push_str(&in_view);
    files::render(page, turn, html);
    html.push_str("</section>");
}

fn fold_boundary(
    context: &Context<'_>,
    turn: &[PublishedEntry],
    start: usize,
) -> (Vec<usize>, Option<usize>) {
    let calls: Vec<_> = turn
        .iter()
        .enumerate()
        .skip(start)
        .filter(|(_, entry)| {
            entry.subagent.is_none()
                && matches!(entry.kind, PublishedEntryKind::ToolCall { .. })
                && !context.is_agent(entry)
        })
        .map(|(index, _)| index)
        .collect();
    let end = calls.last().and_then(|&index| {
        let PublishedEntryKind::ToolCall { call, .. } = &turn.get(index)?.kind else { return None };
        Some(turn.iter().enumerate().skip(index)
            .find_map(|(i, entry)| matches!(&entry.kind, PublishedEntryKind::ToolResult { call: result, .. } if result == call).then_some(i))
            .unwrap_or(index))
    });
    (calls, end)
}

/// The index in `turn` of Claude's last message from `start` on, which stays
/// visible if it came at or before `end`, where the last call was answered:
/// `None` when a later message answered the call, or there is none.
fn last_words(turn: &[PublishedEntry], start: usize, end: usize) -> Option<usize> {
    turn.iter()
        .enumerate()
        .skip(start)
        .filter(|(_, entry)| {
            entry.subagent.is_none()
                && matches!(entry.kind, PublishedEntryKind::ClaudeMessage { .. })
        })
        .map(|(index, _)| index)
        .next_back()
        .filter(|&index| index <= end)
}

/// Whether `entry` is shown as a step of its own: a result shows on its
/// call, an Output moves to the end of its turn and an unknown kind is left
/// out.
fn is_step(entry: &PublishedEntry) -> bool {
    !matches!(
        entry.kind,
        PublishedEntryKind::ToolResult { .. }
            | PublishedEntryKind::Output { .. }
            | PublishedEntryKind::Unknown
    )
}

/// The steps of `turn` from `start` on, as HTML: those of the folded work,
/// then those in view, which are the Questions, `last_words`, Subagents and
/// what follows `end`, where the last call was answered. `context` holds
/// what the copy's entries say of one another, and `live` says whether
/// Claude is still at the turn.
fn render_steps(
    context: &Context<'_>,
    turn: &[PublishedEntry],
    start: usize,
    end: Option<usize>,
    last_words: Option<usize>,
    live: bool,
) -> (String, String) {
    let mut work = String::new();
    let mut in_view = String::new();
    let mut previous_agent = false;
    for (i, entry) in turn.iter().enumerate().skip(start) {
        if !is_step(entry)
            || entry
                .subagent
                .as_deref()
                .is_some_and(|call| context.calls.contains(call))
        {
            continue;
        }
        let agent = context.is_agent(entry);
        if agent {
            if !previous_agent {
                in_view.push_str("<div class=agent-group>");
            }
            context.render_agent(entry, &mut in_view, &mut Vec::new(), live);
        } else {
            if previous_agent {
                in_view.push_str("</div>");
            }
            let visible = last_words == Some(i)
                || matches!(entry.kind, PublishedEntryKind::Questions { .. })
                || end.is_none_or(|last| i > last);
            let target = if visible { &mut in_view } else { &mut work };
            context.render_entry(entry, target, live);
        }
        previous_agent = agent;
    }
    if previous_agent {
        in_view.push_str("</div>");
    }
    (work, in_view)
}

/// Writes `turn`'s folded `work` to `html`, under a line that says how long
/// it took, how many tool `calls` it made and, if the call at `last_call`
/// failed and Claude said nothing after, why.
fn render_work(
    turn: &[PublishedEntry],
    calls: usize,
    last_call: usize,
    work: &str,
    html: &mut String,
) {
    let top_level = || turn.iter().filter(|entry| entry.subagent.is_none());
    let began = top_level().next().map_or(0, |entry| entry.at);
    let ended = top_level().map(|entry| entry.at).max().unwrap_or(began);
    let elapsed_ms = ended.saturating_sub(began);
    html.push_str("<details class=work><summary>");
    if elapsed_ms >= 1_000 {
        let _ = write!(html, "Worked for {} · ", duration(elapsed_ms / 1_000));
    }
    let _ = write!(
        html,
        "{calls} tool call{}",
        if calls == 1 { "" } else { "s" }
    );
    if let Some(PublishedEntry {
        kind: PublishedEntryKind::ToolCall { call, tool, .. },
        ..
    }) = turn.get(last_call)
    {
        let result = turn.iter().find(|entry| matches!(&entry.kind, PublishedEntryKind::ToolResult { call: id, .. } if id == call));
        if let Some(PublishedEntry {
            kind:
                PublishedEntryKind::ToolResult {
                    output,
                    failed: true,
                    refused: false,
                    ..
                },
            ..
        }) = result
        {
            let after = turn.iter().skip(last_call + 1).any(|entry| {
                entry.subagent.is_none()
                    && matches!(entry.kind, PublishedEntryKind::ClaudeMessage { .. })
            });
            if !after {
                let reason = short(
                    output
                        .lines()
                        .map(str::trim)
                        .find(|line| !line.is_empty())
                        .unwrap_or(""),
                    120,
                );
                let _ = write!(
                    html,
                    "<span class=failure> · {} failed: {}</span>",
                    escape(tool),
                    escape(&reason)
                );
            }
        }
    }
    html.push_str("</summary>");
    html.push_str(work);
    html.push_str("</details>");
}

struct Context<'a> {
    /// The copy's pictures, for its Markdown images.
    pictures: rich::Pictures<'a>,
    calls: HashSet<&'a str>,
    results: HashMap<&'a str, &'a PublishedEntry>,
    children: HashMap<&'a str, Vec<&'a PublishedEntry>>,
}

impl<'a> Context<'a> {
    fn new(entries: &'a [PublishedEntry], pictures: rich::Pictures<'a>) -> Self {
        let mut context = Self {
            pictures,
            calls: HashSet::new(),
            results: HashMap::new(),
            children: HashMap::new(),
        };
        for entry in entries {
            if let Some(call) = entry.subagent.as_deref() {
                context.children.entry(call).or_default().push(entry);
            }
            match &entry.kind {
                PublishedEntryKind::ToolCall { call, .. } => {
                    context.calls.insert(call);
                }
                PublishedEntryKind::ToolResult { call, .. } => {
                    context.results.entry(call).or_insert(entry);
                }
                _ => {}
            }
        }
        context
    }

    /// Whether `entry` is a call that started a Subagent: with its Harness's
    /// own tool, or through Concierge on any Harness (ADR 0325), which Pi
    /// spells with underscores.
    fn is_agent(&self, entry: &PublishedEntry) -> bool {
        let PublishedEntryKind::ToolCall { call, tool, .. } = &entry.kind else {
            return false;
        };
        matches!(
            tool.as_str(),
            "Agent"
                | "Task"
                | "mcp__concierge-agents__start_agent"
                | "mcp__concierge_agents__start_agent"
        ) || self.children.contains_key(call.as_str())
    }

    fn result(&self, call: &str) -> Option<&PublishedEntry> {
        self.results.get(call).copied()
    }

    fn render_entry(&self, entry: &PublishedEntry, html: &mut String, live: bool) {
        match &entry.kind {
            PublishedEntryKind::UserMessage { .. } => render_message(entry, html),
            PublishedEntryKind::ClaudeMessage { text } => {
                let _ = write!(
                    html,
                    "<div class=prose>{}</div>",
                    markdown::render(text, &self.pictures)
                );
            }
            PublishedEntryKind::CommandOutput { command, text } => {
                let _ = write!(
                    html,
                    "<div class=quiet>/{}</div><div class=prose>{}</div>",
                    escape(command.as_deref().unwrap_or("command")),
                    markdown::render(text, &self.pictures)
                );
            }
            PublishedEntryKind::Questions {
                questions,
                declined,
            } => {
                html.push_str("<div class=questions><strong>Questions</strong>");
                if *declined {
                    html.push_str("<p>Declined</p>");
                }
                for question in questions {
                    let _ = write!(
                        html,
                        "<p><strong>{}</strong><br>{}<br><span class=quiet>Answer: {}</span>",
                        escape(&question.header),
                        escape(&question.question),
                        escape(question.answer.as_deref().unwrap_or("No answer"))
                    );
                    if let Some(note) = &question.notes {
                        let _ = write!(html, "<span class=quiet>Note: {}</span>", escape(note));
                    }
                    html.push_str("</p>");
                }
                html.push_str("</div>");
            }
            PublishedEntryKind::ToolCall { .. } => self.render_tool(entry, html, live),
            _ => {} // Results are on their calls; Outputs move to the end; unknown kinds are omitted.
        }
    }

    fn render_tool(&self, entry: &PublishedEntry, html: &mut String, live: bool) {
        let PublishedEntryKind::ToolCall { call, tool, input } = &entry.kind else {
            return;
        };
        let parsed = serde_json::from_str::<serde_json::Value>(input).ok();
        let subject = parsed
            .as_ref()
            .and_then(|value| {
                [
                    "command",
                    "file_path",
                    "path",
                    "pattern",
                    "url",
                    "query",
                    "description",
                ]
                .iter()
                .find_map(|key| value.get(*key).and_then(serde_json::Value::as_str))
            })
            .map_or_else(|| short(input, 80), |s| short(s, 80));
        let formatted = parsed
            .as_ref()
            .and_then(|value| serde_json::to_string_pretty(value).ok())
            .unwrap_or_else(|| input.clone());
        let result = self.result(call);
        let mark = match result.map(|entry| &entry.kind) {
            Some(PublishedEntryKind::ToolResult { refused: true, .. }) => " ⊘ refused",
            Some(PublishedEntryKind::ToolResult { failed: true, .. }) => " ✕ failed",
            None if live => " · running",
            None => " · stopped",
            _ => "",
        };
        let _ = write!(
            html,
            "<details class=tool><summary>{} · {}<span class=quiet>{mark}</span></summary><pre>{}</pre>",
            escape(tool),
            escape(&subject),
            escape(&formatted)
        );
        if let Some(PublishedEntry {
            kind: PublishedEntryKind::ToolResult { output, .. },
            ..
        }) = result
        {
            let _ = write!(html, "<pre>{}</pre>", escape(output));
        }
        html.push_str("</details>");
    }

    fn render_agent(
        &self,
        entry: &PublishedEntry,
        html: &mut String,
        ancestors: &mut Vec<String>,
        live: bool,
    ) {
        let PublishedEntryKind::ToolCall { call, input, .. } = &entry.kind else {
            return;
        };
        if ancestors.iter().any(|id| id == call) {
            return;
        }
        ancestors.push(call.clone());
        let parsed = serde_json::from_str::<serde_json::Value>(input).ok();
        let description = parsed
            .as_ref()
            .and_then(|value| value.get("description"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Subagent");
        let kind = parsed
            .as_ref()
            .and_then(agent_kind)
            .unwrap_or_else(|| "Agent".to_owned());
        let result = self.result(call);
        let children: &[&PublishedEntry] =
            self.children.get(call.as_str()).map_or(&[], Vec::as_slice);
        let (status, seconds) = match result {
            Some(PublishedEntry {
                at,
                kind:
                    PublishedEntryKind::ToolResult {
                        failed, refused, ..
                    },
                ..
            }) => (
                if *refused {
                    "stopped"
                } else if *failed {
                    "failed"
                } else {
                    "done"
                },
                at.saturating_sub(entry.at) / 1000,
            ),
            _ => (
                if live { "running" } else { "stopped" },
                children
                    .last()
                    .map_or(0, |child| child.at.saturating_sub(entry.at) / 1000),
            ),
        };
        let tools = children
            .iter()
            .filter(|child| matches!(child.kind, PublishedEntryKind::ToolCall { .. }))
            .count();
        let _ = write!(
            html,
            "<details class=agent><summary>{} · {} · <span class={}>{status}</span> · {} · {tools} tool{}</summary><div class=agent-steps>",
            escape(description),
            escape(&kind),
            if status == "failed" {
                "failure"
            } else {
                "quiet"
            },
            duration(seconds),
            if tools == 1 { "" } else { "s" }
        );
        let answer = result.and_then(|entry| {
            if let PublishedEntryKind::ToolResult { output, .. } = &entry.kind {
                Some(output.as_str())
            } else {
                None
            }
        });
        self.render_agent_steps(children, answer, html, ancestors, live);
        if let Some(answer) = answer {
            let _ = write!(
                html,
                "<div class=prose>{}</div>",
                markdown::render(answer, &self.pictures)
            );
        }
        html.push_str("</div></details>");
        ancestors.pop();
    }

    /// Writes a Subagent's steps, `children`, to `html`, leaving out its last
    /// message when that says what its `answer` does. `ancestors` are the
    /// calls of the Subagents above, and `live` says whether the turn goes on.
    fn render_agent_steps(
        &self,
        children: &[&PublishedEntry],
        answer: Option<&str>,
        html: &mut String,
        ancestors: &mut Vec<String>,
        live: bool,
    ) {
        let last_step = children.iter().rposition(|child| is_step(child));
        for (index, child) in children.iter().enumerate() {
            if !is_step(child) {
                continue;
            }
            if matches!(&child.kind, PublishedEntryKind::ClaudeMessage { text } if Some(text.trim()) == answer.map(str::trim) && Some(index) == last_step)
            {
                continue;
            }
            if self.is_agent(child) {
                self.render_agent(child, html, ancestors, live);
            } else {
                self.render_entry(child, html, live);
            }
        }
    }
}

fn render_message(entry: &PublishedEntry, html: &mut String) {
    if let PublishedEntryKind::UserMessage { text, sender } = &entry.kind {
        if let Some(sender) = sender {
            let _ = write!(html, "<span class=quiet>From {}</span>", escape(sender));
        }
        let _ = write!(html, "<div class=user>{}</div>", escape(text));
    }
}

/// What kind of Subagent the call with `input` asked for: the kind its own
/// Harness knows, or the Harness, and the model, that Concierge started it on.
/// `None` when the input names neither.
fn agent_kind(input: &serde_json::Value) -> Option<String> {
    let named = |field: &str| input.get(field).and_then(serde_json::Value::as_str);
    if let Some(kind) = named("subagent_type") {
        return Some(kind.to_owned());
    }
    let harness = Harness::from_word(named("harness")?)?;
    Some(match named("model") {
        Some(model) => format!("{harness} · {model}"),
        None => harness.to_string(),
    })
}

fn short(text: &str, limit: usize) -> String {
    let line = text.lines().next().unwrap_or("");
    let mut chars = line.chars();
    let mut shortened: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() && limit > 0 {
        shortened.pop();
        shortened.push('…');
    }
    shortened
}

fn duration(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {}m", seconds / 3600, seconds % 3600 / 60)
    }
}
