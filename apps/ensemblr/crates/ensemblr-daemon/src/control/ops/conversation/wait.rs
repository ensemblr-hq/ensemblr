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
use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Origin, OriginKind, Reply};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::{SessionId, SessionRecord};
use ensemblr_policy::Role;
use ensemblr_protocol::{Response, SessionState};
use serde_json::{Map, Value, json};
use tokio::time::{Instant, sleep_until};

use super::read::{self, status_word, usage};
use super::scope::{self, denied, failed, not_found, tool};
use super::{Inner, Signal};
use crate::control::{bridge, ledger};
use crate::integrations::secrets;
use crate::sessions;
use crate::shared::Shared;
use crate::state::lock;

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

/// `wait_for_agents`.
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
    let done = |inner: &Inner| ended(inner, &targets, mode);
    let outcome = settle(shared, origin.session(), done, limit).await;
    let reports = args.reports.unwrap_or(Reports::Full);
    Ok(answer(shared, origin, &targets, outcome, reports).await)
}

/// The wait's cap: the asked-for one, at most `app.agentControl`'s
/// `waitTimeoutMs`.
fn cap(shared: &Shared, asked: Option<u64>) -> Duration {
    let most = shared.state.user_config().control.wait_timeout_ms;
    Duration::from_millis(asked.map_or(most, |asked| asked.min(most)))
}

/// Whether a wait on `targets` in `mode` is over.
fn ended(inner: &Inner, targets: &[SessionId], mode: WaitMode) -> bool {
    if targets.iter().any(|target| inner.blocked(*target)) {
        return true;
    }
    let settled = |target: &SessionId| !inner.open(*target);
    match mode {
        WaitMode::First => targets.iter().any(settled),
        WaitMode::All => targets.iter().all(settled),
    }
}

/// Waits until `done` holds, `limit` passes, or the user writes to
/// `asker`. A turn that ended outranks a steer.
async fn settle(
    shared: &Shared,
    asker: Option<SessionId>,
    done: impl Fn(&Inner) -> bool,
    limit: Duration,
) -> Outcome {
    let conversations = &shared.control.conversations;
    // Subscribed before the first look, so no change is missed.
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
            changed = changed.changed() => if changed.is_err() {
                return Outcome::TimedOut;
            },
        }
    }
}

/// The targets `ids` name, each a conversation the caller may wait on.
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
        let (_, record) = scope::recorded(shared, origin, target)?;
        scope::manager_reaches(origin, &record, target)?;
        deadlock(shared, origin, target)?;
        targets.push(target);
    }
    Ok(targets)
}

/// Refuses a wait that would deadlock: on the caller, on an ancestor, or
/// on a Session of the caller's tree that isn't below it.
fn deadlock(
    shared: &Shared,
    origin: &Origin,
    target: SessionId,
) -> Result<(), ensemblr_control::Envelope> {
    let Some(caller) = origin.session() else {
        return Ok(());
    };
    let records = shared.state.records();
    let above_caller = scope::ancestors(&records, caller);
    let above_target = scope::ancestors(&records, target);
    drop(records);
    let refuse = |why: &str| {
        Err(denied(format!(
            "You can't wait on `{target}`: {why}, so the wait would never end. Wait on your own \
             sub-agents instead."
        )))
    };
    if target == caller {
        return refuse("it is you");
    }
    if above_caller.contains(&target) {
        return refuse("it is waiting on you");
    }
    let tree = |chain: &[SessionId], own: SessionId| chain.last().copied().unwrap_or(own);
    let same_tree = tree(&above_caller, caller) == tree(&above_target, target);
    if same_tree && origin.role() != Role::Root && !above_target.contains(&caller) {
        return refuse("it sits on another branch of your tree");
    }
    Ok(())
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
                .workspaces
                .values()
                .find_map(|entry| entry.workspace.sessions.get(child))
                .is_some_and(|record| !record.closed)
        })
        .collect()
}

/// What a wait answers: its targets, settled and pending, each with its
/// report or its live line, and a note saying how to go on.
async fn answer(
    shared: &Arc<Shared>,
    origin: &Origin,
    targets: &[SessionId],
    outcome: Outcome,
    reports: Reports,
) -> Value {
    let settled: Vec<SessionId> = {
        let inner = lock(&shared.control.conversations.inner);
        targets
            .iter()
            .copied()
            .filter(|target| !inner.open(*target) || inner.blocked(*target))
            .collect()
    };
    let budget = match reports {
        Reports::Full => MAX_AGENT_PAYLOAD_CHARS / settled.len().max(1),
        Reports::Brief => BRIEF_REPORT_CHARS,
    };
    let mut completed = Vec::with_capacity(settled.len());
    let mut pending = Vec::new();
    let mut pressed = false;
    for target in targets {
        let done = settled.contains(target);
        let entry = entry(shared, *target, done.then_some(budget)).await;
        pressed |= entry
            .get("contextUsage")
            .and_then(|usage| usage.get("percent"))
            .and_then(Value::as_u64)
            .is_some_and(|percent| percent >= 50);
        if done {
            completed.push(entry);
        } else {
            pending.push(entry);
        }
    }
    let mut answer = json!({
        "agentSummary": agent_summary(&completed, &pending),
        "completed": completed,
        "pending": pending,
        "timedOut": outcome == Outcome::TimedOut,
    });
    let still: Vec<String> = targets
        .iter()
        .filter(|target| !settled.contains(target))
        .map(|target| scope::id(*target))
        .collect();
    let mut notes = Vec::new();
    if outcome == Outcome::Interrupted {
        scope::put(&mut answer, "interrupted", json!("user-message"));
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
    if matches!(reports, Reports::Brief) && !completed.is_empty() {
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
        scope::put(&mut answer, "note", json!(notes.join(" ")));
    }
    answer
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

/// One target as a wait reports it; `report` is the budget of a settled
/// one's last message, which a pending one doesn't have yet.
async fn entry(shared: &Arc<Shared>, target: SessionId, report: Option<usize>) -> Value {
    let summary = shared.live.hub.session(target).map(|feed| feed.summary());
    let state = summary
        .as_ref()
        .map_or(SessionState::Idle, |summary| summary.state);
    let signal = take_signal(shared, target);
    let mut entry = json!({
        "agentSessionId": scope::id(target),
        "chatTabId": scope::id(target),
        "title": summary.as_ref().and_then(|summary| summary.name.clone()),
        "status": status_word(&state),
        "contextUsage": summary.as_ref().and_then(|summary| summary.context).map(usage),
    });
    if let Some(budget) = report {
        let message = read::last_turn(shared, target).await;
        let fitted = fit::head(&message, budget);
        scope::put(&mut entry, "lastMessage", json!(fitted.text));
        if fitted.omitted > 0 {
            scope::put(&mut entry, "reportTruncated", json!(true));
        }
    } else {
        // The live line may hold a secret the agent printed, as a read's
        // text may: every Workspace's, like `read`'s.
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

/// `send_follow_up`: the message skips the target's queue: a turn that
/// runs takes it as a Steer, else it starts one; a stopped sub-agent of
/// the sender's resumes, and its closed tab opens again first
/// (`reopened: true`). A Harness that can't take a Steer now queues it
/// (`delivered: "queued"`). With `wait`, the report is of the turn that
/// took it.
pub(super) async fn follow_up(shared: &Arc<Shared>, origin: &Origin, args: SendFollowUp) -> Reply {
    let target = scope::session_id(&args.agent_session_id)?;
    let (workspace, record) = scope::recorded(shared, origin, target)?;
    scope::writes_in(origin, workspace)?;
    let ours = origin
        .session()
        .is_some_and(|caller| scope::own_child(&record, caller))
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
    scope::manager_reaches(origin, &record, target)?;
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
    let running = shared.control.conversations.started(target);
    let root = record.lineage.tree_root(target);
    let started = &shared.control.bridge.started;
    let steering = bridge::hold(started, origin).await;
    let steer = bridge::steer(
        started,
        origin,
        root,
        ensemblr_policy::Spelling::of(record.harness),
    );
    let concierge = steer.is_some();
    let claimed = steer
        .filter(|_| target == root)
        .map(|steer| (started.record(root, steer.by.clone()), steer));
    let brief = claimed
        .as_ref()
        .and_then(|(_, steer)| steer.brief.as_deref());
    let prompt = match brief {
        Some(brief) => format!("{brief}\n\n{}", args.prompt),
        None => args.prompt,
    };
    let sent =
        match sessions::send_agent(shared, target, Message::text(prompt), SendHow::Steer).await {
            Ok(sent) => sent,
            Err(failure) => {
                if let Some((previous, steer)) = claimed {
                    started.restore(root, &steer.by, previous);
                }
                return Err(failed(origin, &failure));
            }
        };
    drop(steering);
    if concierge {
        ledger::reset_lifetime(shared, Spend::ConciergeMessage, &target.to_string());
    }
    let (delivered, turn) = match sent {
        Response::Sent {
            disposition: Disposition::Steer,
        } => ("steered", running),
        Response::Sent {
            disposition: Disposition::Queue,
        } => ("queued", running + 1),
        _ => ("started", running + 1),
    };
    let mut answer = json!({ "agentSessionId": scope::id(target), "delivered": delivered });
    if record.closed {
        scope::put(&mut answer, "reopened", json!(true));
    }
    if args.wait == Some(true) {
        merge(&mut answer, turn_report(shared, origin, target, turn).await);
    }
    Ok(answer)
}

/// Waits for `target`'s turn `turn` to end, as a `wait: true` spawn or
/// follow-up does: `result` and the `report`.
pub(super) async fn turn_report(
    shared: &Arc<Shared>,
    origin: &Origin,
    target: SessionId,
    turn: u64,
) -> Map<String, Value> {
    let done = |inner: &Inner| {
        inner.blocked(target)
            || inner
                .turns
                .get(&target)
                .is_some_and(|turns| turns.ended >= turn)
    };
    let outcome = settle(shared, origin.session(), done, cap(shared, None)).await;
    let mut answer = Map::new();
    let result = match outcome {
        Outcome::Settled => "completed",
        Outcome::TimedOut => "timeout",
        Outcome::Interrupted => "interrupted",
    };
    answer.insert("result".to_owned(), json!(result));
    if outcome == Outcome::Settled {
        let message = read::last_turn(shared, target).await;
        let fitted = fit::head(&message, MAX_AGENT_PAYLOAD_CHARS);
        answer.insert("report".to_owned(), json!(fitted.text));
        if fitted.omitted > 0 {
            answer.insert("reportTruncated".to_owned(), json!(true));
        }
        if let Some(signal) = take_signal(shared, target) {
            answer.insert(
                "signal".to_owned(),
                json!({ "reason": signal.reason, "message": signal.message }),
            );
        }
    } else {
        let why = if outcome == Outcome::Interrupted {
            "The user wrote to you: answer them first."
        } else {
            "It is still working."
        };
        let note = format!(
            "{why} Collect its report later with {} and `targets` [\"{target}\"].",
            tool(origin, "wait_for_agents")
        );
        answer.insert("note".to_owned(), json!(note));
    }
    answer
}

/// `answer` with `more`'s fields added.
pub(super) fn merge(answer: &mut Value, more: Map<String, Value>) {
    if let Some(answer) = answer.as_object_mut() {
        answer.extend(more);
    }
}

/// `notify_orchestrator`: the signal is kept for the parent; a
/// `need_decision` or `blocked` one ends its wait at once.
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
    lock(&conversations.inner).signals.insert(
        session,
        Signal {
            reason: args.reason,
            message,
        },
    );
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
