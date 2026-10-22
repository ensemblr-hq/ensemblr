//! Pure HTML pages for Published copies (ADR 0095).

use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

use chrono::{DateTime, Utc};
use concierge_sync::wire::{PublishedCopy, PublishedEntry, PublishedEntryKind};

mod files;
#[cfg(test)]
mod tests;

use super::markdown::{self, escape};

/// No script, frame or off-server image; only inline styles and local forms.
pub(crate) const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; img-src 'self'; \
    style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

#[derive(Debug)]
pub(crate) struct CopyPage<'a> {
    pub(crate) id: &'a str,
    pub(crate) published: i64,
    pub(crate) copy: &'a PublishedCopy,
    pub(crate) previews: &'a [Preview],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Preview {
    Picture,
    Text(String),
    Other,
    Missing,
}

const STYLE: &str = r"<style>
:root{color-scheme:light dark;font-family:system-ui,-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#fafaf9;color:#252523}
body{max-width:760px;margin:0 auto;padding:2.5rem 1.25rem 5rem;line-height:1.65}
h1,h2,h3{line-height:1.25}h1{font-size:2rem}h2{font-size:1.15rem}h3{font-size:1rem}
header{border-bottom:1px solid #d6d6d2;margin-bottom:2rem;padding-bottom:1rem}
small,.quiet{display:block;color:#646861;font-size:.88rem}.turn{margin:2rem 0;padding-bottom:1rem;border-bottom:1px solid #deded9}
.user{white-space:pre-wrap;background:#efefec;padding:.8rem 1rem;border-radius:10px}
.prose{overflow-wrap:anywhere}.prose table{border-collapse:collapse;display:block;overflow-x:auto;max-width:100%}
th,td{border:1px solid #bdbdb8;padding:.35rem .65rem;text-align:left}
a{color:#245c9a}pre{white-space:pre-wrap;overflow-wrap:anywhere;background:#efefec;padding:.8rem;border-radius:6px;max-height:30rem;overflow:auto}
code{overflow-wrap:anywhere}details{margin:.6rem 0}summary{cursor:pointer}details.work,details.tool,.agent,.file,.questions{border:1px solid #d6d6d2;border-radius:8px;padding:.55rem .85rem}
.tool{margin-left:.5rem}.agent-group{border-left:3px solid #a7a7a2;padding-left:.7rem;margin:1rem 0}
.agent{margin:.5rem 0}.agent-steps{padding-left:1rem;border-left:1px solid #d6d6d2}
.failure{color:#a22222}.outputs{margin-top:1.5rem}.file{display:inline-flex;vertical-align:top;flex-direction:column;gap:.35rem;margin:.4rem .4rem .4rem 0;max-width:240px;min-width:170px;overflow-wrap:anywhere}
.file img{max-width:100%;max-height:180px;object-fit:contain}label{display:block;margin-top:1rem;font-weight:600}input{box-sizing:border-box;width:100%;padding:.65rem;font:inherit;border:1px solid #999;border-radius:5px}
button{margin-top:1.25rem;padding:.6rem 1rem;font:inherit;cursor:pointer}.auth{max-width:420px;margin:10vh auto;border:1px solid #d6d6d2;border-radius:12px;padding:1.5rem}
@media(prefers-color-scheme:dark){:root{background:#1c1e1e;color:#e7e9e5}.quiet,small{color:#adb1a9}header,.turn{border-color:#454944}.user,pre{background:#292d2b}.work,.tool,.agent,.file,.questions,.auth{border-color:#454944!important}a{color:#9ac6ff}.failure{color:#ff9999}th,td{border-color:#555}}
</style>";

fn start(title: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{} · Concierge</title>{STYLE}</head><body>",
        escape(title)
    )
}

pub(crate) fn copy_page(page: &CopyPage<'_>) -> String {
    let title = page
        .copy
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled Task");
    let mut html = start(title);
    let date = DateTime::<Utc>::from_timestamp_millis(page.published).map_or_else(
        || "unknown date".to_owned(),
        |date| date.format("%-d %B %Y, %H:%M UTC").to_string(),
    );
    let _ = write!(
        html,
        "<header><h1>{}</h1><p>Published {}</p><p class=quiet>Read-only copy from Concierge.</p></header><main>",
        escape(title),
        escape(&date)
    );
    let entries = &page.copy.entries;
    let context = Context::new(entries);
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
    html.push_str("</main></body></html>");
    html
}

fn render_turn(
    page: &CopyPage<'_>,
    context: &Context<'_>,
    turn: &[PublishedEntry],
    finished: bool,
    html: &mut String,
) {
    if turn.is_empty() {
        return;
    }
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
    if let Some(last) = end {
        render_work(turn, &calls, last, &work, html);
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

/// Claude's last message stays visible if no later message answered the call.
fn last_words(turn: &[PublishedEntry], start: usize, end: usize) -> Option<usize> {
    let messages = turn.iter().enumerate().skip(start).filter(|(_, entry)| {
        entry.subagent.is_none() && matches!(entry.kind, PublishedEntryKind::ClaudeMessage { .. })
    });
    let (before, after): (Vec<_>, Vec<_>) = messages.partition(|(index, _)| *index <= end);
    if after.is_empty() {
        before.last().map(|(index, _)| *index)
    } else {
        None
    }
}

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
        if matches!(
            entry.kind,
            PublishedEntryKind::Output { .. }
                | PublishedEntryKind::ToolResult { .. }
                | PublishedEntryKind::Unknown
        ) || entry
            .subagent
            .as_deref()
            .is_some_and(|call| context.has_call(call))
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

fn render_work(
    turn: &[PublishedEntry],
    calls: &[usize],
    last: usize,
    work: &str,
    html: &mut String,
) {
    let top_level = || turn.iter().filter(|entry| entry.subagent.is_none());
    let began = top_level().next().map_or(0, |entry| entry.at);
    let ended = top_level().map(|entry| entry.at).max().unwrap_or(began);
    let elapsed_ms = ended.saturating_sub(began);
    let count = calls.len();
    let last_call = calls.last().copied().unwrap_or(last);
    html.push_str("<details class=work><summary>");
    if elapsed_ms >= 1_000 {
        let _ = write!(html, "Worked for {} · ", duration(elapsed_ms / 1_000));
    }
    let _ = write!(
        html,
        "{count} tool call{}",
        if count == 1 { "" } else { "s" }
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
    calls: HashSet<&'a str>,
    results: HashMap<&'a str, &'a PublishedEntry>,
    children: HashMap<&'a str, Vec<&'a PublishedEntry>>,
}

impl<'a> Context<'a> {
    fn new(entries: &'a [PublishedEntry]) -> Self {
        let mut context = Self {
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

    fn has_call(&self, call: &str) -> bool {
        self.calls.contains(call)
    }

    fn is_agent(&self, entry: &PublishedEntry) -> bool {
        let PublishedEntryKind::ToolCall { call, tool, .. } = &entry.kind else {
            return false;
        };
        tool == "Agent" || tool == "Task" || self.children.contains_key(call.as_str())
    }

    fn result(&self, call: &str) -> Option<&PublishedEntry> {
        self.results.get(call).copied()
    }

    fn render_entry(&self, entry: &PublishedEntry, html: &mut String, live: bool) {
        match &entry.kind {
            PublishedEntryKind::UserMessage { .. } => render_message(entry, html),
            PublishedEntryKind::ClaudeMessage { text } => {
                let _ = write!(html, "<div class=prose>{}</div>", markdown::render(text));
            }
            PublishedEntryKind::CommandOutput { command, text } => {
                let _ = write!(
                    html,
                    "<div class=quiet>/{}</div><div class=prose>{}</div>",
                    escape(command.as_deref().unwrap_or("command")),
                    markdown::render(text)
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
            .and_then(|value| value.get("subagent_type"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Agent");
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
            escape(kind),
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
            let _ = write!(html, "<div class=prose>{}</div>", markdown::render(answer));
        }
        html.push_str("</div></details>");
        ancestors.pop();
    }

    fn render_agent_steps(
        &self,
        children: &[&PublishedEntry],
        answer: Option<&str>,
        html: &mut String,
        ancestors: &mut Vec<String>,
        live: bool,
    ) {
        let last_step = children.iter().rposition(|child| {
            !matches!(
                child.kind,
                PublishedEntryKind::ToolResult { .. }
                    | PublishedEntryKind::Output { .. }
                    | PublishedEntryKind::Unknown
            )
        });
        for (index, child) in children.iter().enumerate() {
            if matches!(
                child.kind,
                PublishedEntryKind::ToolResult { .. }
                    | PublishedEntryKind::Output { .. }
                    | PublishedEntryKind::Unknown
            ) {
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

pub(crate) fn sign_in_page(id: &str, notice: Option<&str>) -> String {
    let mut html = start("Sign in");
    html.push_str("<main class=auth><h1>Sign in</h1><p>We'll email you a six-digit code. Only people with an Account on this server can read this copy.</p>");
    if let Some(notice) = notice {
        let _ = write!(html, "<p role=alert>{}</p>", escape(notice));
    }
    let _ = write!(
        html,
        "<form method=\"post\" action=\"/p/{}/code\"><label for=email>Email</label><input id=email name=email type=email autocomplete=email required><button type=submit>Send code</button></form></main></body></html>",
        escape(id)
    );
    html
}

pub(crate) fn code_page(id: &str, email: &str, notice: Option<&str>) -> String {
    let mut html = start("Enter code");
    let _ = write!(
        html,
        "<main class=auth><h1>Enter code</h1><p>Type the code we sent to {}. It works for ten minutes.</p>",
        escape(email)
    );
    if let Some(notice) = notice {
        let _ = write!(html, "<p role=alert>{}</p>", escape(notice));
    }
    let _ = write!(
        html,
        "<form method=\"post\" action=\"/p/{}/sign-in\"><input type=hidden name=email value=\"{}\"><label for=code>Six-digit code</label><input id=code name=code inputmode=numeric autocomplete=one-time-code pattern=\"[0-9]{{6}}\" required><button type=submit>Sign in</button></form></main></body></html>",
        escape(id),
        escape(email)
    );
    html
}

pub(crate) fn message_page(title: &str, text: &str) -> String {
    let mut html = start(title);
    let _ = write!(
        html,
        "<main class=auth><h1>{}</h1><p>{}</p></main></body></html>",
        escape(title),
        escape(text)
    );
    html
}
