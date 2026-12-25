//! Plan Mode and AFK per Session (phase 11, Builder B; GLOSSARY): the
//! toggles, recorded as `ModeEvent`s on the Workspace's Subject so another
//! Machine has them (Q6); turning one on turns the other off; turning Plan
//! Mode off while a plan waits dismisses the review. The gate reads each
//! Session's [`Modes`] snapshot, kept current on every event, never the
//! records' lock (ADR 0108's hot path).
//!
//! It also gathers each turn's preamble facts ([`preamble`]), steers a mode
//! switched on mid-turn into the turn that runs ([`tell_turn`]), and
//! refuses a message while a plan waits ([`check_send`]). [`note`] records what a
//! request decided (a mode change, a plan's decision) in the Session's
//! timeline, through its actor when one runs.

mod note;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_core::config::spec::SettingId;
use ensemblr_core::control::{Delegation, Lineage};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::SendHow;
use ensemblr_core::forge::{Forge, ForgeRepo};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::{ModeChange, ModeEvent, SessionModes, apply_mode_change};
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::plan::{PlanDecision, PlanState};
use ensemblr_core::queue::QueueSettings;
use ensemblr_core::review::prompts::Carried;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_policy::brief::{
    BriefFacts, ForkBrief, Mechanism, Upstream, WorktreeBrief, afk_block, delivery_block,
    fork_block, linked_block, plan_block, refinement_block, switched_block,
};
use ensemblr_policy::{Role, Spelling};
use ensemblr_protocol::{AgentFailure, AgentResponse, Failure, NewSession, Response};
use ensemblr_update::daemon::Admitted;

pub(crate) use self::note::{note, note_locked};
use super::actor::Command;
use crate::integrations::tracker::TrackerAccounts as _;
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces::{self, carried::carried};

/// The gate's snapshot of every running Session's moment.
#[derive(Debug, Default)]
pub(crate) struct Modes {
    /// Each running Session's facts, replaced whole on a change, so the
    /// gate holds one without a lock.
    sessions: Mutex<HashMap<SessionId, Arc<Facts>>>,
    /// The tools each Session's MCP servers annotate read-only, as its
    /// Harness last reported them ([`Modes::annotate`]): kept apart from
    /// `sessions`, which [`read_facts`] builds anew on every change.
    annotated: Mutex<HashMap<SessionId, Vec<String>>>,
}

/// What the gate and the inhibitor read about one running Session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    /// Its modes.
    pub(crate) modes: SessionModes,
    /// Its plan waits for the user's review.
    pub(crate) plan_pending: bool,
    /// Its Workspace's Permission mode, as its last turn started: the
    /// prompt path reads it live.
    pub(crate) mode: PermissionMode,
    /// Its Harness.
    pub(crate) harness: HarnessId,
    /// The tools the user vouched for as read-only, for its Harness.
    pub(crate) trusted: Vec<String>,
    /// The `mcp__<server>__<tool>` names its MCP servers annotate read-only
    /// and not destructive.
    pub(crate) annotated: Vec<String>,
    /// The compute queue's settings.
    pub(crate) queue: QueueSettings,
    /// Its linked directories.
    pub(crate) linked: Vec<PathBuf>,
    /// A turn or background work runs.
    pub(crate) running: bool,
    /// Its role, from its recorded lineage (phase 12).
    pub(crate) role: Role,
    /// How it delegates, pinned when it opened (phase 12).
    pub(crate) mechanism: Mechanism,
    /// Its Connectors set to Ask first or Off (ADR 0145).
    pub(crate) connectors: Vec<ensemblr_core::connector::ConnectorRule>,
}

impl Modes {
    /// `session`'s facts, if it runs.
    pub(crate) fn facts(&self, session: SessionId) -> Option<Arc<Facts>> {
        lock(&self.sessions).get(&session).cloned()
    }

    /// `session` runs, with `facts`, whose annotated tools are the ones its
    /// Harness last reported, read under the lock [`Modes::annotate`] holds,
    /// so a report can't be lost to facts read before it.
    pub(crate) fn put(&self, session: SessionId, facts: Facts) {
        let annotated = lock(&self.annotated);
        let facts = Facts {
            annotated: annotated.get(&session).cloned().unwrap_or_default(),
            ..facts
        };
        lock(&self.sessions).insert(session, Arc::new(facts));
    }

    /// Changes `session`'s facts as `change` says, if it runs.
    pub(crate) fn change(&self, session: SessionId, change: impl FnOnce(&mut Facts)) {
        let mut sessions = lock(&self.sessions);
        if let Some(facts) = sessions.get_mut(&session) {
            change(Arc::make_mut(facts));
        }
    }

    /// `session` doesn't run any more.
    pub(crate) fn forget(&self, session: SessionId) {
        lock(&self.sessions).remove(&session);
        lock(&self.annotated).remove(&session);
    }

    /// `session`'s Harness reported `tools` as the ones its MCP servers
    /// annotate read-only: they replace what it said before, in its facts
    /// too.
    pub(crate) fn annotate(&self, session: SessionId, tools: Vec<String>) {
        let mut annotated = lock(&self.annotated);
        self.change(session, |facts| facts.annotated.clone_from(&tools));
        annotated.insert(session, tools);
    }

    /// The tools `session`'s MCP servers annotate read-only, as its Harness
    /// last reported them; none before it did.
    fn annotated(&self, session: SessionId) -> Vec<String> {
        lock(&self.annotated)
            .get(&session)
            .cloned()
            .unwrap_or_default()
    }

    /// The count of Sessions with a turn or background work active on this Machine.
    pub(crate) fn running_turns(&self) -> usize {
        lock(&self.sessions)
            .values()
            .filter(|facts| facts.running)
            .count()
    }

    /// Whether running work should hold the sleep inhibitor under
    /// `caffeinate` or AFK (phase 11 Q16 and ADR 0210).
    pub(crate) fn inhibits(&self, caffeinate: bool) -> bool {
        lock(&self.sessions)
            .values()
            .any(|facts| facts.running && (caffeinate || facts.modes.afk))
    }
}

/// `session`'s facts as its record, its Workspace and config.json have
/// them now. `None` for a Session that isn't recorded. Codex has no list of
/// trusted read-only tools (Q14).
pub(crate) fn read_facts(shared: &Shared, session: SessionId) -> Option<Facts> {
    let (modes, plan_pending, harness, mode, lineage) = {
        let records = shared.state.records();
        let (entry, record) = records.session(session)?;
        let mode = super::mode_of(shared, &records, entry);
        let pending = super::plan_pending(record);
        (record.modes, pending, record.harness, mode, record.lineage)
    };
    let policy = shared.state.user_config().policy;
    let trusted = match harness {
        HarnessId::Pi => policy.pi_read_only_tools,
        HarnessId::ClaudeCode | HarnessId::Fake => policy.claude_read_only_tools,
        HarnessId::Codex => Vec::new(),
    };
    Some(Facts {
        modes,
        plan_pending,
        mode,
        harness,
        trusted,
        annotated: shared.agent.modes.annotated(session),
        queue: policy.compute_queue,
        linked: crate::links::dirs(shared, session),
        running: false,
        role: role_of(&lineage),
        mechanism: match lineage.delegation {
            Delegation::Ensemblr => Mechanism::Ensemblr,
            Delegation::Native => Mechanism::Native,
        },
        connectors: crate::connectors::rules(shared, session, harness),
    })
}

/// What a brief says of a Session's repositories and commits.
#[derive(Default)]
struct Repositories {
    /// The one its review remote is on.
    own: Option<ForgeRepo>,
    /// The one its `upstream` remote is on.
    upstream: Option<ForgeRepo>,
    /// The other repository's request whose commits its branch carries.
    carried: Option<Carried>,
    unverified: bool,
}

impl Repositories {
    /// The forge the Workspace reviews on, if it has one.
    fn forge(&self) -> Option<Forge> {
        self.own.as_ref().map(|own| own.forge)
    }

    /// The fork's part of the brief.
    fn fork(&self) -> ForkBrief<'_> {
        let upstream = self
            .own
            .as_ref()
            .zip(self.upstream.as_ref())
            .filter(|(own, parent)| {
                own.forge != parent.forge
                    || !own.host.eq_ignore_ascii_case(&parent.host)
                    || !own.path.eq_ignore_ascii_case(&parent.path)
            })
            .map(|(own, parent)| Upstream {
                own: own.prompt_argument(),
                parent: parent.prompt_argument(),
            });
        ForkBrief {
            upstream,
            carried: self.carried.as_ref(),
            unverified: self.unverified,
        }
    }
}

/// The repositories of `session`'s Workspace, read from its checkout with no
/// network. The forge is the one the review remote's address names under the
/// Workspace's `git.forge` setting, as review reads it (ADR 0239), not the
/// Project's `origin`. A part that can't be read is left out.
async fn repositories(shared: &Shared, session: SessionId) -> Repositories {
    let found = {
        let records = shared.state.records();
        records.session(session).and_then(|(entry, _)| {
            let project = records.projects.get(&entry.workspace.project)?;
            Some((
                entry.workspace.id,
                entry.workspace.branch.clone(),
                entry.workspace.base.clone(),
                match &entry.workspace.source {
                    ensemblr_core::Source::PullRequest { from: Some(_), .. } => {
                        entry.workspace.source.clone()
                    }
                    _ => ensemblr_core::Source::DefaultBranch,
                },
                entry.place.path.clone(),
                project.place.path.clone(),
            ))
        })
    };
    let Some((id, branch, base, source, worktree, root)) = found else {
        return Repositories::default();
    };
    let Ok(layers) = crate::settings::workspace_layers(shared, id) else {
        return Repositories::default();
    };
    let remote = ensemblr_core::layers::remote(&layers.layers());
    let setting = ensemblr_core::layers::forge(&layers.layers()).0;
    let read_root = root.clone();
    let Ok((url, parent_url, carried)) = tokio::task::spawn_blocking(move || {
        (
            remote_url(&read_root, &remote),
            remote_url(&read_root, "upstream"),
            carried(
                &worktree,
                (&remote, base.as_ref()),
                &source,
                &format!("refs/heads/{branch}"),
            ),
        )
    })
    .await
    else {
        return Repositories::default();
    };
    let own = match url.as_deref() {
        Some(url) => crate::forge::own_repository(shared, &root, url, setting).await,
        None => None,
    };
    Repositories {
        unverified: url.is_some() && own.is_none(),
        own,
        upstream: parent_url.and_then(|url| crate::forge::classify_url(shared, &url, setting)),
        carried,
    }
}

/// The fetch address of `remote` in the checkout at `root`; `None` when it
/// has none or the checkout isn't readable.
fn remote_url(root: &std::path::Path, remote: &str) -> Option<String> {
    let repo = crate::git::read::open(root).ok()?;
    let found = repo.find_remote(remote).ok()?;
    let url = found.url(gix::remote::Direction::Fetch)?;
    Some(url.to_bstring().to_string())
}

/// The role a Session with `lineage` plays (phase 12): a root at depth 0,
/// a manager at depth 1 with a proven root, a leaf otherwise, as
/// `ensemblr_control::Origin::role` reads a caller.
#[must_use]
pub(crate) const fn role_of(lineage: &Lineage) -> Role {
    match (lineage.depth, lineage.root) {
        (0, _) => Role::Root,
        (1, Some(_)) => Role::Manager,
        _ => Role::Leaf,
    }
}

/// The per-turn blocks of `session`'s brief as they stand, for the
/// control layer's `getSessionBrief` (phase 12): what the preamble would
/// say about its modes and links, without spending the once-only notes
/// (an approved plan, a restore). `None` for a Session that isn't
/// recorded.
pub(crate) async fn brief(shared: &Shared, session: SessionId) -> Option<Brief> {
    let facts = read_facts(shared, session)?;
    let plan = crate::plans::reached(shared, session);
    let repositories = repositories(shared, session).await;
    let brief = BriefFacts {
        modes: facts.modes,
        role: facts.role,
        spelling: Spelling::of(facts.harness),
        mechanism: facts.mechanism,
        plan: plan.as_ref(),
        approved: None,
        linked: &facts.linked,
        restored: None,
        worktree: WorktreeBrief::default(),
        forge: repositories.forge(),
        fork: repositories.fork(),
        continued: None,
        mismatch: None,
    };
    let joined = |blocks: &[Option<String>]| {
        let said: Vec<String> = blocks.iter().flatten().cloned().collect();
        (!said.is_empty()).then(|| said.join("\n\n"))
    };
    Some(Brief {
        upkeep: joined(&[plan_block(&brief), linked_block(&brief), fork_block(&brief)]),
        refinement: refinement_block(&brief),
        afk: joined(&[afk_block(&brief), delivery_block(&brief)]),
    })
}

/// A Session's per-turn blocks, each `None` when it has nothing to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Brief {
    /// Plan Mode, linked directories and the fork's repository and history instructions.
    pub(crate) upkeep: Option<String>,
    /// The refinement's, while its plan is sent back.
    pub(crate) refinement: Option<String>,
    /// AFK's directive and its delivery loop.
    pub(crate) afk: Option<String>,
}

/// `SetSessionModes` → `Agent(Modes)`: records the change, updates the
/// summary's `modes` and the gate's snapshot, and notes it in the
/// timeline; dismisses a plan that waits or is being refined, so neither
/// its review bar nor its refinement outlives Plan Mode.
///
/// Every change that gets this far turns Plan Mode off, or turns it on from
/// off (the modes exclude each other), so an open plan never survives one:
/// on, it can only be one an older daemon left behind when Plan Mode went
/// off, and the new planning starts clean. A plan being handed off is left
/// to the hand-off, which decides it.
///
/// The record is read and changed under `Plans::serial`, so a submission
/// that is saving its plan finishes first and is dismissed here. Refused
/// while a Move holds the Workspace, whose package already has the modes.
///
/// # Errors
///
/// `unknown_session`, `session_closed`, a Move's `moving`, or what
/// recording fails with.
pub(crate) async fn set(
    shared: &Arc<Shared>,
    session: SessionId,
    change: ModeChange,
) -> Result<Response, Failure> {
    let (record, modes, entries, waiting) = {
        let _serial = shared.agent.plans.serial();
        let (workspace, record) = super::recorded(shared, session)?;
        if record.closed {
            return Err(Failure::SessionClosed { session });
        }
        shared.state.refuse_if_held(workspace)?;
        let modes = apply_mode_change(record.modes, change);
        if modes == record.modes {
            return Ok(Response::Agent(AgentResponse::Modes { modes }));
        }
        let mut entries = vec![EntryKind::Notice {
            notice: SessionNotice::ModesChanged {
                modes,
                before: record.modes,
            },
            detail: None,
        }];
        let state = record
            .plan
            .as_ref()
            .map(|plan| plan.state)
            .filter(|_| !shared.agent.plans.handing_off(session));
        let waiting = state == Some(PlanState::Pending);
        let dropped = waiting || state == Some(PlanState::Refining);
        let mut events = vec![ModeEvent::ModesChanged { session, modes }];
        if dropped {
            let decision = PlanDecision::Dismissed;
            events.push(ModeEvent::PlanDecided { session, decision });
            entries.push(EntryKind::PlanDecided { decision });
        }
        let events: Vec<WorkspaceEvent> = events.into_iter().map(WorkspaceEvent::Mode).collect();
        workspaces::record_events(shared, workspace, &events, |_| Ok(()))?;
        shared.agent.plans.changed_while_handing_off(session);
        (record, modes, entries, waiting)
    };
    if modes.afk != record.modes.afk {
        super::actor::continue_at::afk_changed(shared, session).await;
    }
    note(shared, session, entries).await;
    if waiting {
        drain(shared, session).await;
    }
    if (modes.afk && !record.modes.afk) || (modes.plan && !record.modes.plan) {
        tell_turn(shared, session).await;
    }
    Ok(Response::Agent(AgentResponse::Modes { modes }))
}

/// `session`'s plan stopped waiting without a turn of its own: its actor,
/// if one runs, starts the message its queue held back meanwhile.
pub(crate) async fn drain(shared: &Shared, session: SessionId) {
    if let Some(commands) = shared.sessions.commands(session) {
        // An actor that stopped meanwhile has no queue to start.
        let _stopped = commands.send(Command::Drain).await;
    }
}

/// A mode was switched on: `session`'s actor, if one runs, steers the
/// mode's blocks into the turn it runs, so a run the user left mid-turn
/// carries on under it rather than finishing without it (the gate already
/// reads the change live).
async fn tell_turn(shared: &Shared, session: SessionId) {
    let Some(commands) = shared.sessions.commands(session) else {
        return;
    };
    let Some(facts) = read_facts(shared, session) else {
        return;
    };
    let repositories = repositories(shared, session).await;
    let brief = BriefFacts {
        modes: facts.modes,
        role: facts.role,
        spelling: Spelling::of(facts.harness),
        mechanism: facts.mechanism,
        plan: None,
        approved: None,
        linked: &[],
        restored: None,
        worktree: WorktreeBrief::default(),
        forge: repositories.forge(),
        fork: repositories.fork(),
        continued: None,
        mismatch: None,
    };
    let Some(text) = switched_block(&brief) else {
        return;
    };
    // An actor that stopped meanwhile has no turn to tell.
    let _stopped = super::command(session, &commands, |done| Command::Brief { text, done }).await;
}

/// Before a message is delivered: `plan_review_pending` while the
/// Session's plan waits for the user.
///
/// # Errors
///
/// `agent` `plan_review_pending`.
pub(crate) fn check_send(shared: &Shared, session: SessionId) -> Result<(), Failure> {
    let waiting = shared
        .state
        .records()
        .session(session)
        .is_some_and(|(_, record)| super::plan_pending(record));
    if waiting {
        return Err(Failure::Agent(AgentFailure::PlanReviewPending { session }));
    }
    Ok(())
}

/// Reads `session`'s facts and hands them to the gate, with a turn
/// `running` or not, under `Plans::serial`: a mode change records and
/// publishes under it too, so facts read before it can't overwrite it and
/// leave the gate a stale Plan Mode for the rest of a turn.
pub(super) fn publish_facts(shared: &Shared, session: SessionId, running: bool) -> Option<Facts> {
    let _serial = shared.agent.plans.serial();
    let facts = Facts {
        running,
        ..read_facts(shared, session)?
    };
    shared.agent.modes.put(session, facts.clone());
    Some(facts)
}

/// Refreshes the facts for `session`'s new turn and updates the sleep inhibitor.
pub(super) fn starting_turn(shared: &Shared, session: SessionId) -> Option<Facts> {
    let facts = publish_facts(shared, session, true);
    crate::power::update(shared);
    facts
}

/// A turn's preamble, and whether it carries the approved plan's block.
#[derive(Debug, Default)]
pub(crate) struct Preamble {
    /// What goes before the prompt; `None` when there is nothing to say,
    /// so the turn's text is the prompt alone.
    pub(crate) text: Option<String>,
    /// It tells the agent to implement an approved plan: the turn spends
    /// that approval once it reaches the Harness (`crate::plans::delivered`).
    pub(crate) approval: bool,
    /// The Workspace whose Continue note this turn carries: the turn marks
    /// the Session told once it reaches the Harness
    /// (`crate::continued::Continued::told`).
    pub(crate) continued: Option<WorkspaceId>,
}

/// The preamble of `session`'s next turn, from its modes, role, plan,
/// linked directories (`crate::links::dirs`) and a restore's note
/// (`crate::checkpoints::take_restored`), through
/// `ensemblr_policy::brief::preamble`.
///
/// The turn starts here, so the gate's snapshot is read again (the
/// Permission mode, the trust lists, the links) and the inhibitor hears
/// that a turn runs. The approved plan's block goes to the turn
/// `crate::plans::approved_for` names: Approve's own prompt while it waits,
/// else the next turn, and never while Plan Mode is on again, which leaves
/// the approval for a later turn.
pub(crate) async fn preamble(
    shared: &Shared,
    session: SessionId,
    prompt: Option<PromptId>,
) -> Preamble {
    let Some(facts) = starting_turn(shared, session) else {
        return Preamble::default();
    };
    let plan = crate::plans::reached(shared, session);
    let approved = crate::plans::approved_for(shared, session, prompt)
        .map(|path| crate::plans::reached_path(shared, session, &path));
    let gathered = super::child_notes::gather(shared, session);
    let merged = gathered.merged_briefs();
    let worktree = gathered.brief(&merged);
    let branch_notes =
        crate::continued::notes(shared, session, facts.role, worktree.child.is_none());
    let repositories = repositories(shared, session).await;
    let brief = BriefFacts {
        modes: facts.modes,
        role: facts.role,
        spelling: Spelling::of(facts.harness),
        mechanism: facts.mechanism,
        plan: plan.as_ref(),
        approved: approved.as_deref(),
        linked: &facts.linked,
        restored: crate::checkpoints::take_restored(shared, session),
        worktree,
        forge: repositories.forge(),
        fork: repositories.fork(),
        continued: branch_notes.continued(),
        mismatch: branch_notes.mismatch(),
    };
    let approval = ensemblr_policy::brief::approved_block(&brief).is_some();
    let preamble = crate::integrations::tracker::TrackerRegistry.directive(
        shared,
        session,
        &brief,
        ensemblr_policy::brief::preamble(&brief),
    );
    Preamble {
        text: on_request(shared, &brief, preamble),
        approval,
        continued: branch_notes.workspace,
    }
}

/// `preamble` with "When asked"'s block after it, when the user set
/// `app.models.delegationInitiative` to `on-request` and `brief` holds
/// it (a root, not AFK).
fn on_request(shared: &Shared, brief: &BriefFacts<'_>, preamble: Option<String>) -> Option<String> {
    let asked_only = crate::user_config::resolved(shared)
        .into_iter()
        .find(|setting| setting.id == SettingId::DelegationInitiative)
        .is_some_and(|setting| setting.value.as_str() == Some("on-request"));
    let Some(block) = asked_only
        .then(|| ensemblr_policy::brief::on_request_block(brief))
        .flatten()
    else {
        return preamble;
    };
    Some(match preamble {
        Some(preamble) => format!("{preamble}\n\n{block}"),
        None => block,
    })
}

/// Sends `session` `message` as its prompt `prompt`, as the user's Queue
/// would (`SendMessage`): Approve's turn, which starts now, or after a turn
/// a queued message started first, since the review it consumed can't be
/// answered again. The approved plan's block goes with `prompt` while it
/// is on its way or waits in the queue (`crate::plans::approved_for`).
pub(crate) async fn send(
    shared: &Arc<Shared>,
    session: SessionId,
    message: Message,
    prompt: PromptId,
) -> Result<Response, Failure> {
    super::open::send(shared, session, message, (SendHow::Queue, Some(prompt))).await
}

/// Approve's checks before it consumes the review, so what would refuse
/// its turn leaves the plan waiting instead: `message` is one a send
/// takes and no goal command (which would answer without a turn, and the
/// approved plan with it), prompts are admitted (no update is under way),
/// and `session`'s Harness runs, started if it doesn't. The admission it
/// returns, held until the send, keeps an update from starting between.
///
/// # Errors
///
/// What a send refuses `message` with, `unsupported` for a goal command,
/// `update_in_progress`, or what starting the Harness fails with.
pub(crate) async fn ready(
    shared: &Arc<Shared>,
    session: SessionId,
    message: &Message,
) -> Result<Admitted, Failure> {
    super::open::checked(message)?;
    super::open::check_agent_message(message)?;
    let admitted = shared.updates.admit().ok_or(Failure::UpdateInProgress)?;
    super::open::running(shared, session).await?;
    Ok(admitted)
}

/// Opens a Session as `StartSession` does, on `harness`'s own default
/// model when `new` names none: Hand off's.
pub(crate) async fn open(
    shared: &Arc<Shared>,
    new: NewSession,
    harness: HarnessId,
) -> Result<Response, Failure> {
    super::open::start_on(shared, new, Some(harness)).await
}

#[cfg(test)]
mod tests {
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::permission::PermissionMode;
    use ensemblr_core::queue::QueueSettings;
    use ensemblr_core::{HarnessId, SessionId};

    use ensemblr_core::control::{Lineage, SpawnKind};
    use ensemblr_policy::Role;
    use ensemblr_policy::brief::Mechanism;

    use super::{Facts, Modes, role_of};

    /// Repositories with equal paths on different hosts need a full target.
    #[test]
    fn gitlab_briefs_keep_the_host_of_the_own_repository() {
        use ensemblr_core::forge::{Forge, ForgeRepo};
        let repositories = super::Repositories {
            own: Some(ForgeRepo::new(
                Forge::Gitlab,
                "git.example.test",
                "group/sub/app",
            )),
            upstream: Some(ForgeRepo::new(
                Forge::Gitlab,
                "other.example.test",
                "group/sub/app",
            )),
            ..super::Repositories::default()
        };
        assert_eq!(
            repositories.fork().upstream.unwrap().own,
            "https://git.example.test/group/sub/app"
        );
    }

    fn facts(afk: bool, running: bool) -> Facts {
        Facts {
            modes: SessionModes { plan: false, afk },
            plan_pending: false,
            mode: PermissionMode::WorkspaceTrusted,
            harness: HarnessId::Fake,
            trusted: Vec::new(),
            annotated: Vec::new(),
            queue: QueueSettings::default(),
            linked: Vec::new(),
            running,
            role: Role::Root,
            mechanism: Mechanism::Ensemblr,
            connectors: Vec::new(),
        }
    }

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn the_inhibitor_follows_running_turns_and_afk() {
        let modes = Modes::default();
        modes.put(id(1), facts(false, true));
        modes.put(id(2), facts(true, false));

        assert!(!modes.inhibits(false), "nothing AFK runs");
        assert!(modes.inhibits(true), "a turn runs and caffeinate is on");
        modes.change(id(2), |facts| facts.running = true);
        assert!(modes.inhibits(false), "an AFK turn runs");
        modes.forget(id(2));
        assert!(!modes.inhibits(false));
        assert!(modes.facts(id(2)).is_none());
    }

    #[test]
    fn a_change_replaces_the_facts_the_gate_holds() {
        let modes = Modes::default();
        modes.put(id(1), facts(false, false));
        let held = modes.facts(id(1)).unwrap();

        modes.change(id(1), |facts| facts.modes.afk = true);

        assert!(
            !held.modes.afk,
            "what the gate holds doesn't change under it"
        );
        assert!(modes.facts(id(1)).unwrap().modes.afk);
    }

    #[test]
    fn a_sessions_role_comes_from_its_lineage() {
        let root = id(1);
        let manager = Lineage::spawned(root, Some(&Lineage::ROOT), true, SpawnKind::Child);
        let leaf = Lineage::spawned(id(2), Some(&manager), true, SpawnKind::Child);
        let unproven = Lineage::spawned(id(2), None, true, SpawnKind::Child);
        let peer = Lineage::spawned(root, None, true, SpawnKind::Peer);

        assert_eq!(role_of(&Lineage::ROOT), Role::Root);
        assert_eq!(role_of(&manager), Role::Manager);
        assert_eq!(role_of(&leaf), Role::Leaf);
        assert_eq!(role_of(&unproven), Role::Leaf);
        assert_eq!(role_of(&peer), Role::Root);
    }
    /// A blocked history read leaves the only runtime worker free and reaches the brief.
    #[tokio::test(flavor = "current_thread")]
    async fn a_brief_reads_history_without_holding_the_runtime_worker() {
        use crate::control::ops::workspace::tests::fixture::Fixture;
        use crate::workspaces::carried::HISTORY_PAUSE;
        use ensemblr_core::{BranchName, ForkHead, Source};
        let fixture = Fixture::new().await;
        let origin = fixture.root(SessionModes::OFF);
        let ensemblr_control::OriginKind::Session { session, .. } = origin.kind else {
            panic!("session");
        };
        let mut command = crate::spawn::script(
            &fixture.shared.config,
            "git -c user.name=Test -c user.email=test@example.com commit --quiet --allow-empty -m carried",
        );
        assert!(
            command
                .current_dir(&fixture.worktree)
                .status()
                .await
                .unwrap()
                .success()
        );
        let repo = crate::git::read::open(&fixture.worktree).unwrap();
        let commit = crate::git::read::resolve(&repo, "HEAD")
            .unwrap()
            .to_string()
            .parse()
            .unwrap();
        fixture
            .shared
            .state
            .records_mut()
            .workspaces
            .get_mut(&fixture.workspace)
            .unwrap()
            .workspace
            .source = Source::PullRequest {
            number: 4,
            title: "Parent".to_owned(),
            url: "https://github.com/parent/demo/pull/4".to_owned(),
            head: BranchName::new("main").unwrap(),
            from: Some(ForkHead {
                repository: Some("parent/demo".to_owned()),
                commit,
            }),
        };
        let (entered, waiting) = tokio::sync::oneshot::channel();
        let (release, held) = std::sync::mpsc::channel();
        HISTORY_PAUSE
            .lock()
            .unwrap()
            .insert(fixture.worktree.clone(), (entered, held));
        let shared = fixture.shared.clone();
        let brief = tokio::spawn(async move { super::preamble(&shared, session, None).await });
        tokio::time::timeout(std::time::Duration::from_secs(2), waiting)
            .await
            .unwrap()
            .unwrap();
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            tokio::spawn(async { tokio::task::yield_now().await }),
        )
        .await
        .unwrap()
        .unwrap();
        release.send(()).unwrap();
        assert!(
            brief
                .await
                .unwrap()
                .text
                .unwrap()
                .contains("never rebase or squash")
        );
    }
}
