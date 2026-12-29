//! Phase 12's words (ADR 0115): what each `control` failure code says (the
//! lead's), and the confirmation card's (Builder B): what an agent asks to
//! do, why Ensemblr asks, and the two answers. Builder C's questionnaire
//! reuses phase 8's. The words are in the catalogue's `control.ftl`.

use ensemblr_client::{ConfirmationKind, ControlFailure};
use ensemblr_core::HarnessId;
use ensemblr_lang::Msg;

use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};

/// What `failure` says.
pub(crate) fn failure(failure: &ControlFailure) -> String {
    match failure {
        ControlFailure::UnknownConfirmation { .. } => {
            tr("control-failure-unknown-confirmation").to_owned()
        }
    }
}

/// Who asks: the Harness of the asking tab, a Workspace's terminal, or an
/// agent whose tab the app doesn't know yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asker {
    /// A chat tab running this Harness.
    Tab(HarnessId),
    /// A chat tab whose summary hasn't come yet.
    UnknownTab,
    /// An agent in one of the Workspace's terminals.
    Terminal,
}

/// The asker as a sentence's subject.
fn subject(asker: Asker) -> String {
    match asker {
        Asker::Tab(agent) => harness(agent).to_string(),
        Asker::UnknownTab => tr("control-asker-unknown-tab").to_owned(),
        Asker::Terminal => tr("control-asker-terminal").to_owned(),
    }
}

/// The card's title: "Claude Code wants to merge the pull or merge request".
pub(crate) fn title(asker: Asker, kind: &ConfirmationKind) -> String {
    let who = subject(asker);
    match kind {
        ConfirmationKind::ControlWrite { op } => tr_with(
            "control-title-write",
            &[("who", who.into()), ("action", action(op).into())],
        ),
        ConfirmationKind::Peer { .. } => tr_with("control-title-peer", &[("who", who.into())]),
        ConfirmationKind::CreateWorkspace { .. } => tr("control-title-create-workspace").to_owned(),
        ConfirmationKind::Frontier { model } => tr_with(
            "control-title-frontier",
            &[("who", who.into()), ("model", model.as_str().into())],
        ),
    }
}

/// The card's body under the title, for `kind`: why Ensemblr asks, or for a
/// Merge Back what it deletes and keeps, as the app's own confirm says it.
///
/// The title is one line and cuts off, so a warning goes here, where it wraps.
pub(crate) fn why(kind: &ConfirmationKind) -> &'static str {
    match kind {
        ConfirmationKind::ControlWrite { op } if op == "mergeWorktree" => {
            tr("child-worktrees-merge-confirm-body")
        }
        ConfirmationKind::ControlWrite { .. } | ConfirmationKind::CreateWorkspace { .. } => {
            tr("control-why-write")
        }
        ConfirmationKind::Peer { .. } => tr("control-why-peer"),
        ConfirmationKind::Frontier { .. } => tr("control-why-frontier"),
    }
}

/// What the call names, shown on the sunken step under the reason, if
/// anything: a peer's title, an op this module has
/// no words for (in mono: it is a code).
pub(crate) fn detail(kind: &ConfirmationKind) -> Option<String> {
    match kind {
        ConfirmationKind::ControlWrite { op } if !known(op) => Some(op.clone()),
        ConfirmationKind::ControlWrite { .. }
        | ConfirmationKind::Frontier { .. }
        | ConfirmationKind::CreateWorkspace { .. } => None,
        ConfirmationKind::Peer { title } => title.clone(),
    }
}

/// What a Task's new Workspace is, as the dialog's three facts, label and
/// value: the Task, the Project and the Workspace. `None` for every other
/// request.
pub(crate) fn creation(kind: &ConfirmationKind) -> Option<[(&'static str, String); 3]> {
    let ConfirmationKind::CreateWorkspace {
        task,
        project,
        name,
    } = kind
    else {
        return None;
    };
    Some([
        (tr("control-create-task"), task.clone()),
        (tr("control-create-project"), project.clone()),
        (tr("control-create-workspace"), name.clone()),
    ])
}

/// The line that says which tab asked, when it isn't the one in front.
pub(crate) fn from_tab(tab: &str) -> String {
    tr_with("control-from-tab", &[("tab", tab.into())])
}

/// What an action reaches, where the card can say it: a merge's branch
/// into its base.
pub(crate) fn target(kind: &ConfirmationKind, branch: &str, base: Option<&str>) -> Option<String> {
    match kind {
        ConfirmationKind::ControlWrite { op } if op == "mergePullRequest" => {
            Some(base.map_or_else(
                || tr_with("control-target-into-base", &[("branch", branch.into())]),
                |base| {
                    tr_with(
                        "control-target-merge",
                        &[("branch", branch.into()), ("base", base.into())],
                    )
                },
            ))
        }
        _ => None,
    }
}

/// The primary answer: what approving does, where the card can say.
pub(crate) fn approve(kind: &ConfirmationKind) -> String {
    match kind {
        ConfirmationKind::ControlWrite { op } if op == "mergePullRequest" => {
            tr("control-approve-merge").to_owned()
        }
        _ => APPROVE.to_string(),
    }
}

/// The card's answers: a permission card's pair, Deny and Allow, as the
/// tool approval card says them; Decline is only for an agent's question.
pub(crate) const APPROVE: Msg = msg("control-allow");
/// The permission card's Deny.
pub(crate) const DECLINE: Msg = msg("control-deny");

/// The answer didn't reach the daemon.
pub(crate) const NOT_SENT: Msg = msg("control-not-sent");

/// What each control write (camelCase, as the daemon names its op) does,
/// as the rest of "wants to …".
const ACTIONS: &[(&str, Msg)] = &[
    ("spawnChatTab", msg("control-action-spawn-chat-tab")),
    (
        "startConversation",
        msg("control-action-start-conversation"),
    ),
    ("sendFollowUp", msg("control-action-send-follow-up")),
    ("messageConcierge", msg("control-action-message-concierge")),
    ("closeTab", msg("control-action-close-tab")),
    ("startTerminal", msg("control-action-start-terminal")),
    ("stopTerminal", msg("control-action-stop-terminal")),
    ("writeTerminal", msg("control-action-write-terminal")),
    ("runQueued", msg("control-action-run-queued")),
    ("cancelJob", msg("control-action-cancel-job")),
    ("openTab", msg("control-action-open-tab")),
    ("focusTab", msg("control-action-focus-tab")),
    ("focusDockTab", msg("control-action-focus-dock-tab")),
    ("focusPanel", msg("control-action-focus-panel")),
    ("focusWorkspace", msg("control-action-focus-workspace")),
    ("createWorkspace", msg("control-action-create-workspace")),
    (
        "setWorkspaceStatus",
        msg("control-action-set-workspace-status"),
    ),
    ("mergePullRequest", msg("control-action-merge-pull-request")),
    ("setName", msg("control-action-set-name")),
    ("setBranchName", msg("control-action-set-branch-name")),
    ("setSummary", msg("control-action-set-summary")),
    ("addDiffComments", msg("control-action-add-diff-comments")),
    (
        "resolveDiffComments",
        msg("control-action-resolve-diff-comments"),
    ),
    ("startReview", msg("control-action-start-review")),
    (
        "linearCreateComment",
        msg("control-action-linear-create-comment"),
    ),
    (
        "linearCreateIssue",
        msg("control-action-linear-create-issue"),
    ),
    (
        "linearUpdateIssue",
        msg("control-action-linear-update-issue"),
    ),
    ("mergeWorktree", msg("control-action-merge-worktree")),
    ("discardWorktree", msg("control-action-discard-worktree")),
    (
        "kaneoCreateComment",
        msg("control-action-kaneo-create-comment"),
    ),
    ("kaneoCreateIssue", msg("control-action-kaneo-create-issue")),
    ("kaneoUpdateIssue", msg("control-action-kaneo-update-issue")),
    ("exitPlanMode", msg("control-action-exit-plan-mode")),
];

/// What a control write `op` does, as the rest of "wants to …"; an op
/// this table doesn't know yet says so in general.
fn action(op: &str) -> Msg {
    ACTIONS
        .iter()
        .find(|(name, _)| *name == op)
        .map_or(msg("control-action-unknown"), |(_, words)| *words)
}

/// Whether [`ACTIONS`] has words of its own for `op`.
fn known(op: &str) -> bool {
    ACTIONS.iter().any(|(name, _)| *name == op)
}

#[cfg(test)]
mod tests {
    use ensemblr_client::ConfirmationKind;
    use ensemblr_core::HarnessId;

    use super::{Asker, detail, title};

    #[test]
    fn every_action_that_can_raise_the_card_has_words() {
        use ensemblr_control::table::{Access, TOOLS};

        let unnamed: Vec<_> = TOOLS
            .iter()
            .filter(|def| matches!(def.gate.access, Access::Write | Access::Plan))
            .map(|def| def.name)
            .filter(|op| !super::known(op))
            .collect();
        assert!(unnamed.is_empty(), "no words for {unnamed:?}");
    }

    #[test]
    fn each_kind_says_who_asks_for_what() {
        let write = ConfirmationKind::ControlWrite {
            op: "mergePullRequest".to_owned(),
        };
        assert_eq!(
            title(Asker::Tab(HarnessId::ClaudeCode), &write),
            "Claude Code wants to merge the pull or merge request"
        );
        assert_eq!(detail(&write), None);
        let unknown = ConfirmationKind::ControlWrite {
            op: "somethingNew".to_owned(),
        };
        assert_eq!(
            title(Asker::Terminal, &unknown),
            "An agent in a terminal wants to change something in this Workspace"
        );
        assert_eq!(detail(&unknown).as_deref(), Some("somethingNew"));
    }

    #[test]
    fn a_merge_approval_names_its_branches_and_says_merge() {
        let merge = ConfirmationKind::ControlWrite {
            op: "mergePullRequest".to_owned(),
        };
        assert_eq!(
            super::target(&merge, "you/fix", Some("main")).as_deref(),
            Some("you/fix → main")
        );
        assert_eq!(super::approve(&merge), "Merge");
        let other = ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned(),
        };
        assert_eq!(super::target(&other, "you/fix", None), None);
    }

    #[test]
    fn a_merge_back_approval_says_what_is_deleted_under_a_short_title() {
        let merge = ConfirmationKind::ControlWrite {
            op: "mergeWorktree".to_owned(),
        };
        assert_eq!(
            title(Asker::Terminal, &merge),
            "An agent in a terminal wants to merge a child worktree"
        );
        assert!(super::why(&merge).contains("Any files git ignores there"));
    }
}
