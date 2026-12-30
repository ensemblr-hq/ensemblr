//! Opening conversations for an agent: `spawn_chat_tab`'s empty tab,
//! `start_conversation`'s sub-agent or peer, `start_review`'s reviewer.
//! Each is a Session of the caller's Workspace opened through
//! `sessions::open` with its lineage proven from the caller's own record
//! (`Lineage::spawned`), its modes inherited (phase 11), on the caller's
//! model unless it names one. The budgets, the confirmations and the
//! co-tenancy cap are the dispatcher's (Builder B).

use std::sync::Arc;

mod claim;
mod unattended;
pub(crate) use unattended::{UnattendedRoot, start_unattended, unattended_model};

use ensemblr_base::ThinkingLevel;
use ensemblr_control::args::conversation::{
    NEW_WORKTREE, SpawnChatTab, StartConversation, StartReview,
};
use ensemblr_control::{Envelope, Origin, OriginKind, Reply};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::worktree::WorktreeName;
use ensemblr_core::{HarnessId, SessionId, SessionRecord, WorkspaceId, WorktreeId};
use ensemblr_protocol::{Failure, Request};
use serde_json::{Value, json};

use super::scope::{self, Caller, denied, failed, invalid, tool};
use super::wait;
use crate::control::bridge::{self, StartedBy};
use crate::sessions::{self, Opened, Unpicked};
use crate::shared::Shared;
use crate::workspaces::children;

/// A review tab's name when the caller gives none.
const REVIEW: &str = "Review";

/// `spawn_chat_tab`: an empty tab, a sub-agent of the caller's on its
/// model, whose Harness starts with the first message
/// `start_conversation` sends into it.
///
/// `shared` holds the daemon, `origin` is the caller and `args` what it
/// asked for → `{chatTabId}`.
pub(super) async fn chat_tab(shared: &Arc<Shared>, origin: &Origin, args: SpawnChatTab) -> Reply {
    let caller = Caller::of(shared, origin)?;
    let workspace = scope::home(origin, None)?;
    let name = scope::title(args.title.as_deref());
    let opened = Opened {
        id: None,
        workspace,
        model: inherited(shared, &caller),
        harness: None,
        thinking: caller.thinking,
        modes: caller.modes,
        linked: Vec::new(),
        worktree: caller.worktree,
        lineage: caller.spawns(workspace, SpawnKind::Child),
        name,
        prompt: None,
        prompt_id: None,
        start: false,
        started_by: None,
        brief: None,
    };
    let feed = sessions::open(shared, opened)
        .await
        .map_err(|failure| failed(origin, &failure))?;
    Ok(json!({ "chatTabId": feed.id().to_string() }))
}

/// `start_conversation`: a sub-agent one level below the caller, or a peer
/// orchestrator; with `wait`, its first report too.
///
/// `shared` holds the daemon, `origin` is the caller and `args` what it
/// asked for → the conversation's ids, and where it works.
pub(super) async fn start(shared: &Arc<Shared>, origin: &Origin, args: StartConversation) -> Reply {
    sessions::check_agent_message(&Message::text(&args.prompt))
        .map_err(|failure| failed(origin, &failure))?;
    let caller = Caller::of(shared, origin)?;
    let workspace = scope::home(origin, args.workspace_id.as_deref())?;
    let peer = args.peer == Some(true);
    if peer && args.chat_tab_id.is_some() && caller.session.is_some() {
        return Err(invalid(
            "A tab you opened is your sub-agent's, so no peer starts in it. Leave out \
             `chatTabId` to start a peer, or leave out `peer`.",
        ));
    }
    let picked = pick(
        shared,
        origin,
        &caller,
        args.model.as_deref(),
        args.thinking_level.as_deref(),
    )?;
    let modes = modes(&caller, &args);
    let placed = place(shared, origin, &caller, workspace, &args).await?;
    let started_by = started_by(origin);
    let brief = started_by.as_ref().filter(|_| !peer).map(|by| {
        let spelling = ensemblr_policy::Spelling::of(picked.harness);
        bridge::brief(&by.title, spelling)
    });
    let prompt = if peer {
        format!("{}\n\n{}", peer_brief(origin, caller.session), args.prompt)
    } else {
        args.prompt
    };
    let title = scope::title(args.title.as_deref());
    let tab = args
        .chat_tab_id
        .as_deref()
        .map(scope::session_id)
        .transpose()?;
    let id = tab.unwrap_or_else(|| SessionId::from_uuid(uuid::Uuid::now_v7()));
    let waiting = (args.wait == Some(true)).then(|| wait::register(shared, id, origin));
    let prompt_id = waiting.as_ref().map(wait::PromptWait::prompt_id);
    if let Some(tab) = tab {
        let into = Tab {
            caller: &caller,
            workspace,
            picked: &picked,
            title,
            modes,
        };
        let claim = started_by.map(|by| bridge::Claim { by, brief });
        into_tab(shared, origin, tab, into, prompt, (claim, prompt_id)).await?;
    } else {
        let kind = if peer {
            SpawnKind::Peer
        } else {
            SpawnKind::Child
        };
        let opened = Opened {
            id: Some(id),
            workspace,
            harness: picked.harness_alone(),
            model: picked.model,
            thinking: picked.thinking,
            modes,
            linked: Vec::new(),
            worktree: placed.worktree,
            lineage: caller.spawns(workspace, kind),
            name: title,
            prompt: Some(Message::text(prompt)),
            prompt_id,
            start: true,
            started_by,
            brief,
        };
        if let Err(failure) = sessions::open(shared, opened).await {
            discard_cut(shared, workspace, placed.cut.as_ref()).await;
            return Err(failed(origin, &failure));
        }
    }
    let mut answer = json!({
        "chatTabId": id.to_string(),
        "agentSessionId": id.to_string(),
    });
    put_placement(shared, workspace, &placed, &mut answer);
    if let Some(waiting) = waiting {
        wait::merge(
            &mut answer,
            wait::prompt_report(shared, origin, &waiting).await,
        );
    }
    Ok(answer)
}

/// A child no agent works in is not left behind.
async fn discard_cut(shared: &Arc<Shared>, workspace: WorkspaceId, cut: Option<&children::Cut>) {
    let Some(cut) = cut else { return };
    if let Err(failure) = children::discard(shared, workspace, cut.summary.id).await {
        tracing::warn!(
            ?failure,
            "couldn't discard a child cut for a sub-agent that didn't open"
        );
    }
}

/// Adds where the sub-agent works, and what the cut left behind, to `answer`.
fn put_placement(shared: &Shared, workspace: WorkspaceId, placed: &Placed, answer: &mut Value) {
    if let Some(worktree) = placed.worktree {
        for (key, value) in super::super::worktree::placement(shared, workspace, worktree) {
            scope::put(answer, key, value);
        }
    }
    if let Some(cut) = &placed.cut {
        scope::put(answer, "rootUncommitted", json!(cut.root_uncommitted));
    }
}

/// Where a `start_conversation` opens its sub-agent: the worktree it
/// names, a new one it cuts, or the caller's own.
pub(super) struct Placed {
    pub(super) worktree: Option<WorktreeId>,
    /// What the cut made, when `worktree` was `"new"`.
    pub(super) cut: Option<children::Cut>,
}

/// Resolves `worktree` and `worktreeName` (ADR 0206). Only an Orchestrator at
/// depth 0 gets to name one; a sub-agent opens where its caller works.
pub(super) async fn place(
    shared: &Shared,
    origin: &Origin,
    caller: &Caller,
    workspace: WorkspaceId,
    args: &StartConversation,
) -> Result<Placed, Envelope> {
    let Some(asked) = args.worktree.as_deref().map(str::trim) else {
        if args.worktree_name.is_some() {
            return Err(invalid(
                "`worktreeName` goes with `worktree: \"new\"`. Leave it out, or pass both.",
            ));
        }
        return Ok(Placed {
            worktree: caller.worktree,
            cut: None,
        });
    };
    if args.chat_tab_id.is_some() {
        return Err(invalid(
            "A tab already has its worktree. Leave out `worktree` with `chatTabId`.",
        ));
    }
    if asked == NEW_WORKTREE {
        let name = args
            .worktree_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| {
                invalid("`worktree: \"new\"` needs a `worktreeName`, such as `parser`.")
            })?;
        let name = WorktreeName::new(name)
            .map_err(|problem| failed(origin, &Failure::InvalidName { problem }))?;
        let cut = children::cut(shared, workspace, name, caller.session)
            .await
            .map_err(|failure| failed(origin, &failure))?;
        return Ok(Placed {
            worktree: Some(cut.summary.id),
            cut: Some(cut),
        });
    }
    if args.worktree_name.is_some() {
        return Err(invalid(
            "`worktreeName` names a new worktree, so it goes with `worktree: \"new\"` only.",
        ));
    }
    let id = asked.parse::<WorktreeId>().map_err(|_| {
        invalid(format!(
            "`{asked}` isn't a worktree id. Pass `\"new\"` or an id from {}.",
            tool(origin, "list_worktrees")
        ))
    })?;
    let live = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .is_some_and(|entry| entry.workspace.live_children().any(|child| child.id == id));
    if !live {
        return Err(failed(origin, &Failure::WorktreeNotFound));
    }
    Ok(Placed {
        worktree: Some(id),
        cut: None,
    })
}

/// `start_review`: the Workspace's Review conversation over the caller's
/// change, a root of its own on the review model, sent the Review
/// action's prompt (phase 10). One per caller: a second call hands back
/// the first while it is open; a review may not open one (its spawn kind
/// is in the log, so a restart doesn't forget it).
///
/// `shared` holds the daemon, `origin` is the caller and `args` what it
/// asked for → the review's ids, and what to do next.
pub(super) async fn review(shared: &Arc<Shared>, origin: &Origin, args: StartReview) -> Reply {
    let caller = Caller::of(shared, origin)?;
    let workspace = scope::home(origin, args.workspace_id.as_deref())?;
    let started_by = started_by(origin);
    let shared_memory = crate::memory::on(shared).map_err(|failure| failed(origin, &failure))?;
    let for_task = origin.session().is_none() && started_by.is_some() && shared_memory;
    if let Some(existing) = open_review(shared, workspace, origin.session(), for_task) {
        if let Some(by) = &started_by
            && !shared.control.bridge.started.adopt(existing, by)
        {
            return Err(denied(
                "This review belongs to another Concierge Task. Close it before opening a new review.",
            ));
        }
        return Ok(reviewed(existing, true, &reused_message(origin)));
    }
    let (model, thinking) = review_model(shared, &caller);
    let name = scope::title(args.title.as_deref()).unwrap_or_else(|| REVIEW.to_owned());
    let opened = Opened {
        id: None,
        workspace,
        model: model.clone(),
        harness: None,
        thinking,
        modes: caller.modes,
        linked: Vec::new(),
        worktree: caller.worktree,
        lineage: review_lineage(&caller, workspace),
        name: Some(name),
        prompt: None,
        prompt_id: None,
        start: true,
        started_by: started_by.clone(),
        brief: None,
    };
    let feed = sessions::open(shared, opened)
        .await
        .map_err(|failure| failed(origin, &failure))?;
    let review = feed.id();
    let claim = started_by.as_ref().map(|by| bridge::Claim {
        by: by.clone(),
        brief: Some(bridge::brief(
            &by.title,
            ensemblr_policy::Spelling::of(feed.summary().harness),
        )),
    });
    if let Err(failure) = crate::review::send_action(
        shared,
        workspace,
        Some(review),
        None,
        PromptAction::Review,
        claim,
    )
    .await
    {
        let close = Request::CloseSession { session: review };
        if let Err(closing) = crate::ops::answer(shared, close).await {
            tracing::warn!(%review, ?closing, "couldn't close a review whose prompt failed");
        }
        if let Some(by) = &started_by {
            shared.control.bridge.started.forget_untold(review, by);
        }
        return Err(failed(origin, &failure));
    }
    let on = model.map_or_else(
        || "the default model".to_owned(),
        |model| format!("`{model}`"),
    );
    Ok(reviewed(review, false, &opened_message(origin, &on)))
}

/// What a caller reads after `start_review` opened a review on `on`: a
/// Concierge Task steers and waits on it; a Session also holds off writing.
fn opened_message(origin: &Origin, on: &str) -> String {
    if matches!(origin.kind, OriginKind::Concierge { .. }) {
        return format!(
            "Opened a review conversation on {on}. {}",
            concierge_review_handling(origin)
        );
    }
    let wait = tool(origin, "wait_for_agents");
    let follow_up = tool(origin, "send_follow_up");
    format!(
        "Opened a review conversation on {on}. It is an orchestrator of its own, not one of your \
         sub-agents: name it in `targets` of {wait} to wait for it. It reads the same worktree, so \
         hold off writing while it works. You stay the one who commits and owns the pull request; \
         send what it should fix back to it with {follow_up}."
    )
}

/// What a caller reads when `start_review` hands back the review still open:
/// a Concierge Task is told it now holds the review and how to wait on it,
/// steer it and merge.
fn reused_message(origin: &Origin) -> String {
    if matches!(origin.kind, OriginKind::Concierge { .. }) {
        return format!(
            "This Workspace's review is still open, and this Task now holds it. {}",
            concierge_review_handling(origin)
        );
    }
    format!(
        "This is the review you opened before; it's still open. Send it more to do with {}.",
        tool(origin, "send_follow_up")
    )
}

/// How a Concierge Task works with a review: wait on it, steer it, and merge
/// only when asked.
fn concierge_review_handling(origin: &Origin) -> String {
    let wait = tool(origin, "wait_for_agents");
    let follow_up = tool(origin, "send_follow_up");
    format!(
        "It is an orchestrator of its own: name it in `targets` of {wait} to wait for it, and \
         send what it should fix to it with {follow_up}. Merge only when the user asked you to."
    )
}

/// What `start_review` answers: `review`'s ids, whether it was `reused`, and
/// the `message` saying how to go on.
fn reviewed(review: SessionId, reused: bool, message: &str) -> Value {
    json!({
        "chatTabId": review.to_string(),
        "agentSessionId": review.to_string(),
        "reused": reused,
        "message": message,
    })
}

/// A review's lineage: the calling Session's own; the Concierge's, which
/// has none, a root of its own.
fn review_lineage(caller: &Caller, workspace: WorkspaceId) -> Lineage {
    if caller.session.is_some() {
        caller.spawns(workspace, SpawnKind::Review)
    } else {
        Lineage {
            spawn: Some(SpawnKind::Review),
            ..Lineage::ROOT
        }
    }
}

/// The review `caller` opened that is still open, if any; for the
/// Concierge (`None`), the one of `workspace` no Session opened. `for_task`
/// leaves out a review no Concierge Task started: with Shared memory on, the
/// user's own from Review Changes is one, which a Task must not take over.
fn open_review(
    shared: &Shared,
    workspace: WorkspaceId,
    caller: Option<SessionId>,
    for_task: bool,
) -> Option<SessionId> {
    let records = shared.state.records();
    let sessions = &records.workspaces.get(&workspace)?.workspace.sessions;
    sessions
        .iter()
        .find(|(id, record)| {
            !record.closed
                && record.lineage.parent == caller
                && record.lineage.spawn == Some(SpawnKind::Review)
                && (!for_task || shared.control.bridge.started.of(**id).is_some())
        })
        .map(|(id, _)| *id)
}

/// The review model and level: `app.models.reviewModel` while a Harness
/// here runs it, else the caller's own.
fn review_model(shared: &Shared, caller: &Caller) -> (Option<String>, Option<ThinkingLevel>) {
    let config = shared.state.user_config();
    let pinned = config.review_model.clone().filter(|model| {
        shared
            .sessions
            .harnesses
            .choose(Some(model), None, &config)
            .is_ok()
    });
    match pinned {
        Some(model) => (Some(model), config.review_thinking),
        None => (inherited(shared, caller), caller.thinking),
    }
}

/// The modes a spawn starts with: the caller's, which its sub-agents
/// inherit (phase 11), and the ones `args` state, which only the Concierge and
/// an automation run, having none of their own, may pass.
fn modes(caller: &Caller, args: &StartConversation) -> SessionModes {
    SessionModes {
        plan: caller.modes.plan || args.plan_mode == Some(true),
        afk: caller.modes.afk || args.afk_mode == Some(true),
    }
    .normalized()
}

/// The Concierge Task a Concierge Task token stands for; `None` for any
/// other caller.
fn started_by(origin: &Origin) -> Option<StartedBy> {
    match &origin.kind {
        OriginKind::Concierge { task, title, .. } => Some(StartedBy {
            task: task.clone(),
            title: title.clone(),
        }),
        OriginKind::Session { .. }
        | OriginKind::Terminal { .. }
        | OriginKind::Bridge
        | OriginKind::Automation { .. } => None,
    }
}

/// What a peer is told before its brief.
fn peer_brief(origin: &Origin, spawner: Option<SessionId>) -> String {
    let by = spawner.map_or_else(
        || "another agent of this Workspace".to_owned(),
        |session| format!("another agent of this Workspace (conversation `{session}`)"),
    );
    format!(
        "You were opened as a peer orchestrator by {by}. You share its worktree, and it is the one \
         who commits and owns the pull request: stay inside the files your brief names, check {diff} \
         before you take a file as free, and if your work collides with its own, say so with {follow} \
         to it rather than settling it yourself.",
        diff = tool(origin, "get_workspace_diff"),
        follow = tool(origin, "send_follow_up"),
    )
}

/// The model and level a spawn opens on.
#[derive(Debug, Clone)]
pub(crate) struct Picked {
    harness: HarnessId,
    model: Option<String>,
    thinking: Option<ThinkingLevel>,
}

impl Picked {
    /// The Harness to open on when no model is named, so the open takes that
    /// Harness's standard default and never config.json's frontier one.
    fn harness_alone(&self) -> Option<HarnessId> {
        self.model.is_none().then_some(self.harness)
    }
}

/// The model and level a spawn asked for, else the caller's (the
/// Concierge's or an automation run's, which have none: the Workspace's
/// default, never a frontier one, ADR 0124); a named model must run on the
/// caller's Harness unless delegating across Harnesses is on, and a named
/// level must be on the model's ladder.
fn pick(
    shared: &Shared,
    origin: &Origin,
    caller: &Caller,
    model: Option<&str>,
    level: Option<&str>,
) -> Result<Picked, Envelope> {
    let asked = model.map(str::trim).filter(|model| !model.is_empty());
    let concierge = matches!(
        origin.kind,
        OriginKind::Concierge { .. } | OriginKind::Automation { .. }
    );
    if asked.is_none() && caller.session.is_none() && !concierge {
        return Err(invalid(format!(
            "Name a `model`: you have none of your own to pass on. {} lists them.",
            tool(origin, "list_models")
        )));
    }
    let model = asked
        .map(str::to_owned)
        .or_else(|| inherited(shared, caller));
    let config = shared.state.user_config();
    let harnesses = &shared.sessions.harnesses;
    let choice = if concierge && asked.is_none() {
        harnesses
            .implicit(&config)
            .map_err(|unpicked| match unpicked {
                Unpicked::Unavailable(failure) => failed(origin, &failure),
                Unpicked::FrontierOnly(harness) => invalid(format!(
                    "Name a `model`: {} offers only frontier models, which no spawn takes by \
                     default. {} lists them.",
                    harness.word(),
                    tool(origin, "list_models")
                )),
            })?
    } else {
        harnesses
            .choose(model.as_deref(), None, &config)
            .map_err(|failure| failed(origin, &failure))?
    };
    if let (Some(own), Some(named)) = (caller.harness, asked)
        && choice.harness != own
        && !across(shared)
    {
        return Err(invalid(format!(
            "`{named}` runs on {}, but you run on {}, and delegating across Harnesses is off. Pick \
             one of your Harness's models from {}, or leave out `model` to pass on yours.",
            choice.harness.word(),
            own.word(),
            tool(origin, "list_models")
        )));
    }
    let thinking = match level.map(str::trim) {
        Some(word) => Some(on_ladder(shared, origin, &choice, word)?),
        None if asked.is_none() => caller.thinking,
        None => None,
    };
    Ok(Picked {
        harness: choice.harness,
        model: choice.model.or(model),
        thinking,
    })
}

/// The level `word` names, if `choice`'s model offers it.
fn on_ladder(
    shared: &Shared,
    origin: &Origin,
    choice: &sessions::Choice,
    word: &str,
) -> Result<ThinkingLevel, Envelope> {
    let ladder: Vec<ThinkingLevel> = shared
        .sessions
        .harnesses
        .models(choice.harness)
        .into_iter()
        .find(|entry| {
            Some(&entry.id) == choice.model.as_ref()
                || Some(&entry.id) == choice.harness_model.as_ref()
        })
        .map(|entry| entry.levels)
        .unwrap_or_default();
    let words = || {
        let words: Vec<&str> = ladder.iter().map(|level| level.word()).collect();
        words.join(", ")
    };
    match ThinkingLevel::from_word(word) {
        Some(level) if ladder.is_empty() || ladder.contains(&level) => Ok(level),
        _ if ladder.is_empty() => Err(invalid(format!(
            "`{word}` isn't a thinking level. {} gives each model's `thinkingLevels`.",
            tool(origin, "list_models")
        ))),
        _ => Err(invalid(format!(
            "The model doesn't take the thinking level `{word}`; it takes {}.",
            words()
        ))),
    }
}

/// The model a caller passes on when it names none: its own, or, when it
/// runs its Harness's default, that default, so the spawn stays on its
/// Harness.
fn inherited(shared: &Shared, caller: &Caller) -> Option<String> {
    caller.model.clone().or_else(|| {
        let harness = caller.harness?;
        shared
            .sessions
            .harnesses
            .models(harness)
            .into_iter()
            .find(|entry| entry.is_default)
            .map(|entry| entry.id)
    })
}

/// `app.models.allowCrossRuntimeDelegation`.
pub(super) fn across(shared: &Shared) -> bool {
    crate::user_config::resolved(shared)
        .into_iter()
        .find(|setting| setting.id == SettingId::AllowCrossRuntimeDelegation)
        .is_some_and(|setting| setting.value.as_bool() == Some(true))
}

/// What a spawn into an existing tab needs besides the tab.
struct Tab<'a> {
    caller: &'a Caller,
    workspace: WorkspaceId,
    picked: &'a Picked,
    title: Option<String>,
    modes: SessionModes,
}

/// The changes that put an empty tab on what a spawn asked for: each of the
/// model and thinking level in `picked` that differs from `record`'s, as
/// requests on `tab`.
fn asked_changes(tab: SessionId, record: &SessionRecord, picked: &Picked) -> Vec<Request> {
    let mut changes = Vec::new();
    if picked.model.is_some() && picked.model != record.model {
        changes.push(Request::SetSessionModel {
            session: tab,
            model: picked.model.clone(),
        });
    }
    if picked.thinking.is_some() && picked.thinking != record.thinking {
        changes.push(Request::SetSessionThinking {
            session: tab,
            thinking: picked.thinking,
        });
    }
    changes
}

/// The change that turns on the mode of `asked` that `now` doesn't have on;
/// `None` for none. A mode the tab already has stays on unless the other,
/// which excludes it, is asked for.
fn asked_mode(now: SessionModes, asked: SessionModes) -> Option<ModeChange> {
    if asked.plan && !now.plan {
        Some(ModeChange::Plan(true))
    } else if asked.afk && !now.afk {
        Some(ModeChange::Afk(true))
    } else {
        None
    }
}

/// The record of `tab`, which `origin` asks to start as `into` says; a
/// refusal unless it is an open tab of that Workspace that `into`'s caller
/// opened and nobody has used.
async fn empty_tab(
    shared: &Arc<Shared>,
    origin: &Origin,
    tab: SessionId,
    into: &Tab<'_>,
) -> Result<SessionRecord, Envelope> {
    let (workspace, record) = scope::recorded(shared, origin, tab)?;
    let ours = match into.caller.session {
        Some(caller) => record.lineage.is_child_of(caller),
        None => record.lineage.parent.is_none() && record.lineage.spawn == Some(SpawnKind::Peer),
    };
    let fresh = shared.sessions.commands(tab).is_none()
        && sessions::unused(shared, tab)
            .await
            .map_err(|failure| failed(origin, &failure))?;
    if workspace != into.workspace || record.closed || !ours || !fresh {
        return Err(denied(format!(
            "`{tab}` isn't an empty tab you opened with {}. Leave out `chatTabId` to open a new one.",
            tool(origin, "spawn_chat_tab")
        )));
    }
    Ok(record)
}

/// Starts a conversation in an empty tab the caller opened with
/// `spawn_chat_tab`: on the model, level and modes asked for, named as asked.
/// A Concierge Task's `claim` goes with the message, and a tab another Task
/// holds is refused before anything about it changes. All of it holds before
/// the Harness starts, so a start that fails leaves a tab to try again in.
///
/// `origin` is the caller, `into` what it asked of the tab, `prompt` the
/// first message and `carried` what goes with it: the claim, and the prompt id
/// a waiting caller registered. Claims the tab before checking freshness and
/// holds it through actor acceptance.
async fn into_tab(
    shared: &Arc<Shared>,
    origin: &Origin,
    tab: SessionId,
    into: Tab<'_>,
    prompt: String,
    (claim, prompt_id): (Option<bridge::Claim>, Option<PromptId>),
) -> Result<(), Envelope> {
    let _claimed = claim::Claim::take(shared, tab)?;
    let record = empty_tab(shared, origin, tab, &into).await?;
    if let Some(claim) = &claim
        && !shared.control.bridge.started.open_to(tab, &claim.by)
    {
        return Err(denied(format!(
            "`{tab}` belongs to another Concierge Task. Leave out `chatTabId` to open a new one."
        )));
    }
    let changes = asked_changes(tab, &record, into.picked);
    for change in changes {
        sessions::handle(shared, change)
            .await
            .map_err(|failure| failed(origin, &failure))?;
    }
    if let Some(title) = &into.title {
        super::rename_tab(shared, into.workspace, tab, title)
            .map_err(|failure| failed(origin, &failure))?;
    }
    if let Some(change) = asked_mode(record.modes, into.modes) {
        sessions::modes::set(shared, tab, change)
            .await
            .map_err(|failure| failed(origin, &failure))?;
    }
    let prompt = Message::text(prompt);
    sessions::send_agent_prompt(shared, tab, prompt, SendHow::Auto, claim, prompt_id)
        .await
        .map_err(|failure| failed(origin, &failure))?;
    Ok(())
}
