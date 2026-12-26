//! Facts the presenter can recover from the open Workspace and its transcript.

use std::collections::{BTreeSet, HashMap};

use ensemblr_client::SessionState;
use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::timeline::{ChatTab, Entry, Line, ToolCall, ToolKind};
use serde_json::Value;

use super::calls::{self, control};
use super::{Row, Source};
use crate::model::workspaces::Store;
use crate::strings::chat::tabs;
use crate::strings::control_calls::Op;

/// Transcript facts collected once when laying out a timeline.
#[derive(Default)]
struct Known<'a> {
    titles: HashMap<String, &'a str>,
    models: HashMap<String, String>,
    launches: HashMap<TimelineSeq, &'a str>,
}

/// Fills the tab, model and Child worktree names on `lines` from `rows` and the `store`, returning
/// the tab IDs.
pub(super) fn complete(
    lines: &mut [Line],
    rows: &[Row],
    store: Option<&Store>,
) -> BTreeSet<SessionId> {
    let known = Known::of(rows);
    let mut tabs = BTreeSet::new();
    for line in lines {
        if let Entry::Tool(call) = &mut line.entry
            && matches!(call.kind, ToolKind::Control { .. })
            && let Some(store) = store
        {
            name_worktrees(call, store);
        }
        if let Entry::Tool(call) = &mut line.entry
            && let ToolKind::Control { tab, .. } = &mut call.kind
        {
            if let Some(tab) = tab {
                tabs.extend(tab.id.parse::<SessionId>());
                fill_tab(tab, &known, store);
            }
            fill_model(call, Source::of(&line.id), &known);
        }
    }
    tabs
}

/// Writes the name `store` has for each Child worktree where `call`'s
/// sentence has its id: a merge or discard is asked for by id, and a running or
/// refused one's result names none.
fn name_worktrees(call: &mut ToolCall, store: &Store) {
    for child in store
        .workspaces
        .values()
        .flat_map(|workspace| &workspace.children)
    {
        let id = child.id.to_string();
        if call.verb.contains(&id) {
            call.verb = call.verb.replace(&id, child.name.as_str()).into();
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
    ///
    /// Reads the launch at `seq` from its `input` and `result`.
    fn launch(&mut self, seq: TimelineSeq, input: &'a Value, result: Option<&Value>) {
        if let Some(model) = control::field(input, "/model") {
            self.launches.insert(seq, model);
        }
        if let (Some(id), Some(title)) = (
            result.and_then(|result| control::field(result, "/chatTabId")),
            control::field(input, "/title"),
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
                control::field(model, "/id")?.to_owned(),
                control::field(model, "/displayName")?.to_owned(),
            ))
        }));
    }
}

/// Whether Session `id` is open and its tab label or last known name, if in the Store.
pub(super) fn tab_state(id: SessionId, store: Option<&Store>) -> (bool, Option<&str>) {
    let Some(summary) = store.and_then(|store| store.sessions.get(&id)) else {
        return (false, None);
    };
    if summary.state == SessionState::Closed {
        (
            false,
            summary
                .name
                .as_deref()
                .filter(|name| !name.trim().is_empty()),
        )
    } else {
        (true, Some(tabs::label(Some(summary))))
    }
}

/// Looks up `tab`'s live label and falls back to historical titles when closed or unknown.
fn fill_tab(tab: &mut ChatTab, known: &Known<'_>, store: Option<&Store>) {
    let (open, label) = tab
        .id
        .parse::<SessionId>()
        .map_or((false, None), |id| tab_state(id, store));
    tab.open = open;
    if open || tab.title.is_none() {
        let title = if open {
            label
        } else {
            known.titles.get(tab.id.as_ref()).copied().or(label)
        };
        tab.title = title.map(|title| title.to_owned().into());
    }
}

/// Replaces a launch's raw model id in `call` with its known display name.
///
/// `source` is the entry the call came from and `known` holds the names.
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
    } else if matches!(call.kind, ToolKind::Control { tab: None, .. })
        && let Some((title, model)) = target.rsplit_once(" · ")
        && model == *id
    {
        call.target = Some(format!("{title} · {name}").into());
    }
}
