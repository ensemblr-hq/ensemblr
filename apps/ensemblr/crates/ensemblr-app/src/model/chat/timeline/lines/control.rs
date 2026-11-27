//! Facts the presenter can recover from the open Workspace and its transcript.

use std::collections::HashMap;

use ensemblr_client::SessionState;
use ensemblr_control::Op;
use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::timeline::{ChatTab, Entry, Line, ToolCall, ToolKind};
use serde_json::Value;

use super::calls::{self, control};
use super::{Row, Source};
use crate::model::workspaces::Store;

/// Transcript facts collected once when laying out a timeline.
#[derive(Default)]
struct Known<'a> {
    titles: HashMap<String, &'a str>,
    models: HashMap<String, String>,
    launches: HashMap<TimelineSeq, &'a str>,
}

/// Fills in a call's tab title and availability and the names of its models.
pub(super) fn complete(lines: &mut [Line], rows: &[Row], store: Option<&Store>) {
    let known = Known::of(rows);
    for line in lines {
        if let Entry::Tool(call) = &mut line.entry
            && let ToolKind::Control { tab, .. } = &mut call.kind
        {
            if let Some(tab) = tab {
                fill_tab(tab, &known, store);
            }
            fill_model(call, Source::of(&line.id), &known);
        }
    }
}

impl<'a> Known<'a> {
    /// Builds the title and model lookup from launches and catalogues in `rows`.
    fn of(rows: &'a [Row]) -> Self {
        let mut known = Self::default();
        for row in rows {
            let Row::Entry(row) = row else { continue };
            let EntryKind::ToolCall { tool, input, .. } = &row.entry.kind else {
                continue;
            };
            match control::operation(tool) {
                Some(Op::SpawnChatTab | Op::StartConversation | Op::StartReview) => {
                    let result = calls::result(&row.followers)
                        .and_then(|(_, output)| control::payload(output.text));
                    known.launch(row.entry.seq, input, result.as_ref());
                }
                Some(Op::ListModels) => {
                    let result = calls::result(&row.followers)
                        .and_then(|(_, output)| control::payload(output.text));
                    known.catalogue(result.as_ref());
                }
                _ => {}
            }
        }
        known
    }

    /// Records the requested model and the title of a launch whose result names a tab.
    fn launch(&mut self, seq: TimelineSeq, input: &'a Value, result: Option<&Value>) {
        if let Some(model) = text(input, "model") {
            self.launches.insert(seq, model);
        }
        if let (Some(id), Some(title)) = (
            result.and_then(|result| text(result, "chatTabId")),
            text(input, "title"),
        ) {
            self.titles.insert(id.to_owned(), title);
        }
    }

    /// Records the display names the Control layer supplied in a model catalogue result.
    fn catalogue(&mut self, result: Option<&Value>) {
        let Some(models) = result
            .and_then(|result| result.get("models"))
            .and_then(Value::as_array)
        else {
            return;
        };
        self.models.extend(models.iter().filter_map(|model| {
            Some((
                text(model, "id")?.to_owned(),
                text(model, "displayName")?.to_owned(),
            ))
        }));
    }
}

/// Resolves a tab's availability and missing title against the app and transcript.
fn fill_tab(tab: &mut ChatTab, known: &Known<'_>, store: Option<&Store>) {
    let summary = tab
        .id
        .parse::<SessionId>()
        .ok()
        .and_then(|id| store?.sessions.get(&id));
    tab.open = summary.is_some_and(|summary| summary.state != SessionState::Closed);
    if tab.title.is_none() {
        tab.title = summary
            .and_then(|summary| {
                summary
                    .name
                    .as_deref()
                    .filter(|title| !title.trim().is_empty())
            })
            .or_else(|| known.titles.get(tab.id.as_ref()).copied())
            .map(|title| title.to_owned().into());
    }
}

/// Replaces a launch's raw model id in `call` with its known display name.
fn fill_model(call: &mut ToolCall, source: Option<Source>, known: &Known<'_>) {
    let Some(Source::Entry(seq)) = source else {
        return;
    };
    let Some(id) = known.launches.get(&seq) else {
        return;
    };
    let Some(name) = known.models.get(*id) else {
        return;
    };
    let Some(target) = &call.target else { return };
    if target.as_ref() == *id {
        call.target = Some(name.clone().into());
    } else if call_has_no_tab(call)
        && let Some((title, model)) = target.rsplit_once(" · ")
        && model == *id
    {
        call.target = Some(format!("{title} · {name}").into());
    }
}

/// Whether the given launch displays its title and model together as a plain target.
fn call_has_no_tab(call: &ToolCall) -> bool {
    matches!(call.kind, ToolKind::Control { tab: None, .. })
}

/// Reads a nonempty string at `key` in a result or input.
fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}
