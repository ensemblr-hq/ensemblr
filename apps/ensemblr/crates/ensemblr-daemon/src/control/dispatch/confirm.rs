//! The confirmation boundary (phase 12's §3.8): what the user is asked,
//! the wait for the answer (it ends with the answer, with the call, or,
//! for a non-blocking op, just before the server's deadline: ADR 0175),
//! AFK's approval of a control write at this boundary only, and the frontier
//! models approved per Workspace for the daemon's run. A decline isn't
//! remembered; its refusal tells the agent not to ask again. A settings
//! change asks nobody here: it runs only on an approval Concierge passed on.

use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_control::args::{conversation, workspace};
use ensemblr_control::envelope::Code;
use ensemblr_control::{ConfirmKind, Envelope, Op, OpArgs, Origin, Seen};
use ensemblr_core::control::ConfirmationId;
use ensemblr_protocol::{ConfirmationKind, PendingConfirmation};

use crate::control::feed;
use crate::shared::Shared;
use crate::state::lock;

/// The most a confirmation ends before the server's deadline, so the
/// refusal reaches the agent before the server's `timeout` does.
const MARGIN: Duration = Duration::from_secs(1);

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

/// Asks the user `kind` about `args`, from `origin`, in the Workspace `seen`
/// says the call acts in, and waits for the answer. A settings change asks
/// nobody: see [`concierge_approved`].
///
/// # Errors
///
/// `denied-permission` when the user declines, when there is no Workspace to
/// ask in, or when Concierge didn't approve a settings change.
pub(super) async fn confirm(
    shared: &Arc<Shared>,
    origin: &Origin,
    seen: &Seen,
    kind: ConfirmKind,
    args: &OpArgs,
) -> Result<(), Envelope> {
    let Some(card) = card(kind, args) else {
        return concierge_approved(shared, origin, args);
    };
    if seen.moment.afk && kind == ConfirmKind::ControlWrite {
        return Ok(());
    }
    let Some(workspace) = seen.workspace else {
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
        kind: card.clone(),
    };
    let answered = feed::raise(shared, pending);
    let withdraw = Withdraw {
        shared: Arc::downgrade(shared),
        id,
    };
    let approved = answered.await.unwrap_or(false);
    drop(withdraw);
    if !approved {
        return Err(declined(&card, args.op(), origin));
    }
    if kind == ConfirmKind::Frontier
        && let Some(model) = model(args)
    {
        lock(&shared.control.policy.frontier).insert((workspace, model.to_owned()));
    }
    Ok(())
}

/// Spends the approval Concierge passed on for the settings change in `args`.
/// It holds for one call with exactly these arguments, and nobody else's
/// agent has one.
///
/// # Errors
///
/// `denied-permission` when `args` is no settings change, or when `origin`
/// holds no live approval for it.
fn concierge_approved(shared: &Shared, origin: &Origin, args: &OpArgs) -> Result<(), Envelope> {
    let refused = |error: &str| Err(Envelope::new(Code::DeniedPermission, error));
    let OpArgs::Workspace(workspace::Args::UpdateAppSettings(input)) = args else {
        return refused(
            "Concierge's settings approval didn't match this call. Leave the settings as they \
             are.",
        );
    };
    if crate::control::server::registry(shared).consume_concierge_settings(origin, input) {
        return Ok(());
    }
    refused(
        "Concierge didn't approve this exact settings change, or its approval expired. Leave the \
         settings as they are.",
    )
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

/// The model the spawn in `args` names, trimmed as the handler and the
/// look trim it, so an approval is kept under the id they ask for; `None`
/// for a call that names none.
fn model(args: &OpArgs) -> Option<&str> {
    match args {
        OpArgs::Conversation(conversation::Args::StartConversation(start)) => {
            start.model.as_deref().map(str::trim)
        }
        _ => None,
    }
}

/// The card the app shows for `kind` of `args`; `None` for a settings change,
/// which has none.
fn card(kind: ConfirmKind, args: &OpArgs) -> Option<ConfirmationKind> {
    match kind {
        ConfirmKind::ControlWrite => Some(ConfirmationKind::ControlWrite {
            op: args.op().name().to_owned(),
        }),
        ConfirmKind::Peer => Some(ConfirmationKind::Peer {
            title: match args {
                OpArgs::Conversation(conversation::Args::StartConversation(start)) => {
                    start.title.clone()
                }
                _ => None,
            },
        }),
        ConfirmKind::Frontier => Some(ConfirmationKind::Frontier {
            model: model(args).unwrap_or_default().to_owned(),
        }),
        ConfirmKind::AppSettings => None,
    }
}

/// The user said no to `card`, asked about `op`.
fn declined(card: &ConfirmationKind, op: Op, origin: &Origin) -> Envelope {
    let tool = |name: &str| format!("`{}`", origin.spelling.tool(name));
    let error = match card {
        ConfirmationKind::ControlWrite { .. } => format!(
            "The user declined {}. Don't call it again for this; carry on without it, or say in \
             your report what it would have done.",
            op.tool()
                .and_then(|name| name.strip_prefix("ensemblr_"))
                .map_or_else(|| format!("`{}`", op.name()), tool)
        ),
        ConfirmationKind::Peer { .. } => "The user declined the peer conversation. Carry on in \
             this one, or start a sub-agent instead."
            .to_owned(),
        ConfirmationKind::Frontier { model } => format!(
            "The user declined the frontier model `{model}` for this workspace. Don't ask for it \
             again: pick a standard model from {}, or leave `model` out to inherit one.",
            tool("list_models"),
        ),
    };
    Envelope::new(Code::DeniedPermission, error)
}
