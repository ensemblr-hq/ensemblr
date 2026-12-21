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

use ensemblr_client::integrations::IntegrationsInfo;
use ensemblr_lang::Msg;
use ensemblr_ui::probe::Probe as _;
use gpui::{AnyElement, App, Entity, IntoElement as _, Styled as _, Window, px};

use crate::command::integrations::IntegrationsCommand;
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
        C::ShowRepoSecrets => secrets::show_selected_repo_secrets(app, cx),
        C::ShowLinear | C::FindIssues | C::OpenLinkedIssue => issues::run(id, app, cx),
        C::RefreshIssues
        | C::NewWorkspaceFromIssue
        | C::OpenIssue
        | C::CreateWorkspaceFromIssue
        | C::DismissIssue => trackers::run(id, app, window, cx),
    }
}

/// Returns whether `info` is of an Environment in a Fleet.
pub(crate) fn in_fleet(info: Option<&IntegrationsInfo>) -> bool {
    info.is_some_and(|info| info.fleet.is_some())
}

/// Returns `fleet` when `info` is of an Environment in a Fleet, else `alone`:
/// what a disconnect dialog says it removes.
pub(crate) fn fleet_words(info: Option<&IntegrationsInfo>, alone: Msg, fleet: Msg) -> Msg {
    if in_fleet(info) { fleet } else { alone }
}

/// Returns the line above the setup wizard's trackers that says the accounts
/// are shared, in the theme of `cx`; shown only inside a Fleet.
pub(crate) fn fleet_line(cx: &App) -> AnyElement {
    ensemblr_ui::settings_parts::note(crate::strings::integrations::FLEET_SHARED, cx)
        .whitespace_normal()
        .px(px(ensemblr_ui::space::CARD))
        .probe("integrations-fleet-shared")
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{FleetSharing, IntegrationsInfo, KeyringState};

    use super::fleet_words;
    use crate::strings::integrations::linear as words;

    #[test]
    fn the_disconnect_dialog_names_the_fleet_only_inside_one() {
        let mut info = IntegrationsInfo {
            keyring: KeyringState::Memory,
            linear_client_id: true,
            linear: Vec::new(),
            kaneo: Vec::new(),
            infisical: Vec::new(),
            fleet: None,
        };
        let said = |info: &IntegrationsInfo| {
            fleet_words(
                Some(info),
                words::DISCONNECT_BODY,
                words::DISCONNECT_BODY_FLEET,
            )
            .get()
        };
        assert!(!said(&info).contains("Fleet"));
        info.fleet = Some(FleetSharing::default());
        assert!(said(&info).contains("every Machine in your Fleet"));
    }
}
