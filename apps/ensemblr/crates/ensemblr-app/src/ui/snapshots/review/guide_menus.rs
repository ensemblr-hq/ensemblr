//! The guide's GitLab shots of the title band's ⋮ menu: before a merge
//! request and on a failing one.

use ensemblr_client::ChecksView;
use ensemblr_core::review::pr::PrPill;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::panels::checks;
use crate::ui::review::fixtures as data;
use crate::ui::snapshots::Chromes;
use crate::ui::snapshots::surface::{Act, Build, Surface};

/// The one size the guide's shots are taken at.
const GUIDE: [(&str, f32, f32); 1] = [SIZES[2]];

/// A pushed GitLab branch with no merge request. Returns its Checks.
fn unopened() -> ChecksView {
    let mut shown = data::gitlab_checks(PrPill::Open);
    shown.pr = None;
    shown
}

/// The Checks tab of [`unopened`], drawn with `chrome` in `window` and built
/// with `cx`. Returns the view.
fn before_request(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    checks(chrome, window, cx, unopened())
}

/// The Checks tab of a failing merge request, drawn with `chrome` in `window`
/// and built with `cx`. Returns the view.
fn failing_request(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    checks(chrome, window, cx, data::gitlab_checks(PrPill::Failing))
}

/// Both surfaces: each opens the ⋮ menu.
pub(crate) fn surfaces() -> Vec<Surface> {
    let surface = |name, build: Build| {
        let act: Act = |d| d.click("pr-more");
        Surface {
            name,
            sizes: &GUIDE,
            chromes: Chromes::Both,
            build,
            act: Some(act),
        }
    };
    vec![
        surface("guide-gitlab-menu-before-request", before_request),
        surface("guide-gitlab-menu-open-request", failing_request),
    ]
}
