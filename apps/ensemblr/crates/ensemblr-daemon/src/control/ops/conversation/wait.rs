//! Waiting on conversations (phase 12's §3.10): `wait_for_agents`, the
//! waits `start_conversation` and `send_follow_up` do with `wait: true`,
//! `send_follow_up` itself and `notify_orchestrator`. A wait reads its
//! targets' turns from [`super::Conversations`] and sleeps on its change
//! channel, so it costs nothing while nothing happens (ADR 0108). It
//! ends when its targets settle (no turn runs), when one signals
//! `need_decision` or `blocked`, at its cap, or early when the user
//! writes to the caller ([`super::interjected`]); nothing it waited on is
//! stopped.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::args::conversation::{
    NotifyOrchestrator, Reports, SendFollowUp, WaitForAgents, WaitMode,
};
use ensemblr_control::fit::{self, BRIEF_REPORT_CHARS, MAX_AGENT_PAYLOAD_CHARS};
use ensemblr_control::{Origin, OriginKind, Reply};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::{SessionId, SessionRecord};
use ensemblr_protocol::{Response, SessionState};
use serde_json::{Map, Value, json};
use tokio::time::{Instant, sleep_until};

use super::read::{self, usage};
use super::scope::{self, denied, failed, not_found, tool};
use super::{Inner, Signal};
use crate::control::bridge;
use crate::integrations::secrets;
use crate::sessions;
use crate::shared::Shared;
use crate::state::lock;

mod registry;
pub(super) use registry::{PromptWait, prompt_report, register};
use registry::{answered, waited_turn, watch};

/// How a wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// What it waited for happened.
    Settled,
    /// Its cap passed first.
    TimedOut,
    /// The user wrote to the caller.
    Interrupted,
}

/// What a wait reads of one of its targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// Nothing yet: its turn still runs.
    Pending,
    /// Its latest turn.
    Latest,
    /// The turn a Concierge Task waited for, which ends before the cursor
    /// `before`: the queue may have started the next one since.
    Turn { turn: u32, before: u64 },
}

/// `wait_for_agents`: waits in `shared` until the targets `args` name, or
/// `origin`'s open sub-agents, settle. Answers each target with its report or
/// its live line.
pub(super) async fn wait(shared: &Arc<Shared>, origin: &Origin, args: WaitForAgents) -> Reply {
    let targets = match &args.targets {
        Some(ids) => checked(shared, origin, ids)?,
        // The Concierge has no lineage of its own to find its spawns by.
        None if matches!(origin.kind, OriginKind::Concierge { .. }) => {
            return Err(scope::invalid(
                "Name the `agentSessionId`s you started in `targets`: the Concierge has no \
                 sub-agents of its own to wait on.",
            ));
        }
        None => own_children(shared, origin),
    };
    if targets.is_empty() {
        return Ok(json!({
            "completed": [],
            "pending": [],
            "timedOut": false,
            "note": format!(
                "You have no sub-agents open to wait on. Name the conversations in `targets`, or \
                 start one with {}.",
                tool(origin, "start_conversation")
            ),
        }));
    }
    let mode = args.mode.unwrap_or(WaitMode::First);
    let limit = cap(shared, args.timeout_ms);
    let waiting = watch(shared, origin, &targets);
    let done = |inner: &Inner| ended(inner, &targets, mode, &waiting);
    let outcome = settle(shared, origin.session(), done, limit).await;
    let read = answered(shared, &targets, &waiting);
    let reports = args.reports.unwrap_or(Reports::Full);
    Ok(answer(shared, origin, &read, outcome, reports).await)
}

/// The wait's cap: the asked-for one, at most `app.agentControl`'s
/// `waitTimeoutMs`.
fn cap(shared: &Shared, asked: Option<u64>) -> Duration {
    let most = shared.state.user_config().control.wait_timeout_ms;
    Duration::from_millis(asked.map_or(most, |asked| asked.min(most)))
}

/// Whether a wait on `targets` in `mode` is over, by `inner` and the turns
/// `waiting` waits for.
fn ended(inner: &Inner, targets: &[SessionId], mode: WaitMode, waiting: &[PromptWait<'_>]) -> bool {
    if targets.iter().any(|target| inner.blocked(*target)) {
        return true;
    }
    let settled =
        |target: &SessionId| !inner.open(*target) || waited_turn(inner, waiting, *target).is_some();
    match mode {
        WaitMode::First => targets.iter().any(settled),
        WaitMode::All => targets.iter().all(settled),
    }
}

/// Waits until `done` holds, `limit` passes, or the user writes to
/// `asker`. A turn that ended outranks a steer.
///
/// It reads `shared`'s conversations, subscribed before the first look so no
/// change is missed.
async fn settle(
    shared: &Shared,
    asker: Option<SessionId>,
    done: impl Fn(&Inner) -> bool,
    limit: Duration,
) -> Outcome {
    let conversations = &shared.control.conversations;
    let mut changed = conversations.changed.subscribe();
    let deadline = sleep_until(Instant::now() + limit);
    let steer = async {
        match asker {
            Some(asker) => super::interjected(shared, asker).await,
            None => std::future::pending().await,
        }
    };
    tokio::pin!(deadline, steer);
    let over = || done(&lock(&conversations.inner));
    loop {
        if over() {
            return Outcome::Settled;
        }
        tokio::select! {
            () = &mut steer => {
                return if over() { Outcome::Settled } else { Outcome::Interrupted };
            }
            () = &mut deadline => {
                return if over() { Outcome::Settled } else { Outcome::TimedOut };
            }
            _ = changed.changed() => {}
        }
    }
}

/// The targets `ids` name, each once and each recorded.
fn checked(
    shared: &Shared,
    origin: &Origin,
    ids: &[String],
) -> Result<Vec<SessionId>, ensemblr_control::Envelope> {
    // Each target is checked as it is met, so the list kept holds only
    // Sessions that exist and the scan for repeats stays that short.
    let mut targets: Vec<SessionId> = Vec::new();
    for id in ids {
        let target = scope::session_id(id)?;
        if targets.contains(&target) {
            continue;
        }
        scope::recorded(shared, origin, target)?;
        targets.push(target);
    }
    Ok(targets)
}

/// The caller's own sub-agents that are still open, from persisted
/// lineage, so a restart doesn't lose them.
fn own_children(shared: &Shared, origin: &Origin) -> Vec<SessionId> {
    let Some(caller) = origin.session() else {
        return Vec::new();
    };
    let records = shared.state.records();
    sessions::children(&records, caller)
        .into_iter()
        .filter(|child| {
            records
                .session(*child)
                .is_some_and(|(_, record)| !record.closed)
        })
        .collect()
}

/// What a wait answers: its targets, settled and pending, each with its
/// report or its live line, and a note saying how to go on.
///
/// `origin` is the caller, `read` what the wait reads of each Session it waits
/// on, `outcome` how the wait ended and `reports` how much of each report it
/// wants.
async fn answer(
    shared: &Arc<Shared>,
    origin: &Origin,
    read: &[(SessionId, Reading)],
    outcome: Outcome,
    reports: Reports,
) -> Value {
    let settled = read
        .iter()
        .filter(|(_, reading)| *reading != Reading::Pending)
        .count();
    let budget = match reports {
        Reports::Full => MAX_AGENT_PAYLOAD_CHARS / settled.max(1),
        Reports::Brief => BRIEF_REPORT_CHARS,
    };
    let mut completed = Vec::with_capacity(settled);
    let mut pending = Vec::new();
    let mut pressed = false;
    for &(target, reading) in read {
        let entry = entry(shared, target, reading, budget).await;
        pressed |= entry
            .get("contextUsage")
            .and_then(|usage| usage.get("percent"))
            .and_then(Value::as_u64)
            .is_some_and(|percent| percent >= 50);
        if reading == Reading::Pending {
            pending.push(entry);
        } else {
            completed.push(entry);
        }
    }
    let mut answer = json!({
        "agentSummary": agent_summary(&completed, &pending),
        "completed": completed,
        "pending": pending,
        "timedOut": outcome == Outcome::TimedOut,
    });
    let still: Vec<String> = read
        .iter()
        .filter(|(_, reading)| *reading == Reading::Pending)
        .map(|(target, _)| target.to_string())
        .collect();
    put_notes(origin, &mut answer, outcome, &still, reports, pressed);
    answer
}

/// Adds to `answer` how `origin` goes on: `still` are the targets that have
/// not settled, `outcome` how the wait ended, `reports` how much of each
/// report it carries and `pressed` whether a context window is half full.
fn put_notes(
    origin: &Origin,
    answer: &mut Value,
    outcome: Outcome,
    still: &[String],
    reports: Reports,
    pressed: bool,
) {
    let done = answer["completed"]
        .as_array()
        .is_some_and(|done| !done.is_empty());
    let mut notes = Vec::new();
    if outcome == Outcome::Interrupted {
        scope::put(answer, "interrupted", json!("user-message"));
        notes.push(format!(
            "The user wrote to you while you waited. Read and answer their message first; nothing \
             you waited on was stopped. Then call {} again with `targets` {}.",
            tool(origin, "wait_for_agents"),
            json!(still)
        ));
    } else if outcome == Outcome::TimedOut && !still.is_empty() {
        notes.push(format!(
            "The wait reached its cap, which is not a failure: the conversations still pending go \
             on working. Call {} again with `targets` {} to keep waiting.",
            tool(origin, "wait_for_agents"),
            json!(still)
        ));
    }
    if matches!(reports, Reports::Brief) && done {
        notes.push(format!(
            "Each report is cut to its opening; {} reads one whole.",
            tool(origin, "get_last_message")
        ));
    }
    if pressed {
        notes.push(format!(
            "A conversation's context window is half full or more: brief a fresh sub-agent with {} \
             for new work rather than following up, unless the work needs what it already holds.",
            tool(origin, "start_conversation")
        ));
    }
    if !notes.is_empty() {
        scope::put(answer, "note", json!(notes.join(" ")));
    }
}

/// A wait's counts and single destination before the long reports in `completed` or `pending`.
fn agent_summary(completed: &[Value], pending: &[Value]) -> Value {
    let mut summary = json!({"settled": completed.len(), "pending": pending.len()});
    if let ([agent], []) | ([], [agent]) = (completed, pending) {
        if let Some(id) = agent.get("agentSessionId") {
            scope::put(&mut summary, "agentSessionId", id.clone());
        }
        if let Some(title) = agent.get("title").and_then(Value::as_str) {
            let title = fit::head(title, ensemblr_core::naming::TAB_TITLE_MAX).text;
            scope::put(&mut summary, "title", json!(title));
        }
    }
    summary
}

/// Returns `target`, as `shared` holds it, the way a wait reports it:
/// `reading` says which turn's message a settled one carries, fitted to
/// `budget`. A pending one carries its live line instead,
/// redacted: it may hold a secret the agent printed, as a read's text may, so
/// every Workspace's secrets are taken out, as `read` does. A settled one
/// whose message can't be read says so in `reportError` instead.
async fn entry(shared: &Arc<Shared>, target: SessionId, reading: Reading, budget: usize) -> Value {
    let summary = shared.live.hub.session(target).map(|feed| feed.summary());
    let state = summary
        .as_ref()
        .map_or(SessionState::Idle, |summary| summary.state);
    let signal = take_signal(shared, target);
    let mut entry = json!({
        "agentSessionId": target.to_string(),
        "chatTabId": target.to_string(),
        "title": summary.as_ref().and_then(|summary| summary.name.clone()),
        "status": state.word(),
        "contextUsage": summary.as_ref().and_then(|summary| summary.context).map(usage),
    });
    let wanted = match reading {
        Reading::Pending => None,
        Reading::Latest => Some((None, None)),
        Reading::Turn { turn, before } => Some((Some(turn), Some(before))),
    };
    if let Some((turn, before)) = wanted {
        match read::exact_turn(shared, target, turn, before).await {
            Ok(message) => {
                let fitted = fit::head(&message, budget);
                scope::put(&mut entry, "lastMessage", json!(fitted.text));
                if fitted.omitted > 0 {
                    scope::put(&mut entry, "reportTruncated", json!(true));
                }
            }
            Err(unread) => scope::put(&mut entry, "reportError", json!(unread.error)),
        }
    } else {
        let line = summary.map(|summary| summary.last_line).unwrap_or_default();
        let (line, _) = secrets::redact_text(shared, None, &line);
        scope::put(&mut entry, "lastMessage", json!(line));
    }
    if let Some(signal) = signal {
        scope::put(
            &mut entry,
            "signal",
            json!({ "reason": signal.reason, "message": signal.message }),
        );
    }
    entry
}

/// `target`'s signal, now reported, so the next wait doesn't end on it.
fn take_signal(shared: &Shared, target: SessionId) -> Option<Signal> {
    lock(&shared.control.conversations.inner)
        .signals
        .remove(&target)
}

/// Whether `origin` is a Concierge Task and `record` a root Session, which a
/// Task may resume and reopen in any Project its token links. A peer or a
/// review a Session owns sits at depth 0 too but has a parent, so it is no
/// root.
fn is_concierge_root(origin: &Origin, record: &SessionRecord) -> bool {
    matches!(origin.kind, OriginKind::Concierge { .. })
        && record.lineage.depth == 0
        && record.lineage.parent.is_none()
}

/// Returns the delivery word for the actor's `sent` response.
fn delivery(sent: &Response) -> &'static str {
    match sent {
        Response::Sent {
            disposition: Disposition::Steer,
        } => "steered",
        Response::Sent {
            disposition: Disposition::Queue,
        } => "queued",
        _ => "started",
    }
}

/// `send_follow_up`: the message skips the target's queue: a turn that
/// runs takes it as a Steer, else it starts one; a stopped sub-agent of
/// the sender's resumes, and its closed tab opens again first
/// (`reopened: true`). A Harness that can't take a Steer now queues it
/// (`delivered: "queued"`). With `wait`, the report is of the turn that
/// took it. A follow-up from a Concierge Task to a root carries a claim the
/// root's Session actor commits when it accepts the message: the Task
/// becomes the reply target of the root's tree and its `message_concierge`
/// budget starts over. Any other follow-up is a plain message.
///
/// `shared` holds the daemon, `origin` is the sender and `args` the
/// message and its target → how it was delivered.
pub(super) async fn follow_up(shared: &Arc<Shared>, origin: &Origin, args: SendFollowUp) -> Reply {
    let (target, record) = follow_up_target(shared, origin, &args.agent_session_id).await?;
    let claim = if is_concierge_root(origin, &record) {
        bridge::claim(origin, ensemblr_policy::Spelling::of(record.harness))
    } else {
        None
    };
    let waiting = (args.wait == Some(true)).then(|| register(shared, target, origin));
    let prompt = Message::text(args.prompt);
    let sent = sessions::send_agent_prompt(
        shared,
        target,
        prompt,
        SendHow::Steer,
        claim,
        waiting.as_ref().map(PromptWait::prompt_id),
    )
    .await
    .map_err(|failure| failed(origin, &failure))?;
    let delivered = delivery(&sent);
    let mut answer = json!({ "agentSessionId": target.to_string(), "delivered": delivered });
    if record.closed {
        scope::put(&mut answer, "reopened", json!(true));
    }
    if let Some(waiting) = waiting {
        merge(&mut answer, prompt_report(shared, origin, &waiting).await);
    }
    Ok(answer)
}

/// Resolves `id` for `origin` in `shared`, reopening an owned closed tab before a follow-up.
/// Returns the checked Session and its prior record.
///
/// # Errors
/// Refuses self-follow-ups, inaccessible tabs, or another caller's stopped conversation.
async fn follow_up_target(
    shared: &Arc<Shared>,
    origin: &Origin,
    id: &str,
) -> Result<(SessionId, SessionRecord), ensemblr_control::Envelope> {
    let target = scope::session_id(id)?;
    let (_, record) = scope::recorded(shared, origin, target)?;
    let ours = origin
        .session()
        .is_some_and(|caller| record.lineage.is_child_of(caller))
        || is_concierge_root(origin, &record);
    if record.closed && !ours {
        return Err(not_found(format!(
            "`{target}`'s tab is closed, and only the agent that started it can open it again. \
             Start a fresh conversation with {}.",
            tool(origin, "start_conversation")
        )));
    }
    if origin.session() == Some(target) {
        return Err(denied(
            "That conversation is you. Carry on in your own turn.",
        ));
    }
    if record.closed {
        scope::reopen(shared, origin, target).await?;
    }
    let stopped = shared.sessions.commands(target).is_none();
    if stopped && !ours {
        return Err(denied(format!(
            "`{target}` is stopped, and only the orchestrator that started a sub-agent may resume \
             it; an orchestrator resumes in its own tab. Start a fresh conversation with {} instead.",
            tool(origin, "start_conversation")
        )));
    }
    Ok((target, record))
}

/// `answer` with `more`'s fields added.
pub(super) fn merge(answer: &mut Value, more: Map<String, Value>) {
    if let Some(answer) = answer.as_object_mut() {
        answer.extend(more);
    }
}

/// Records `args` from `origin` in `shared`, returning the notification acknowledgement.
/// A new blocking signal ends its parent's wait at once.
///
/// # Errors
/// Returns a scope error when the sender is absent or has no orchestrator.
pub(super) fn notify(shared: &Shared, origin: &Origin, args: &NotifyOrchestrator) -> Reply {
    let session = scope::own(origin)?;
    let (_, record) = scope::recorded(shared, origin, session)?;
    if record.lineage.parent.is_none() {
        return Err(not_found(
            "You have no orchestrator: nobody started you through Ensemblr. Say it in your final \
             message instead.",
        ));
    }
    let message = fit::head(&args.message, BRIEF_REPORT_CHARS * 4).text;
    let conversations = &shared.control.conversations;
    let mut inner = lock(&conversations.inner);
    inner.signal_count += 1;
    let ordinal = inner.signal_count;
    let counter = inner.turns.get(&session).map_or(0, |turns| turns.started);
    inner.signals.insert(
        session,
        Signal {
            counter,
            ordinal,
            reason: args.reason,
            message,
        },
    );
    drop(inner);
    conversations.bump();
    Ok(json!({ "notified": true }))
}

#[cfg(test)]
mod tests {
    use super::agent_summary;
    use ensemblr_core::timeline::TOOL_OUTPUT_MAX;
    use serde_json::json;

    /// A very long Session name still leaves a complete wait summary inside the transcript limit.
    #[test]
    fn the_wait_summary_stays_bounded_for_long_titles() {
        let entry = json!({"agentSessionId": "child", "title": "x".repeat(TOOL_OUTPUT_MAX)});
        let summary = agent_summary(&[entry], &[]);
        assert!(summary.to_string().len() < TOOL_OUTPUT_MAX);
        assert_eq!(summary["agentSessionId"], "child");
        assert_eq!(summary["settled"], 1);
    }
}
