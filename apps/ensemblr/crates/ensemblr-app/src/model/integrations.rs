//! Phase 14 as plain data: what its commands' availability depends on.
//! Builder C fills [`IntegrationsCtx::of`] from the selected Workspace's
//! source (its linked issue) and C's Board selection (a Tracker issue, `model::trackers`); each part's
//! own models sit in their own files beside this one.

use gpui::App;

use crate::state::app::AppState;

/// What phase 14's commands' availability depends on
/// (`command::integrations`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct IntegrationsCtx {
    /// The selected Workspace was created from an issue.
    pub(crate) linked_issue: bool,
    /// A Tracker issue is selected on the Board.
    pub(crate) issue_selected: bool,
    /// A Workspace's batch holds that issue.
    pub(crate) issue_held: bool,
}

impl IntegrationsCtx {
    /// The context `app` makes from the live integrations feed and the
    /// selected Workspace's detail.
    pub(crate) fn of(app: &AppState, cx: &App) -> Self {
        let issue_selected = app.view() == crate::model::View::Board
            && app.trackers.backlog.selected_issue().is_some();
        Self {
            linked_issue: app.linked_issue(cx).is_some(),
            issue_selected,
            issue_held: issue_selected && app.free_issue().is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{IntegrationsInfo, KeyringState};
    use gpui::{AppContext as _, TestAppContext};

    use super::IntegrationsCtx;
    use crate::model::issues::{IssuesModel, LinkedIssue};
    use crate::state::app::AppState;

    #[gpui::test]
    fn live_facts_come_from_the_feed_and_selected_workspace(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.set_issues_fixture(
                IssuesModel {
                    info: Some(IntegrationsInfo {
                        kaneo: Vec::new(),
                        keyring: KeyringState::Memory,
                        linear_client_id: true,
                        linear: Vec::new(),
                        infisical: Vec::new(),
                        fleet: None,
                    }),
                    linked_fixture: Some(LinkedIssue::Web {
                        label: "#14".to_owned(),
                        title: "Live context".to_owned(),
                        url: "https://example.com/issues/14".to_owned(),
                    }),
                    ..IssuesModel::default()
                },
                cx,
            );
        });

        let facts = app.read_with(cx, IntegrationsCtx::of);

        assert!(facts.linked_issue);
        assert!(!facts.issue_selected);
    }
}
