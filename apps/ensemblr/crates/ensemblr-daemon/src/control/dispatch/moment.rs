//! What `decide` reads about a call besides the table: the feature flags,
//! resolved; the caller's [`Moment`] (its Session's Plan Mode and AFK from
//! phase 11's snapshot, its Workspace's Permission mode as it is now); and
//! the [`OpFacts`] its arguments and the records say.

use ensemblr_control::args::conversation;
use ensemblr_control::audience::OpFacts;
use ensemblr_control::frontier::is_frontier;
use ensemblr_control::{Features, Moment, OpArgs, Origin, OriginKind};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{SessionId, WorkspaceId};
use serde_json::Value;

use crate::shared::Shared;
use crate::state::lock;

/// The experimental switches as `config.json` resolves them now, managed
/// locks included.
pub(super) fn features(shared: &Shared) -> Features {
    // shortcut: resolves every setting to read two; cache it by the config's
    // revision if the bench's control_p99 shows it.
    let resolved = crate::user_config::resolved(shared);
    let on = |id| {
        resolved
            .iter()
            .any(|setting| setting.id == id && setting.value == Value::Bool(true))
    };
    Features {
        tui_harnesses: on(SettingId::TuiHarnesses),
        architecture_diagram: on(SettingId::ArchitectureDiagram),
    }
}

/// `origin`'s moment, acting in `workspace`: `None` when its Session or
/// Workspace isn't recorded, so the call fails closed.
pub(super) fn moment(
    shared: &Shared,
    origin: &Origin,
    workspace: Option<WorkspaceId>,
) -> Option<Moment> {
    let live = origin
        .session()
        .and_then(|session| shared.agent.modes.facts(session))
        .map(|facts| facts.modes);
    let records = shared.state.records();
    let mode = |workspace: WorkspaceId| {
        records
            .workspaces
            .get(&workspace)
            .map(|entry| crate::sessions::mode_of(shared, &records, entry))
    };
    let (modes, mode) = match origin.kind {
        OriginKind::Session { session, .. } => {
            let entry = records.workspaces.get(&origin.workspace?)?;
            let recorded = entry.workspace.sessions.get(&session)?.modes;
            (live.unwrap_or(recorded), mode(entry.workspace.id)?)
        }
        OriginKind::Terminal { .. } => (SessionModes::OFF, mode(origin.workspace?)?),
        // The Concierge has no modes of its own (it states them per spawn);
        // it acts in the Workspace it names. A write with no Workspace yet,
        // such as create_workspace, uses the app default. The Bridge acts in
        // none and calls no writes.
        OriginKind::Concierge { .. } | OriginKind::Bridge => (
            SessionModes::OFF,
            workspace.and_then(mode).unwrap_or_else(|| {
                shared
                    .state
                    .user_config()
                    .permission_mode
                    .unwrap_or_default()
            }),
        ),
    };
    Some(Moment {
        plan: modes.plan,
        afk: modes.afk,
        mode,
    })
}

/// What `args` say that the denials and overlays read, in `workspace`.
pub(super) fn facts(shared: &Shared, workspace: Option<WorkspaceId>, args: &OpArgs) -> OpFacts {
    match args {
        OpArgs::Conversation(conversation::Args::StartConversation(start)) => OpFacts {
            peer: start.peer == Some(true),
            frontier_model: start
                .model
                .as_deref()
                .is_some_and(|model| frontier_unapproved(shared, workspace, model)),
            afk_wait: start.afk_mode == Some(true) && start.wait == Some(true),
            target_planning: false,
        },
        OpArgs::Conversation(conversation::Args::SendFollowUp(follow)) => OpFacts {
            target_planning: follow
                .agent_session_id
                .parse::<SessionId>()
                .is_ok_and(|target| planning(shared, target)),
            ..OpFacts::default()
        },
        _ => OpFacts::default(),
    }
}

/// Whether `model` is of the frontier tier and the user hasn't approved it
/// for `workspace` in this run. The approval is checked first, so a
/// fan-out reads the catalogue once.
fn frontier_unapproved(shared: &Shared, workspace: Option<WorkspaceId>, model: &str) -> bool {
    let approved = workspace.is_some_and(|workspace| {
        lock(&shared.control.policy.frontier).contains(&(workspace, model.to_owned()))
    });
    !approved && is_frontier(model, shared.sessions.model_display_name(model).as_deref())
}

/// Whether `session` is planning now.
fn planning(shared: &Shared, session: SessionId) -> bool {
    if let Some(facts) = shared.agent.modes.facts(session) {
        return facts.modes.plan;
    }
    shared
        .state
        .records()
        .workspaces
        .values()
        .find_map(|entry| entry.workspace.sessions.get(&session))
        .is_some_and(|record| record.modes.plan)
}
