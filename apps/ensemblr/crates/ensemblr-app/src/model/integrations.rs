//! Phase 14 as plain data: what its commands' availability depends on.
//! Builder C fills [`IntegrationsCtx::of`] from B's Integrations state
//! (the client id), the selected Workspace's source (its linked issue) and
//! C's Board selection (a Tracker issue, `model::trackers`); each part's
//! own models sit in their own files beside this one.

use gpui::App;

use crate::state::app::AppState;

/// What phase 14's commands' availability depends on
/// (`command::integrations`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct IntegrationsCtx {
    /// A Linear OAuth client id is set.
    pub(crate) linear_client_id: bool,
    /// The selected Workspace was created from an issue.
    pub(crate) linked_issue: bool,
    /// A Tracker issue is selected on the Board.
    pub(crate) issue_selected: bool,
}

impl IntegrationsCtx {
    /// The context `app` makes from the live integrations feed and the
    /// selected Workspace's detail.
    pub(crate) fn of(app: &AppState, cx: &App) -> Self {
        Self {
            linear_client_id: app.linear().has_client_id(),
            linked_issue: app.linked_issue(cx).is_some(),
            issue_selected: app.view() == crate::model::View::Board
                && app.trackers.backlog.selected_issue().is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{IntegrationsInfo, KeyringState};
    use gpui::{AppContext as _, TestAppContext};

    use super::IntegrationsCtx;
    use crate::model::linear::{LinearModel, LinkedIssue};
    use crate::state::app::AppState;

    #[gpui::test]
    fn live_facts_come_from_the_feed_and_selected_workspace(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.set_linear_fixture(
                LinearModel {
                    info: Some(IntegrationsInfo {
                        keyring: KeyringState::Memory,
                        linear_client_id: true,
                        linear: Vec::new(),
                        infisical: Vec::new(),
                    }),
                    linked_fixture: Some(LinkedIssue::Web {
                        label: "#14".to_owned(),
                        title: "Live context".to_owned(),
                        url: "https://example.com/issues/14".to_owned(),
                    }),
                    ..LinearModel::default()
                },
                cx,
            );
        });

        let facts = app.read_with(cx, IntegrationsCtx::of);

        assert!(facts.linear_client_id);
        assert!(facts.linked_issue);
        assert!(!facts.issue_selected);
    }
}
