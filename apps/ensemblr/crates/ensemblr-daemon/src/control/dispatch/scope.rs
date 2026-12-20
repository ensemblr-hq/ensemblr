//! Where a call acts (phase 12's §3.6): a write acts only in the caller's
//! own Workspace, so a `workspaceId` naming another is `denied-scope`; a
//! read may name any. The Concierge has no Workspace and names one per
//! call. Handlers resolve the Workspace they act on through [`target`].

use ensemblr_control::args::{conversation, terminal, workspace};
use ensemblr_control::envelope::Code;
use ensemblr_control::table::Access;
use ensemblr_control::{Envelope, Op, OpArgs, Origin, OriginKind};
use ensemblr_core::{Lifecycle, WorkspaceId};

use crate::shared::Shared;

/// The `workspaceId` `args` name, if they take one and do.
pub(crate) fn named(args: &OpArgs) -> Option<&str> {
    let named = match args {
        OpArgs::Conversation(conversation::Args::StartConversation(args)) => &args.workspace_id,
        OpArgs::Conversation(conversation::Args::ListTabs(args)) => &args.workspace_id,
        OpArgs::Conversation(conversation::Args::SetBranchName(args)) => &args.workspace_id,
        OpArgs::Conversation(conversation::Args::StartReview(args)) => &args.workspace_id,
        OpArgs::Terminal(terminal::Args::ListTerminals(args)) => &args.workspace_id,
        OpArgs::Terminal(terminal::Args::StartTerminal(args)) => &args.workspace_id,
        OpArgs::Terminal(terminal::Args::ListRunScripts(args)) => &args.workspace_id,
        OpArgs::Terminal(terminal::Args::StopTerminal(args)) => &args.workspace_id,
        OpArgs::Workspace(args) => return workspace_named(args),
        OpArgs::Conversation(_) | OpArgs::Terminal(_) | OpArgs::Bridge(_) => return None,
    };
    named.as_deref()
}

fn workspace_named(args: &workspace::Args) -> Option<&str> {
    use workspace::Args;
    let named = match args {
        Args::FocusDockTab(args) => &args.workspace_id,
        Args::FocusPanel(args) => &args.workspace_id,
        Args::FocusWorkspace(args) => return Some(&args.workspace_id),
        Args::SetWorkspaceStatus(args) => &args.workspace_id,
        Args::GetWorkspaceStatus(args) => &args.workspace_id,
        Args::GetWorkspaceDiff(args) => &args.workspace_id,
        Args::GetDiffComments(args) => &args.workspace_id,
        Args::AddDiffComments(args) => &args.workspace_id,
        Args::ResolveDiffComments(args) => &args.workspace_id,
        Args::MergePullRequest(args) => &args.workspace_id,
        _ => return None,
    };
    named.as_deref()
}

/// The Workspace `text` names: trimmed, then parsed. The one reading of a
/// `workspaceId` that the policy, the Project scope and the handlers share.
pub(crate) fn parse_workspace(text: &str) -> Option<WorkspaceId> {
    text.trim().parse().ok()
}

/// The Workspace a call acts in, as far as the policy goes: the caller's
/// own, or the one the Concierge or an automation run names.
pub(super) fn workspace_of(origin: &Origin, args: &OpArgs) -> Option<WorkspaceId> {
    match origin.kind {
        OriginKind::Concierge { .. } | OriginKind::Automation { .. } => {
            named(args).and_then(parse_workspace)
        }
        OriginKind::Session { .. } | OriginKind::Terminal { .. } | OriginKind::Bridge => {
            origin.workspace
        }
    }
}

/// Whether `op` changes anything: everything but a read.
pub(crate) fn writes(op: Op) -> bool {
    op.def().gate.access != Access::Read
}

/// Refuses a write that names a Workspace not the caller's own.
///
/// # Errors
///
/// `denied-scope`, naming the way out.
pub(super) fn check(origin: &Origin, args: &OpArgs) -> Result<(), Envelope> {
    let op = args.op();
    if !writes(op)
        || matches!(
            origin.kind,
            OriginKind::Concierge { .. } | OriginKind::Automation { .. }
        )
    {
        return Ok(());
    }
    match (named(args), origin.workspace) {
        (Some(named), Some(own)) if named != own.to_string() => Err(Envelope::new(
            Code::DeniedScope,
            format!(
                "`{}` changes only your own workspace, and `{named}` isn't it. Leave \
                 `workspaceId` out, or say in your report what the other workspace needs.",
                origin.spelling.tool(op.tool().map_or(op.name(), |tool| {
                    tool.strip_prefix("ensemblr_").unwrap_or(tool)
                }))
            ),
        )),
        _ => Ok(()),
    }
}

/// The live Workspace a handler acts on: `named`, or else the caller's own.
///
/// # Errors
///
/// `not-found` for an id that isn't a live Workspace's; `invalid-args`
/// for the Concierge naming none.
pub(crate) fn target(
    shared: &Shared,
    origin: &Origin,
    named: Option<&str>,
) -> Result<WorkspaceId, Envelope> {
    let Some(named) = named else {
        return origin.workspace.ok_or_else(|| {
            Envelope::new(
                Code::InvalidArgs,
                "Name the `workspaceId` to act on: the Concierge has no workspace of its own.",
            )
        });
    };
    let live = parse_workspace(named).filter(|workspace| {
        shared
            .state
            .records()
            .workspaces
            .get(workspace)
            .is_some_and(|entry| entry.workspace.lifecycle == Lifecycle::Live)
    });
    live.ok_or_else(|| {
        Envelope::new(
            Code::NotFound,
            format!(
                "No open workspace has the id `{named}`. List them with `{}` and use one of \
                 their ids.",
                origin.spelling.tool("list_workspaces")
            ),
        )
    })
}
