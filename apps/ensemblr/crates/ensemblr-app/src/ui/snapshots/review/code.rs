//! The scenes of the code surface: the diff, the Markdown preview, a
//! picture and the conflict view.

use ensemblr_client::FileRef;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::{data, fixtures, window, workspace_id};
use crate::model::review::PanelTab;
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};
use crate::ui::review::code_surface::CodeSurface;

/// A surface scene: the window, its panel as `panel` says on Changes,
/// and `content` previewed as `preview` in a preview tab in front.
pub(super) fn surface(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    panel: bool,
    preview: Preview,
    content: Content,
    setup: impl FnOnce(&Entity<ReviewState>, &Entity<CodeDoc>, &mut Window, &mut App),
) -> AnyView {
    let (main, review) = window(chrome, panel, PanelTab::Changes, w, cx);
    let doc = cx.new(|cx| CodeDoc::offline(review.clone(), preview.clone(), content, cx));
    let surface = cx.new(|cx| CodeSurface::showing(review.clone(), doc.clone(), cx));
    setup(&review, &doc, w, cx);
    let chat = main.read(cx).chat().clone();
    // Once the window has drawn its strip, as a preview opened later would.
    w.defer(cx, move |_, cx| {
        chat.update(cx, |chat, cx| chat.show_surface(preview, surface, cx));
    });
    main.into()
}

/// The preview of the diff of `path` in the selected Workspace.
pub(super) fn diff_preview(path: &str) -> Preview {
    Preview::Diff {
        worktree: None,
        workspace: workspace_id(fixtures::SELECTED),
        source: data::SOURCE,
        path: ensemblr_core::RepoPath::parse(path).unwrap_or_else(|_| panic!("{path} is a path")),
    }
}

/// The unified diff with threads and a composer open.
pub(super) fn diff_unified(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    surface(
        chrome,
        w,
        cx,
        true,
        diff_preview(data::DIFF_PATH),
        data::diff_content(),
        |_, doc, w, cx| {
            doc.update(cx, |doc, cx| {
                doc.take_words(data::words(), cx);
                doc.start_comment(Some((ensemblr_core::review::anchor::Side::New, 33)), w, cx);
            });
        },
    )
}

/// The split diff with threads.
pub(super) fn diff_split(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    surface(
        chrome,
        w,
        cx,
        false,
        diff_preview(data::DIFF_PATH),
        data::diff_content(),
        |review, doc, _, cx| {
            review.update(cx, |review, cx| {
                review.set_prefs(|prefs| prefs.split = true, cx);
            });
            doc.update(cx, |doc, cx| doc.take_words(data::words(), cx));
        },
    )
}

/// The diff with the whole file shown.
pub(super) fn diff_whole(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    surface(
        chrome,
        w,
        cx,
        true,
        diff_preview(data::DIFF_PATH),
        data::diff_content(),
        |review, _, _, cx| {
            review.update(cx, |review, cx| {
                review.set_prefs(|prefs| prefs.whole = true, cx);
            });
        },
    )
}

/// The diff with the panel closed, so the toolbar has room for its icon
/// toggles: Wrap, Show hidden and Whole file all `on`, or all off.
pub(super) fn diff_toggles(chrome: Chrome, w: &mut Window, cx: &mut App, on: bool) -> AnyView {
    surface(
        chrome,
        w,
        cx,
        false,
        diff_preview(data::DIFF_PATH),
        data::diff_content(),
        move |review, _, _, cx| {
            review.update(cx, |review, cx| {
                review.set_prefs(
                    |prefs| {
                        prefs.wrap = on;
                        prefs.hidden = on;
                        prefs.whole = on;
                    },
                    cx,
                );
            });
        },
    )
}

/// The Markdown preview of a file outside the Workspace.
pub(super) fn markdown(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let preview = Preview::File {
        worktree: None,
        workspace: workspace_id(fixtures::SELECTED),
        file: FileRef::External {
            path: "~/notes/release-0.3.md".into(),
        },
    };
    surface(
        chrome,
        w,
        cx,
        true,
        preview,
        data::notes_content(),
        |_, _, _, _| {},
    )
}

/// A pasted picture opened from its chip: taller than the surface, so it
/// shows shrunk to fit, the binary notice above it.
pub(super) fn picture(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let path = ".context/attachments/ab/ensemblr-paste-1-0.png";
    let preview = Preview::File {
        worktree: None,
        workspace: workspace_id(fixtures::SELECTED),
        file: FileRef::Workspace {
            path: ensemblr_core::RepoPath::parse(path).unwrap_or_else(|_| panic!("a path")),
        },
    };
    surface(
        chrome,
        w,
        cx,
        true,
        preview,
        data::picture_content(),
        |_, doc, _, cx| doc.update(cx, |doc, _| doc.set_picture(tall_picture())),
    )
}

/// A picture three times as tall as wide, written once per run.
pub(super) fn tall_picture() -> std::path::PathBuf {
    static FILE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        let (width, height) = (400, 1200);
        let picture = image::RgbaImage::from_fn(width, height, |x, y| {
            let band = u8::try_from(y * 6 / height).unwrap_or(0);
            let edge = x < 16 || x >= width - 16 || y < 16 || y >= height - 16;
            if edge {
                image::Rgba([40, 40, 48, 255])
            } else {
                image::Rgba([90 + band * 25, 150, 220 - band * 20, 255])
            }
        });
        fixtures::picture_file("tall.png", &picture)
    })
    .clone()
}

/// A conflicted file's split diff, in `chrome`, in the window `w` through
/// `cx`.
pub(in crate::ui::snapshots) fn conflict(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let preview = Preview::Conflict {
        workspace: workspace_id(fixtures::SELECTED),
        path: ensemblr_core::RepoPath::parse("src/merge.rs").unwrap_or_else(|_| panic!("a path")),
    };
    surface(
        chrome,
        w,
        cx,
        false,
        preview,
        data::conflict_content(),
        |review, _, _, cx| {
            review.update(cx, |review, cx| {
                review.set_prefs(|prefs| prefs.split = true, cx);
            });
        },
    )
}
