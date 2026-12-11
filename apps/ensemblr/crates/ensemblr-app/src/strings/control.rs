//! Phase 12's words (ADR 0115): what each `control` failure code says (the
//! lead's), and the confirmation card's (Builder B): what an agent asks to
//! do, why Ensemblr asks, and the two answers. Builder C's questionnaire
//! reuses phase 8's. The words are in the catalogue's `control.ftl`.

use ensemblr_client::{ConfirmationKind, ControlFailure};
use ensemblr_core::HarnessId;
use ensemblr_core::config::spec::SettingId;
use ensemblr_lang::Msg;

use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};

/// What `failure` says.
pub(crate) fn failure(failure: &ControlFailure) -> String {
    match failure {
        ControlFailure::Unavailable => tr("control-failure-unavailable").to_owned(),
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
        ConfirmationKind::Frontier { model } => tr_with(
            "control-title-frontier",
            &[("who", who.into()), ("model", model.as_str().into())],
        ),
        ConfirmationKind::AppSettings { .. } => {
            tr_with("control-title-settings", &[("who", who.into())])
        }
    }
}

/// Why Ensemblr asks, under the title.
pub(crate) fn why(kind: &ConfirmationKind) -> &'static str {
    match kind {
        ConfirmationKind::ControlWrite { .. } => tr("control-why-write"),
        ConfirmationKind::Peer { .. } => tr("control-why-peer"),
        ConfirmationKind::Frontier { .. } => tr("control-why-frontier"),
        ConfirmationKind::AppSettings { .. } => tr("control-why-settings"),
    }
}

/// What the call names, shown on the sunken step under the reason, if
/// anything: a peer's title, the settings sections, an op this module has
/// no words for (in mono: it is a code).
pub(crate) fn detail(kind: &ConfirmationKind) -> Option<String> {
    match kind {
        ConfirmationKind::ControlWrite { op } if !known(op) => Some(op.clone()),
        ConfirmationKind::ControlWrite { .. } | ConfirmationKind::Frontier { .. } => None,
        ConfirmationKind::Peer { title } => title.clone(),
        ConfirmationKind::AppSettings { changes, .. } if !changes.is_empty() => None,
        ConfirmationKind::AppSettings { sections, .. } => Some(
            sections
                .iter()
                .map(|section| section_name(section))
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }
}

/// The line that says which tab asked, when it isn't the one in front.
pub(crate) fn from_tab(tab: &str) -> String {
    tr_with("control-from-tab", &[("tab", tab.into())])
}

/// Each setting a settings change sets, as Settings names it, and the value
/// it would take: one row each on the card.
pub(crate) fn setting_changes(kind: &ConfirmationKind) -> Vec<(String, String)> {
    let ConfirmationKind::AppSettings { changes, .. } = kind else {
        return Vec::new();
    };
    changes
        .iter()
        .map(|change| {
            let id = SettingId::from_key(&change.key);
            let label = id.map_or_else(
                || change.key.clone(),
                |id| crate::strings::settings_rows::label(id).to_owned(),
            );
            (label, setting_value(id, change.value.as_ref()))
        })
        .collect()
}

/// A setting's new value in words: a choice by its name, a switch On or
/// Off, `None` its default.
fn setting_value(id: Option<SettingId>, value: Option<&serde_json::Value>) -> String {
    match value {
        None => tr("control-value-default").to_owned(),
        Some(serde_json::Value::Bool(on)) => if *on {
            tr("control-value-on")
        } else {
            tr("control-value-off")
        }
        .to_owned(),
        Some(serde_json::Value::String(text)) => {
            let named = id.map_or("", |id| crate::strings::settings_rows::option(id, text));
            if named.is_empty() {
                text.clone()
            } else {
                named.to_owned()
            }
        }
        Some(other) => other.to_string(),
    }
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
        ConfirmationKind::AppSettings { changes, .. } if changes.len() == 1 => {
            tr("control-approve-change-setting").to_owned()
        }
        ConfirmationKind::AppSettings { changes, .. } if changes.len() > 1 => tr_with(
            "control-approve-change-settings",
            &[("count", changes.len().into())],
        ),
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

/// A settings section, as Settings names it.
fn section_name(section: &str) -> &str {
    match section {
        "general" => tr("control-section-general"),
        "models" => tr("control-section-models"),
        "providers" => tr("control-section-providers"),
        "git" => tr("control-section-git"),
        "appearance" => tr("control-section-appearance"),
        "concierge" => tr("control-section-concierge"),
        "experimental" => tr("control-section-experimental"),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::ConfirmationKind;
    use ensemblr_core::HarnessId;

    use super::{Asker, detail, title};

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
        let settings = ConfirmationKind::AppSettings {
            sections: vec!["models".to_owned(), "git".to_owned()],
            changes: Vec::new(),
        };
        assert_eq!(detail(&settings).as_deref(), Some("Models, Git"));
    }

    #[test]
    fn a_settings_change_names_each_setting_and_its_new_value() {
        use ensemblr_client::SettingChange;
        let kind = ConfirmationKind::AppSettings {
            sections: vec!["git".to_owned()],
            changes: vec![
                SettingChange {
                    key: "app.git.deleteLocalBranchOnArchive".to_owned(),
                    value: Some(serde_json::Value::Bool(false)),
                },
                SettingChange {
                    key: "app.made.up".to_owned(),
                    value: None,
                },
            ],
        };
        assert_eq!(detail(&kind), None);
        let rows = super::setting_changes(&kind);
        assert_eq!(rows[0].1, "Off");
        assert_eq!(rows[1], ("app.made.up".to_owned(), "Default".to_owned()));
        assert_eq!(super::approve(&kind), "Change 2 settings");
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
}
