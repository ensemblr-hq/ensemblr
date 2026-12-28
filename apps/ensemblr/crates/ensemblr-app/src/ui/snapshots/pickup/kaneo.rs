//! Issue pickup with a Kaneo account whose projects can be added.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{blocks, container, file, read, scene, scope, table, usual, usual_list};

/// The usual pickups with a Kaneo account connected, none of its projects
/// picked, so Add Kaneo project has two to offer. Drawn with `chrome` in
/// `window` and built with `cx`. Returns the view.
pub(in crate::ui::snapshots) fn offered(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut shown = usual(Some(usual_list()), file(&blocks(), scope()));
    shown.sources.kaneo = read(vec![table(
        "Studio",
        vec![
            container("kaneo-web", "WEB", "Website", &["To do", "Done"]),
            container("kaneo-docs", "DOC", "Docs", &["To do", "Done"]),
        ],
        &[],
    )]);
    scene(shown, chrome, window, cx)
}
