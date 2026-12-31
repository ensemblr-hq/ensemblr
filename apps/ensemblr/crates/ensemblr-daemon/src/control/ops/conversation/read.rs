//! The conversation reads: the models a caller may delegate to, a
//! Workspace's chat tabs, a conversation's status, its last message and
//! its record, page by page. Each reads what the daemon already holds (a
//! Session's feed, the catalogue) or one indexed page of the store, and
//! fits what it answers to 32 000 characters (phase 12's §3.10).

use std::sync::Arc;

use ensemblr_control::args::conversation::{
    GetConversationStatus, GetLastMessage, ListTabs, ReadConversation,
};
use ensemblr_control::envelope::Code;
use ensemblr_control::fit::{self, FIELD_CHARS, MAX_AGENT_PAYLOAD_CHARS};
use ensemblr_control::frontier::is_frontier;
use ensemblr_control::{Envelope, Origin, Reply};
use ensemblr_core::catalogue::ModelEntry;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::control::{Delegation, SpawnKind};
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_policy::Role;
use ensemblr_protocol::{ContextUsage, Request, Response, TimelinePage};
use serde_json::{Value, json};

use super::scope::{self, Caller, not_found, tool};
use crate::integrations::secrets;
use crate::sessions;
use crate::shared::Shared;
use crate::state::lock;

/// The most entries one `read_conversation` page reads from the store.
const PAGE_ENTRIES: u32 = 100;
/// The most pages `get_last_message` reads back for one turn.
const TURN_PAGES: usize = 8;
/// A context window this full gets a note, in percent.
const PRESSURE_PERCENT: u64 = 50;

/// A context window's reading as the model reads it.
pub(super) fn usage(context: ContextUsage) -> Value {
    let percent = context
        .used
        .saturating_mul(100)
        .checked_div(context.window)
        .unwrap_or(0);
    json!({ "contextWindow": context.window, "tokens": context.used, "percent": percent })
}

/// The runtime name a model's Harness has in `list_models` (Ensemblr
/// 0.2's field, ADR 0107).
const fn runtime(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "claude",
        HarnessId::Codex => "codex",
        HarnessId::Pi => "pi",
        HarnessId::Muse => "muse",
        HarnessId::Fake => "fake",
    }
}

/// What a runtime calls its thinking dial.
const fn axis(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::Pi => "thinking",
        HarnessId::ClaudeCode | HarnessId::Codex | HarnessId::Muse | HarnessId::Fake => "effort",
    }
}

/// `list_models`: what a caller may start a conversation on, cut to its
/// own Harness unless delegating across Harnesses is on (a Workspace
/// terminal gets every Harness), hidden models left out, each with its tier and
/// the advisory roles the user gave it.
pub(super) fn models(shared: &Shared, origin: &Origin) -> Reply {
    let caller = Caller::of(shared, origin)?;
    let across = super::spawn::across(shared);
    let settings = crate::user_config::resolved(shared);
    let setting = |id: SettingId| {
        settings
            .iter()
            .find(|setting| setting.id == id)
            .map(|setting| setting.value.clone())
            .unwrap_or_default()
    };
    let hidden = setting(SettingId::HiddenModels);
    let roles = setting(SettingId::RoleAssignments);
    let catalogue = shared.sessions.harnesses.catalogue();
    let entries: Vec<&ModelEntry> = catalogue
        .groups
        .iter()
        .flat_map(|group| group.models.iter())
        .filter(|entry| {
            caller
                .harness
                .is_none_or(|own| across || entry.harness == own)
        })
        .filter(|entry| !named_in(&hidden, &entry.id))
        .collect();
    let mut allowed: Vec<&str> = entries.iter().map(|entry| runtime(entry.harness)).collect();
    allowed.dedup();
    let default = default_model(shared, &caller, &entries);
    let models: Vec<Value> = entries.iter().map(|entry| model(entry, &roles)).collect();
    Ok(json!({
        "allowedRuntimes": allowed,
        "callerRuntime": caller.harness.map(runtime),
        "crossRuntimeDelegationEnabled": across,
        "defaultModelId": default,
        "models": models,
    }))
}

fn model(entry: &ModelEntry, roles: &Value) -> Value {
    let frontier = is_frontier(&entry.id, Some(&entry.display_name));
    let levels: Vec<&str> = entry.levels.iter().map(|level| level.word()).collect();
    json!({
        "id": entry.id,
        "runtime": runtime(entry.harness),
        "vendor": entry.provider,
        "displayName": entry.display_name,
        "roles": roles_of(roles, entry),
        "tier": if frontier { "frontier" } else { "standard" },
        "thinkingLevels": levels,
        "thinkingAxis": axis(entry.harness),
    })
}

/// Whether the JSON list `list` names `id`.
fn named_in(list: &Value, id: &str) -> bool {
    list.as_array()
        .is_some_and(|ids| ids.iter().any(|named| named.as_str() == Some(id)))
}

/// The roles `app.models.roleAssignments` gives `entry`.
fn roles_of(assignments: &Value, entry: &ModelEntry) -> Value {
    assignments
        .as_array()
        .into_iter()
        .flatten()
        .find(|assigned| {
            assigned.get("modelId").and_then(Value::as_str) == Some(entry.id.as_str())
                && assigned.get("runtime").and_then(Value::as_str) == Some(runtime(entry.harness))
        })
        .map_or_else(
            || json!([]),
            |assigned| assigned.get("roles").cloned().unwrap_or_else(|| json!([])),
        )
}

/// The model a spawn that names none opens on: the caller's own, else the
/// config's default, else the first standard default among `entries`, or
/// their first standard model, on the Harness of the config's default when
/// that is one of them; `None` when that Harness has no standard model. A
/// default never lands on the frontier tier (phase 12's §3.8).
fn default_model(shared: &Shared, caller: &Caller, entries: &[&ModelEntry]) -> Option<String> {
    if caller.model.is_some() {
        return caller.model.clone();
    }
    let standard = |entry: &&&ModelEntry| !is_frontier(&entry.id, Some(&entry.display_name));
    let configured = shared.state.user_config().default_model;
    let home = caller.harness.or_else(|| {
        let own = entries
            .iter()
            .find(|entry| Some(&entry.id) == configured.as_ref());
        own.map(|entry| entry.harness)
    });
    let at_home = |entry: &&&ModelEntry| home.is_none_or(|own| own == entry.harness);
    configured
        .filter(|id| entries.iter().filter(standard).any(|entry| entry.id == *id))
        .or_else(|| {
            entries
                .iter()
                .filter(standard)
                .find(|entry| entry.is_default && at_home(entry))
                .or_else(|| entries.iter().filter(standard).find(at_home))
                .map(|entry| entry.id.clone())
        })
}

/// The most characters of a Session's first message `list_tabs` shows an
/// automation run.
const FIRST_PROMPT_CHARS: usize = 500;
/// How many entries one read takes while the first user message is sought.
const FIRST_PROMPT_SCAN: u32 = 100;

/// What `list_tabs`' answer holds besides its rows (the `tabs` array's
/// brackets, `omittedOpenTabs` and the `note`), in characters, kept out of
/// the budget the rows fill.
const ANSWER_FRAMING_CHARS: usize = 512;

/// `list_tabs`: a Workspace's chat tabs, the open ones in their order, then
/// the closed ones, newest first, as many as fit. Each row says its
/// `status`. An automation run's rows also carry the Session's
/// `firstPrompt`, and its answer always says how many open tabs were left
/// out (`omittedOpenTabs`), so it can tell a complete read from a cut one.
pub(super) async fn tabs(shared: &Arc<Shared>, origin: &Origin, args: &ListTabs) -> Reply {
    let workspace = match &args.workspace_id {
        Some(named) => named.trim().parse::<WorkspaceId>().map_err(|_| {
            scope::invalid(format!(
                "`{named}` isn't a Workspace id. {} lists them.",
                tool(origin, "list_workspaces")
            ))
        })?,
        None => scope::home(origin, None)?,
    };
    let listed: Vec<(SessionId, ensemblr_core::SessionRecord)> = {
        let records = shared.state.records();
        let entry = records.workspaces.get(&workspace).ok_or_else(|| {
            not_found(format!(
                "There is no Workspace `{workspace}`. {} lists them.",
                tool(origin, "list_workspaces")
            ))
        })?;
        let mut open: Vec<_> = entry
            .workspace
            .sessions
            .iter()
            .filter(|(_, record)| !record.closed)
            .collect();
        open.sort_by(|(a, left), (b, right)| (&left.rank, a).cmp(&(&right.rank, b)));
        let closed = entry
            .workspace
            .sessions
            .iter()
            .rev()
            .filter(|(_, record)| record.closed);
        open.into_iter()
            .chain(closed)
            .map(|(id, record)| (*id, record.clone()))
            .collect()
    };
    let hidden =
        if origin.automation().is_some() {
            secrets::remember_rows(shared, workspace).await.map_err(|_| {
            Envelope::new(
                Code::Internal,
                "This Workspace's stored secrets couldn't be read, so the tabs can't be listed \
                 without risking one in a prompt. Retry in a moment.",
            )
        })?;
            Some(Redactor::with(secrets::pairs(shared, None)))
        } else {
            None
        };
    let budget = MAX_AGENT_PAYLOAD_CHARS.saturating_sub(ANSWER_FRAMING_CHARS);
    let mut tabs = Vec::new();
    let mut used = 0usize;
    let mut full = false;
    let (mut omitted, mut omitted_open) = (0usize, 0usize);
    for (id, record) in listed {
        let row = if full {
            None
        } else {
            let row = tab_row(shared, hidden.as_ref(), id, &record).await?;
            let cost = row.to_string().chars().count() + 1;
            (used.saturating_add(cost) <= budget).then(|| {
                used += cost;
                row
            })
        };
        if let Some(row) = row {
            tabs.push(row);
        } else {
            full = true;
            omitted += 1;
            omitted_open += usize::from(!record.closed);
        }
    }
    let mut answer = json!({ "tabs": tabs });
    if hidden.is_some() {
        scope::put(&mut answer, "omittedOpenTabs", json!(omitted_open));
    }
    if omitted > 0 {
        let what = if omitted_open > 0 {
            "tabs"
        } else {
            "older closed tabs"
        };
        scope::put(
            &mut answer,
            "note",
            json!(format!("{omitted} {what} aren't listed, to fit.")),
        );
    }
    Ok(answer)
}

/// One tab as `list_tabs` lists it; `hidden` is the redactor of an
/// automation run's call, which adds the tab's first message and redacts
/// the title: a provisional title is the prompt's first line cut short, so
/// it is derived again from the redacted prompt, where a secret crossing
/// the cut can't survive.
///
/// # Errors
///
/// `internal` when the Session's timeline can't be read.
///
/// `id` and `record` are the tab's Session; `shared` holds its feed.
async fn tab_row(
    shared: &Arc<Shared>,
    hidden: Option<&Redactor>,
    id: SessionId,
    record: &ensemblr_core::SessionRecord,
) -> Result<Value, Envelope> {
    let raw = match hidden {
        Some(_) => first_user_prompt(shared, id).await?,
        None => None,
    };
    let title = match (hidden, record.name.as_deref()) {
        (Some(hidden), Some(name)) => {
            let provisional = raw.as_deref().is_some_and(|text| {
                ensemblr_core::naming::tab_title(text).as_deref() == Some(name)
            });
            let source = match (&raw, provisional) {
                (Some(text), true) => secrets::redact_with(hidden, text).0,
                _ => secrets::redact_with(hidden, name).0,
            };
            Some(if provisional {
                ensemblr_core::naming::tab_title(&source).unwrap_or(source)
            } else {
                source
            })
        }
        (_, name) => name.map(str::to_owned),
    };
    let mut row = json!({
        "chatTabId": id.to_string(),
        "agentSessionId": id.to_string(),
        "title": title,
        "status": tab_status(shared, id, record.closed),
        "subAgent": record.lineage.spawn == Some(SpawnKind::Child),
        "running": super::running(shared, id),
        "closed": record.closed,
    });
    if let Some(hidden) = hidden {
        let first = raw.map(|text| {
            let (redacted, _) = secrets::redact_with(hidden, &text);
            fit::head(&redacted, FIRST_PROMPT_CHARS).text
        });
        scope::put(&mut row, "firstPrompt", json!(first));
    }
    Ok(row)
}

/// Returns the word for what `session` is doing: `closed` for a `closed`
/// tab, else its live state in `shared`, `idle` when the daemon holds none.
fn tab_status(shared: &Shared, session: SessionId, closed: bool) -> &'static str {
    if closed {
        return "closed";
    }
    shared
        .live
        .hub
        .session(session)
        .map_or("idle", |feed| feed.summary().state.word())
}

/// `session`'s first top-level user message, whole, found by reading its
/// timeline from the start by sequence, page after page. Redacting and
/// cutting it is the caller's: redact whole first, then cut, or a secret
/// crossing the cut would lose its end, no longer match, and show its start.
/// `None` only for a successful read that holds no prompt, a Session the
/// daemon holds no timeline of (a closed tab after a restart) included.
///
/// # Errors
///
/// `internal` when a page can't be read, so a failed read never looks like
/// an empty Session.
async fn first_user_prompt(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<Option<String>, Envelope> {
    let mut after = TimelineSeq(0);
    loop {
        let read = Request::ReadTimeline {
            session,
            before: None,
            after: Some(after),
            limit: FIRST_PROMPT_SCAN,
        };
        let page = match sessions::handle(shared, read).await {
            Ok(Response::Timeline { page }) => page,
            Err(ensemblr_protocol::Failure::UnknownSession { .. }) => return Ok(None),
            Ok(_) | Err(_) => {
                tracing::warn!(%session, "couldn't read a conversation for an agent");
                return Err(Envelope::new(
                    Code::Internal,
                    "A conversation's history couldn't be read. Retry in a moment.",
                ));
            }
        };
        let last = page.entries.last().map(|entry| entry.seq);
        let found = page.entries.into_iter().find_map(|entry| match entry.kind {
            EntryKind::UserPrompt { text, .. } if entry.parent_call.is_none() => Some(text),
            _ => None,
        });
        match (found, last, page.more_after) {
            (Some(text), _, _) => return Ok(Some(text)),
            (None, Some(last), true) => after = last,
            (None, ..) => return Ok(None),
        }
    }
}

/// `get_conversation_status`: returns the state of the conversation `args`
/// names, and how full its window is, as `shared` holds it; the one of
/// `origin`, the caller, when `args` names none.
pub(super) async fn status(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &GetConversationStatus,
) -> Reply {
    let target = match &args.agent_session_id {
        Some(id) => scope::session_id(id)?,
        None => scope::own(origin)?,
    };
    scope::recorded(shared, origin, target)?;
    let summary = shared
        .live
        .hub
        .session(target)
        .map(|feed| feed.summary())
        .ok_or_else(|| not_found(format!("There is no conversation `{target}`.")))?;
    let final_message = !last_turn(shared, target).await?.trim().is_empty();
    let mut answer = json!({
        "agentSessionId": target.to_string(),
        "status": summary.state.word(),
        "hasFinalMessage": final_message,
        "contextUsage": summary.context.map(usage),
    });
    let kept = lock(&shared.control.conversations.inner)
        .summaries
        .get(&target)
        .cloned();
    if let Some(kept) = kept {
        scope::put(
            &mut answer,
            "summary",
            json!({
                "title": kept.title,
                "summary": kept.text,
                "capturedAtOrdinal": kept.at,
            }),
        );
    }
    if answer
        .pointer("/contextUsage/percent")
        .and_then(Value::as_u64)
        .is_some_and(|percent| percent >= PRESSURE_PERCENT)
    {
        scope::put(
            &mut answer,
            "note",
            json!(pressure(origin, origin.session() == Some(target))),
        );
    }
    Ok(answer)
}

/// What to do about a window half full or more, cut to what the caller
/// can do: its own window, or one it steers.
fn pressure(origin: &Origin, own: bool) -> String {
    let start = tool(origin, "start_conversation");
    match (own, origin.role(), origin.lineage.delegation) {
        (true, Role::Leaf, _) => "Your context window is half full or more. Wrap up, and say in \
                                  your report that your window is filling."
            .to_owned(),
        (true, Role::Root, Delegation::Native) => "Your context window is half full or more. \
                                                    Move the next piece of reading out of this \
                                                    conversation, to a sub-agent of your own \
                                                    Harness."
            .to_owned(),
        (true, ..) => format!(
            "Your context window is half full or more. Move the next piece of reading out of this \
             conversation: delegate it to a fresh sub-agent with {start}."
        ),
        (false, _, _) => format!(
            "That conversation's window is half full or more. For new work, brief a fresh \
             sub-agent with {start} rather than following up, unless the work needs what it \
             already holds."
        ),
    }
}

/// `get_last_message`: the last turn of the conversation `args` names, its
/// answer joined, cut from the front to 32 000 characters, as `shared` holds
/// it for `origin`; `internal` when it can't be read.
pub(super) async fn last_message(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &GetLastMessage,
) -> Reply {
    let target = scope::session_id(&args.agent_session_id)?;
    scope::recorded(shared, origin, target)?;
    let message = last_turn(shared, target).await?;
    let fitted = fit::tail(&message, MAX_AGENT_PAYLOAD_CHARS);
    Ok(json!({
        "agentSessionId": target.to_string(),
        "message": fitted.text,
        "truncated": fitted.omitted > 0,
    }))
}

/// What `session`'s last turn said, read from `shared`'s timeline: its main
/// thread's text, joined; empty when it has said nothing.
///
/// # Errors
///
/// `internal` when a page can't be read, so a lost report never reads as an
/// empty or shorter one.
pub(super) async fn last_turn(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<String, Envelope> {
    exact_turn(shared, session, None, None).await
}

/// Reads `wanted` in `session` before its exclusive `upper` cursor, redacting main-thread text.
/// With neither bound, reads the latest turn.
///
/// # Errors
/// Returns an internal error when a page cannot be read.
pub(crate) async fn exact_turn(
    shared: &Arc<Shared>,
    session: SessionId,
    wanted: Option<u32>,
    upper: Option<u64>,
) -> Result<String, Envelope> {
    let mut texts: Vec<String> = Vec::new();
    let mut turn = wanted;
    let mut before = upper.map(TimelineSeq);
    for _ in 0..TURN_PAGES {
        let page = page(shared, session, before, None, PAGE_ENTRIES).await?;
        let Some(first) = page.entries.first() else {
            break;
        };
        let last = *turn.get_or_insert_with(|| page.entries.last().map_or(0, |entry| entry.turn));
        let reached = first.turn < last;
        before = Some(first.seq);
        let said = page.entries.iter().rev().filter(|entry| entry.turn == last);
        texts.extend(
            said.filter_map(|entry| match (&entry.kind, &entry.parent_call) {
                (EntryKind::Text { text, .. }, None) => Some(text.clone()),
                _ => None,
            }),
        );
        if reached || !page.more {
            break;
        }
    }
    texts.reverse();
    Ok(secrets::redact_text(shared, None, &texts.join("\n\n")).0)
}

/// What the Harness said about the failure of `session`'s turn `turn`, which
/// ends before `upper`, read from `shared`'s timeline and redacted.
///
/// # Returns
/// `None` when it said nothing, or the page can't be read.
pub(crate) async fn failure_text(
    shared: &Arc<Shared>,
    session: SessionId,
    turn: u32,
    upper: u64,
) -> Option<String> {
    let before = Some(TimelineSeq(upper));
    let page = page(shared, session, before, None, PAGE_ENTRIES)
        .await
        .ok()?;
    let said = page.entries.iter().rev().filter(|entry| entry.turn == turn);
    said.into_iter().find_map(|entry| match &entry.kind {
        EntryKind::Failure {
            detail: Some(detail),
            ..
        } => Some(secrets::redact_text(shared, None, &detail.text).0),
        _ => None,
    })
}

/// One page of `session`'s timeline in `shared`, through phase 6's
/// `ReadTimeline`: at most `limit` entries before `before` or after `after`.
///
/// # Errors
///
/// `internal` when the daemon can't read it, which is logged.
async fn page(
    shared: &Arc<Shared>,
    session: SessionId,
    before: Option<TimelineSeq>,
    after: Option<TimelineSeq>,
    limit: u32,
) -> Result<TimelinePage, Envelope> {
    let read = Request::ReadTimeline {
        session,
        before,
        after,
        limit,
    };
    match sessions::handle(shared, read).await {
        Ok(Response::Timeline { page }) => Ok(page),
        Ok(_) => Err(unreadable()),
        Err(failure) => {
            tracing::warn!(%session, ?failure, "couldn't read a conversation for an agent");
            Err(unreadable())
        }
    }
}

/// What an agent is told when the daemon can't read a conversation.
fn unreadable() -> Envelope {
    Envelope::new(
        Code::Internal,
        "Ensemblr couldn't read that conversation. Retry once.",
    )
}

/// `read_conversation`: of the conversation `args` names, how many entries
/// (`stat`), one entry whole (`ordinal`), or a page from `fromOrdinal`,
/// honoured in that order, as `shared` holds it for `origin`; `not-found` for
/// an entry it doesn't have, `internal` when it can't be read.
pub(super) async fn conversation(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &ReadConversation,
) -> Reply {
    let target = scope::session_id(&args.agent_session_id)?;
    scope::recorded(shared, origin, target)?;
    if args.stat == Some(true) {
        return stat(shared, target).await;
    }
    if let Some(ordinal) = args.ordinal {
        let after = Some(TimelineSeq(ordinal.saturating_sub(1)));
        let entry = page(shared, target, None, after, 1)
            .await?
            .entries
            .into_iter()
            .next()
            .filter(|entry| entry.seq.0 == ordinal)
            .ok_or_else(|| missing(origin, ordinal))?;
        let hidden = Redactor::with(secrets::pairs(shared, None));
        let (entry, cut) = fit::strings(shown(&hidden, &entry), MAX_AGENT_PAYLOAD_CHARS);
        return Ok(json!({ "entries": [entry], "truncated": cut }));
    }
    let from = args.from_ordinal.unwrap_or(1);
    let after = Some(TimelineSeq(from.saturating_sub(1)));
    let page = page(shared, target, None, after, PAGE_ENTRIES).await?;
    let mut cut = false;
    let hidden = Redactor::with(secrets::pairs(shared, None));
    let entries: Vec<(u64, Value)> = page
        .entries
        .iter()
        .map(|entry| {
            let (shown, trimmed) = fit::strings(shown(&hidden, entry), FIELD_CHARS);
            cut |= trimmed;
            (entry.seq.0, shown)
        })
        .collect();
    let (kept, omitted) = fit::whole(entries, MAX_AGENT_PAYLOAD_CHARS, |(_, entry)| {
        entry.to_string().len()
    });
    let next = omitted.first().map(|(ordinal, _)| *ordinal).or_else(|| {
        page.more_after
            .then(|| kept.last().map_or(from, |(ordinal, _)| ordinal + 1))
    });
    let mut answer = json!({
        "entries": kept.into_iter().map(|(_, entry)| entry).collect::<Vec<_>>(),
        "truncated": cut || !omitted.is_empty(),
    });
    if let Some(next) = next {
        scope::put(&mut answer, "nextOrdinal", json!(next));
    }
    Ok(answer)
}

fn missing(origin: &Origin, ordinal: u64) -> Envelope {
    not_found(format!(
        "There's no entry {ordinal}. Read the range with {} and `stat: true` first.",
        tool(origin, "read_conversation")
    ))
}

/// An entry as `read_conversation` shows it: its kind's fields, with its
/// ordinal and turn, and every one of `hidden` (every live token and every
/// Workspace's secrets, which a tool's output may hold) redacted.
fn shown(hidden: &Redactor, entry: &TimelineEntry) -> Value {
    let kind = serde_json::to_value(&entry.kind).unwrap_or_else(|_| json!({}));
    let mut shown = redacted(hidden, kind);
    if let Some(fields) = shown.as_object_mut() {
        fields.insert("ordinal".to_owned(), json!(entry.seq.0));
        fields.insert("turn".to_owned(), json!(entry.turn));
        if let Some(call) = &entry.parent_call {
            fields.insert("parentCall".to_owned(), json!(call));
        }
    }
    shown
}

/// `value` with every one of `hidden` replaced in each of its strings.
fn redacted(hidden: &Redactor, value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(secrets::redact_with(hidden, &text).0),
        Value::Array(items) => items
            .into_iter()
            .map(|item| redacted(hidden, item))
            .collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(key, field)| (key, redacted(hidden, field)))
            .collect(),
        other => other,
    }
}

/// How many entries `session` has in `shared`'s store, and the first and last
/// ordinals; `internal` when they can't be counted.
async fn stat(shared: &Arc<Shared>, session: SessionId) -> Reply {
    let reading = Arc::clone(shared);
    let counted = tokio::task::spawn_blocking(move || {
        sessions::flush_timeline(&reading);
        reading.state.store().read(|sql| {
            let counted: (i64, Option<i64>, Option<i64>) = sql
                .prepare_cached(
                    "SELECT COUNT(*), MIN(seq), MAX(seq) FROM timeline WHERE session = ?1",
                )?
                .query_row([session.to_string()], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?;
            Ok(counted)
        })
    })
    .await;
    match counted {
        Ok(Ok((entries, first, last))) => Ok(json!({
            "entries": entries,
            "firstOrdinal": first,
            "lastOrdinal": last,
        })),
        Ok(Err(error)) => {
            tracing::error!(%session, %error, "couldn't count a conversation's entries");
            Err(unreadable())
        }
        Err(error) => {
            tracing::error!(%session, %error, "counting a conversation's entries panicked");
            Err(unreadable())
        }
    }
}
