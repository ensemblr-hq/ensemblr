//! The guide's integration shots that need a click: the Secret rows'
//! questions, the encrypted file confirmation, an Issues view filter menu,
//! Kaneo's Disconnect question and the repository's forge menu.

use ensemblr_client::integrations::KaneoAccountState;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::surface::{Act, Build, Surface};
use super::{Chromes, fleet_share, integrations_secrets, issues_view, kaneo, repo_settings};

/// The one size the guide's shots are taken at.
const GUIDE: [(&str, f32, f32); 1] = [SIZES[2]];

/// Settings → Integrations with one connected Kaneo account, drawn with
/// `chrome` in `window` and built with `cx`. Returns the view.
fn kaneo_account(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    kaneo::build(
        Some(KaneoAccountState::Connected),
        false,
        chrome,
        window,
        cx,
    )
}

/// Every surface of this file: each builds a view and opens one thing on it.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build: Build, act: Act| Surface {
        name,
        sizes: &GUIDE,
        chromes: Chromes::Both,
        build,
        act: Some(act),
    };
    vec![
        surface("guide-secrets-delete-question", fleet_share::rows, |d| {
            d.scroll_into_view("secret-row-add", "settings-pane");
            d.click("secret-delete-0");
            d.expect_dialog();
        }),
        surface("guide-secrets-share-question", fleet_share::rows, |d| {
            d.scroll_into_view("secret-row-add", "settings-pane");
            d.click("secret-only-here-1");
            d.expect_dialog();
        }),
        surface(
            "guide-secrets-encrypted-file-question",
            integrations_secrets::integrations,
            |d| {
                d.scroll_into_view("accept-weak-secret-store", "settings-pane");
                d.click("accept-weak-secret-store");
                d.expect_dialog();
            },
        ),
        surface("guide-issues-state-filter", issues_view::issues_view, |d| {
            d.click("linear-state-filter");
        }),
        surface("guide-kaneo-disconnect-question", kaneo_account, |d| {
            d.scroll_into_view("kaneo-accounts", "settings-pane");
            d.click("kaneo-disconnect");
            d.expect_dialog();
        }),
        surface("guide-gitlab-forge-menu", repo_settings::forge_row, |d| {
            d.scroll_into_view("git-forge", "settings-pane");
            d.scroll_down("settings-pane", 400.);
            d.click("git-forge");
        }),
    ]
}
