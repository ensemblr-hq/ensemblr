//! The confirmation boundary (phase 12's §3.8): what the user is asked,
//! the wait for the answer (it ends with the answer, with the call, or,
//! for a non-blocking op, just before the server's deadline: ADR 0175),
//! AFK's approval of a control write at this boundary only (a settings
//! change it refuses), and the frontier models approved per Workspace for
//! the daemon's run. A decline isn't remembered; its refusal tells the
//! agent not to ask again.

use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_control::args::workspace::UpdateAppSettings;
use ensemblr_control::args::{conversation, workspace};
use ensemblr_control::audience::OpFacts;
use ensemblr_control::envelope::Code;
use ensemblr_control::{ConfirmKind, Envelope, Moment, Op, OpArgs, Origin, OriginKind};
use ensemblr_core::WorkspaceId;
use ensemblr_core::control::ConfirmationId;
use ensemblr_protocol::{ConfirmationKind, PendingConfirmation, SettingChange};

use crate::control::feed;
use crate::shared::Shared;
use crate::state::lock;

/// What the user is asked, in order, for a call `decide` answered
/// `Confirm(kind)`: a peer that names a frontier model asks for both.
pub(super) fn asks(kind: ConfirmKind, facts: OpFacts) -> Vec<ConfirmKind> {
    if kind == ConfirmKind::Peer && facts.frontier_model {
        vec![ConfirmKind::Peer, ConfirmKind::Frontier]
    } else {
        vec![kind]
    }
}

/// The most a confirmation ends before the server's deadline, so the
/// refusal reaches the agent before the server's `timeout` does.
const MARGIN: Duration = Duration::from_secs(1);

/// AFK's refusal of a settings change: nobody is there to approve it.
const AFK_SETTINGS: &str = "The user is away (AFK is on), and a change to Ensemblr's settings \
     needs their confirmation. Leave the settings as they are, and say in your report what you \
     would change.";

/// What an agent is told when the user didn't answer before the deadline.
const UNANSWERED: &str = "The user didn't answer the confirmation in time, so nothing was done. \
     Ask again later, or leave it for the user and say so.";

/// `asked`'s answer, or `denied-permission` when `op` is non-blocking and
/// its deadline (`app.agentControl.dispatchTimeoutMs`, less a margin)
/// passes first. Past the deadline the server has told the agent `timeout`
/// and detached the call, so a late approval would run a call the agent
/// may already have retried. Dropping `asked` withdraws its card.
///
/// # Errors
///
/// `asked`'s refusal, or `denied-permission` past the deadline.
pub(super) async fn within(
    shared: &Shared,
    op: Op,
    asked: impl Future<Output = Result<(), Envelope>>,
) -> Result<(), Envelope> {
    if op.def().blocking {
        return asked.await;
    }
    let deadline = Duration::from_millis(shared.state.user_config().control.dispatch_timeout_ms);
    let bound = deadline.saturating_sub(MARGIN.min(deadline / 10));
    tokio::time::timeout(bound, asked)
        .await
        .unwrap_or_else(|_| Err(Envelope::new(Code::DeniedPermission, UNANSWERED)))
}

/// Asks the user `kind` about `args`, from `origin`, in `workspace`, and
/// waits for the answer.
///
/// # Errors
///
/// `denied-permission` when the user declines, or when there is no
/// Workspace to ask in.
pub(super) async fn confirm(
    shared: &Arc<Shared>,
    origin: &Origin,
    workspace: Option<WorkspaceId>,
    moment: &Moment,
    kind: ConfirmKind,
    args: &OpArgs,
) -> Result<(), Envelope> {
    if kind == ConfirmKind::AppSettings && matches!(&origin.kind, OriginKind::Concierge { .. }) {
        let OpArgs::Workspace(workspace::Args::UpdateAppSettings(input)) = args else {
            return Err(Envelope::new(
                Code::DeniedPermission,
                "Concierge's settings approval didn't match this call. Leave the settings as \
                 they are.",
            ));
        };
        if crate::control::server::registry(shared).consume_concierge_settings(origin, input) {
            return Ok(());
        }
        return Err(Envelope::new(
            Code::DeniedPermission,
            "Concierge didn't approve this exact settings change, or its approval expired. Leave \
             the settings as they are.",
        ));
    }
    if moment.afk {
        match kind {
            ConfirmKind::ControlWrite => return Ok(()),
            ConfirmKind::AppSettings => {
                return Err(Envelope::new(Code::DeniedPermission, AFK_SETTINGS));
            }
            _ => {}
        }
    }
    let Some(workspace) = workspace else {
        return Err(Envelope::new(
            Code::DeniedPermission,
            "This needs the user's confirmation, and Ensemblr asks in a workspace's window; the \
             call names none. Leave it for the user and say so.",
        ));
    };
    let id = ConfirmationId::from_uuid(uuid::Uuid::now_v7());
    let pending = PendingConfirmation {
        id,
        workspace,
        session: origin.session(),
        kind: wording(kind, args),
    };
    let answered = feed::raise(shared, pending);
    let withdraw = Withdraw {
        shared: Arc::downgrade(shared),
        id,
    };
    let approved = answered.await.unwrap_or(false);
    drop(withdraw);
    if !approved {
        return Err(declined(kind, args, origin));
    }
    if kind == ConfirmKind::Frontier
        && let Some(model) = model(args)
    {
        lock(&shared.control.policy.frontier).insert((workspace, model.to_owned()));
    }
    Ok(())
}

/// Takes the confirmation back when the call goes before the user answers
/// (and does nothing once it was answered).
struct Withdraw {
    shared: Weak<Shared>,
    id: ConfirmationId,
}

impl Drop for Withdraw {
    fn drop(&mut self) {
        if let Some(shared) = self.shared.upgrade() {
            feed::withdraw(&shared, self.id);
        }
    }
}

/// The model a spawn names.
fn model(args: &OpArgs) -> Option<&str> {
    match args {
        OpArgs::Conversation(conversation::Args::StartConversation(start)) => {
            start.model.as_deref()
        }
        _ => None,
    }
}

/// What the app shows for `kind` of `args`.
fn wording(kind: ConfirmKind, args: &OpArgs) -> ConfirmationKind {
    match kind {
        ConfirmKind::ControlWrite => ConfirmationKind::ControlWrite {
            op: args.op().name().to_owned(),
        },
        ConfirmKind::Peer => ConfirmationKind::Peer {
            title: match args {
                OpArgs::Conversation(conversation::Args::StartConversation(start)) => {
                    start.title.clone()
                }
                _ => None,
            },
        },
        ConfirmKind::Frontier => ConfirmationKind::Frontier {
            model: model(args).unwrap_or_default().to_owned(),
        },
        ConfirmKind::AppSettings => match args {
            OpArgs::Workspace(workspace::Args::UpdateAppSettings(patch)) => settings_wording(patch),
            _ => ConfirmationKind::AppSettings {
                sections: Vec::new(),
                changes: Vec::new(),
            },
        },
    }
}

/// A settings patch as the app shows it: the sections it touches, and each
/// setting with the value it would take.
fn settings_wording(patch: &UpdateAppSettings) -> ConfirmationKind {
    let patched = [
        ("general", &patch.general),
        ("models", &patch.models),
        ("providers", &patch.providers),
        ("git", &patch.git),
        ("appearance", &patch.appearance),
        ("concierge", &patch.concierge),
        ("experimental", &patch.experimental),
    ];
    let mut sections = Vec::new();
    let mut changes = Vec::new();
    for (section, map) in patched {
        let Some(map) = map else { continue };
        sections.push(section.to_owned());
        changes.extend(map.iter().map(|(leaf, value)| SettingChange {
            key: format!("app.{section}.{leaf}"),
            value: (!value.is_null()).then(|| value.clone()),
        }));
    }
    ConfirmationKind::AppSettings { sections, changes }
}

/// The user said no.
fn declined(kind: ConfirmKind, args: &OpArgs, origin: &Origin) -> Envelope {
    let op = args.op();
    let tool = |name: &str| format!("`{}`", origin.spelling.tool(name));
    let error = match kind {
        ConfirmKind::ControlWrite => format!(
            "The user declined {}. Don't call it again for this; carry on without it, or say in \
             your report what it would have done.",
            op.tool()
                .and_then(|name| name.strip_prefix("ensemblr_"))
                .map_or_else(|| format!("`{}`", op.name()), tool)
        ),
        ConfirmKind::Peer => "The user declined the peer conversation. Carry on in this one, or \
             start a sub-agent instead."
            .to_owned(),
        ConfirmKind::Frontier => format!(
            "The user declined the frontier model `{}` for this workspace. Don't ask for it \
             again: pick a standard model from {}, or leave `model` out to inherit one.",
            model(args).unwrap_or_default(),
            tool("list_models"),
        ),
        ConfirmKind::AppSettings => {
            "The user declined the settings change. Leave the settings as they are.".to_owned()
        }
    };
    Envelope::new(Code::DeniedPermission, error)
}
