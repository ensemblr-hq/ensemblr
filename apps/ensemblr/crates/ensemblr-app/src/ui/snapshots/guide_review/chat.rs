//! The chat pictures of the guides: the Review Session and a terminal
//! selection attached to the composer.

use std::path::PathBuf;

use ensemblr_client::SessionDetail;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Message;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::guide;
use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::chat::composer::{
    MakeTimeline, app_with, chat_window, open_session, three_tabs, timeline_window,
};
use crate::ui::snapshots::chat::fixtures::{prompt, text};
use crate::ui::snapshots::surface::Surface;

/// What the Review Session is sent.
const BRIEF: &str = "Review the changes on `you/login-redirect` against `main`, as the reviewer who has to \
     approve them. If this repository has its own review skill, command or instructions, follow \
     them first. Look for bugs, missing tests, and code that doesn't fit how the repository \
     already does things. Report what you find, the most important first, and change nothing.";

/// The first findings the reviewing agent writes back.
const FINDINGS: &str = "Two findings so far.\n\n\
1. **`src/state/review.rs:30`** `reconcile` runs on every notify from the app. Return early when \
the shown Workspace did not change.\n\
2. **`src/ui/changes.rs:118`** A renamed file keeps the viewed mark of its old path.\n\n\
I am reading the rest of the diff now.";

/// Returns this file's scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide("guide-rev-review-session", review_session, None),
        guide("guide-rev-terminal-selection", terminal_selection, None),
    ]
}

/// A chat tab named Review holding the sent brief and the first findings.
fn review_session(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut tabs = three_tabs();
    if let Some(open) = tabs.first_mut() {
        open.name = Some("Review".to_owned());
    }
    let app = app_with(tabs, TabKey::Session(open_session()), None);
    let make: MakeTimeline = Box::new(|session, cx| {
        let rows = vec![prompt(1, 1, BRIEF), text(2, 1, FINDINGS)];
        cx.new(|_| {
            SessionTimeline::with_rows(session, rows, Vec::new(), Some(SessionDetail::default()))
        })
    });
    timeline_window(app, Some(make), chrome, window, cx, |_, _, _, _| {})
}

/// A composer holding the text selected in a terminal.
fn terminal_selection(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let words = "Why does the dev server log this warning? ";
    let selection = Attachment {
        kind: AttachmentKind::Text,
        name: crate::strings::terminals::SELECTION.get().to_owned(),
        path: PathBuf::from(".context/attachments/3f9a/Terminal selection"),
        bytes: 1_240,
        preview: Some(
            "warn  Fast Refresh had to perform a full reload.\n  see ./app/pricing/page.tsx"
                .to_owned(),
        ),
    };
    let draft = Draft {
        cursor: words.len(),
        message: Message {
            text: words.to_owned(),
            tokens: Vec::new(),
            tray: vec![selection],
        },
        ..Draft::default()
    };
    let app = app_with(three_tabs(), TabKey::Session(open_session()), Some(draft));
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}
