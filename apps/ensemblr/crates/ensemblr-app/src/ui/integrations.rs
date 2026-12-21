//! Phase 14's views, each part's in its own file: the keyring's and the
//! Machine Identities' sections of Settings → Integrations and the
//! repository's Secrets pane (`secrets`, Builder A); the Issues view and the
//! Workspace header's linked issue (`issues`, Builder B); the Integrations
//! pane's Linear section and Work on issue script (`linear`); the Board's issue cards, its toolbar's
//! source facet, Assignee filter, freshness and failure banners, and the
//! new Workspace dialog's Issues tab (`trackers`, Builder C). Each enters a
//! view another phase owns through one call there.

pub(crate) mod copy_sign_in;
pub(crate) mod issues;
pub(crate) mod kaneo;
pub(crate) mod linear;
pub(crate) mod secrets;
pub(crate) mod trackers;

use gpui::{App, Entity, Window};

use crate::command::integrations::IntegrationsCommand;
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;

/// Runs `id` on `app` in the part that owns its view, in `window` and `cx`.
pub(crate) fn run(
    id: IntegrationsCommand,
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    use IntegrationsCommand as C;
    match id {
        C::Manage => app.update(cx, |app, cx| {
            let route = Route::opened_from(app.view(), Pane::Integrations);
            app.show(View::Settings(route), cx);
        }),
        C::ShowRepoSecrets => secrets::show_selected_repo_secrets(app, cx),
        C::ShowLinear | C::FindIssues | C::OpenLinkedIssue => issues::run(id, app, cx),
        C::RefreshIssues
        | C::NewWorkspaceFromIssue
        | C::OpenIssue
        | C::CreateWorkspaceFromIssue
        | C::DismissIssue => trackers::run(id, app, window, cx),
    }
}
