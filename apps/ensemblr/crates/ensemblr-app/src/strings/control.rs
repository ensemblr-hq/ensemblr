//! Phase 12's words (ADR 0115): what each `control` failure code says (the
//! lead's), and the confirmation card's (Builder B): what an agent asks to
//! do, why Ensemblr asks, and the two answers. Builder C's questionnaire
//! reuses phase 8's.

use ensemblr_client::{ConfirmationKind, ControlFailure};
use ensemblr_core::HarnessId;
use ensemblr_core::config::spec::SettingId;

use crate::strings::sidebar::harness;

/// What `failure` says.
pub(crate) fn failure(failure: &ControlFailure) -> String {
    match failure {
        ControlFailure::Unavailable => "Agents can't reach Ensemblr right now.".to_owned(),
        ControlFailure::UnknownConfirmation { .. } => {
            "That request was already answered or withdrawn.".to_owned()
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
const fn subject(asker: Asker) -> &'static str {
    match asker {
        Asker::Tab(agent) => harness(agent),
        Asker::UnknownTab => "An agent",
        Asker::Terminal => "An agent in a terminal",
    }
}

/// The card's title: "Claude Code wants to merge the pull request".
pub(crate) fn title(asker: Asker, kind: &ConfirmationKind) -> String {
    let who = subject(asker);
    match kind {
        ConfirmationKind::ControlWrite { op } => format!("{who} wants to {}", action(op)),
        ConfirmationKind::Peer { .. } => format!("{who} wants to start a peer conversation"),
        ConfirmationKind::Frontier { model } => format!("{who} wants to use {model}"),
        ConfirmationKind::AppSettings { .. } => {
            format!("{who} wants to change Ensemblr's settings")
        }
    }
}

/// Why Ensemblr asks, under the title.
pub(crate) const fn why(kind: &ConfirmationKind) -> &'static str {
    match kind {
        ConfirmationKind::ControlWrite { .. } => {
            "This workspace asks before an agent changes anything in it."
        }
        ConfirmationKind::Peer { .. } => {
            "A peer is a second agent working in this same checkout, so Ensemblr always asks."
        }
        ConfirmationKind::Frontier { .. } => {
            "It's a frontier model, which costs more. If you approve, agents in this workspace \
             can use it until Ensemblr restarts."
        }
        ConfirmationKind::AppSettings { .. } => {
            "Ensemblr always asks before an agent changes its settings."
        }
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
    format!("From the tab “{tab}”")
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
        None => "Default".to_owned(),
        Some(serde_json::Value::Bool(on)) => if *on { "On" } else { "Off" }.to_owned(),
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
                || format!("{branch} into its base"),
                |base| format!("{branch} → {base}"),
            ))
        }
        _ => None,
    }
}

/// The primary answer: what approving does, where the card can say.
pub(crate) fn approve(kind: &ConfirmationKind) -> String {
    match kind {
        ConfirmationKind::ControlWrite { op } if op == "mergePullRequest" => "Merge".to_owned(),
        ConfirmationKind::AppSettings { changes, .. } if changes.len() == 1 => {
            "Change setting".to_owned()
        }
        ConfirmationKind::AppSettings { changes, .. } if changes.len() > 1 => {
            format!("Change {} settings", changes.len())
        }
        _ => APPROVE.to_owned(),
    }
}

/// The card's answers: a permission card's pair, Deny and Allow, as the
/// tool approval card says them; Decline is only for an agent's question.
pub(crate) const APPROVE: &str = "Allow";
pub(crate) const DECLINE: &str = "Deny";

/// The answer didn't reach the daemon.
pub(crate) const NOT_SENT: &str = "Couldn't send your answer. Try again.";

/// What each control write (camelCase, as the daemon names its op) does,
/// as the rest of "wants to …".
const ACTIONS: &[(&str, &str)] = &[
    ("spawnChatTab", "open a chat tab"),
    ("startConversation", "start a conversation"),
    ("sendFollowUp", "send a follow-up to another chat"),
    ("messageConcierge", "message the Concierge"),
    ("closeTab", "close a chat tab"),
    ("launchHarness", "start a coding agent in a terminal"),
    ("startTerminal", "start a terminal"),
    ("stopTerminal", "stop a terminal"),
    ("writeTerminal", "type into a terminal"),
    ("runQueued", "run a command in the compute queue"),
    ("cancelJob", "cancel a compute queue job"),
    ("openTab", "open a tab"),
    ("focusTab", "bring a chat tab forward"),
    ("focusDockTab", "bring a terminal forward"),
    ("focusPanel", "bring a panel forward"),
    ("focusWorkspace", "switch to another workspace"),
    ("createWorkspace", "create a workspace"),
    ("setWorkspaceStatus", "move this workspace on the board"),
    ("mergePullRequest", "merge the pull request"),
    ("setName", "rename its chat"),
    ("setBranchName", "rename the branch"),
    ("setSummary", "set its chat's summary"),
    (
        "updateArchitectureDiagram",
        "update the architecture diagram",
    ),
    ("addDiffComments", "add review comments"),
    ("resolveDiffComments", "resolve review comments"),
    ("startReview", "start a review"),
    ("linearCreateComment", "comment on a Linear issue"),
    ("linearCreateIssue", "file a Linear issue"),
    ("linearUpdateIssue", "update a Linear issue"),
];

/// What a control write `op` does, as the rest of "wants to …"; an op
/// this table doesn't know yet says so in general.
fn action(op: &str) -> &'static str {
    ACTIONS
        .iter()
        .find(|(name, _)| *name == op)
        .map_or("change something in this workspace", |(_, words)| words)
}

/// Whether [`ACTIONS`] has words of its own for `op`.
fn known(op: &str) -> bool {
    ACTIONS.iter().any(|(name, _)| *name == op)
}

/// A settings section, as Settings names it.
fn section_name(section: &str) -> &str {
    match section {
        "general" => "General",
        "models" => "Models",
        "providers" => "Providers",
        "git" => "Git",
        "appearance" => "Appearance",
        "concierge" => "Concierge",
        "experimental" => "Experimental",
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
            "Claude Code wants to merge the pull request"
        );
        assert_eq!(detail(&write), None);
        let unknown = ConfirmationKind::ControlWrite {
            op: "somethingNew".to_owned(),
        };
        assert_eq!(
            title(Asker::Terminal, &unknown),
            "An agent in a terminal wants to change something in this workspace"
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
