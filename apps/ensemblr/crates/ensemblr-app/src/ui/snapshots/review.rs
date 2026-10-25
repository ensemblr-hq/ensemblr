//! Builder C's scenes (plan §3.5): the right panel's three tabs (All files
//! with folders open, Changes flat and by folder with every status and the
//! Conflicts group, Checks running, failing, ready, refresh-failed, with no
//! pull request and with gh missing), the diff unified and split with
//! threads, a composer and a resolved thread, File mode, the Markdown
//! preview with its frontmatter and the Outside workspace badge, the merge
//! dialog with and without blockers, the discard dialog, the conflict
//! view, Go to File and the empty Changes tab, at every size, light and
//! dark, in both chromes, from fixture data alone.
//!
//! Until phase 8's tab strip hosts the code surface in the centre, the
//! diff scenes lay it over the centre of the real Main window, where the
//! strip will put it.

use ensemblr_client::{DiscardPreview, DiscardScope, DiscardToken, FileMatch, FileRef, IndexState};
use ensemblr_core::review::merge::Blocker;
use ensemblr_core::review::pr::PrPill;
use ensemblr_ui::chrome::PANEL_INSET;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::{self, Chrome};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use gpui_component::WindowExt as _;

use super::{Chromes, Scene, fixtures};
use crate::model::layout;
use crate::model::review::PanelTab;
use crate::model::review::changes::Grouping;
use crate::model::workspaces::testing::workspace_id;
use crate::state::layout::Layout;
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};
use crate::ui::main_window::MainWindow;
use crate::ui::review::code_surface::CodeSurface;
use crate::ui::review::dialogs::{DiscardDialog, MergeDialog};
use crate::ui::review::file_search::FileSearch;
use crate::ui::review::fixtures as data;

/// Every review scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("review-files", files),
        scene("review-changes", changes),
        scene("review-changes-folders", changes_folders),
        scene("review-changes-empty", changes_empty),
        scene("review-checks-running", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Checking))
        }),
        scene("review-checks-failing", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Failing))
        }),
        scene("review-checks-ready", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Ready))
        }),
        scene("review-checks-refresh-failed", |c, w, cx| {
            checks(c, w, cx, data::refresh_failed())
        }),
        scene("review-checks-no-pr", |c, w, cx| {
            checks(c, w, cx, data::no_pr())
        }),
        scene("review-checks-gh-missing", |c, w, cx| {
            checks(c, w, cx, data::gh_missing())
        }),
        scene("review-diff-unified", diff_unified),
        scene("review-diff-split", diff_split),
        scene("review-diff-whole", diff_whole),
        scene("review-markdown", markdown),
        scene("review-conflict", conflict),
        scene("review-merge", |c, w, cx| merge(c, w, cx, Vec::new())),
        scene("review-merge-blocked", |c, w, cx| {
            merge(
                c,
                w,
                cx,
                vec![Blocker::ChecksFailing {
                    names: vec!["test (linux)".to_owned()],
                }],
            )
        }),
        scene("review-discard", discard),
        scene("review-go-to-file", go_to_file),
    ]
}

/// Whether the sidebar and the right panel both fit at this width: below
/// that, the scenes hide the sidebar so the panel shows (DL §3.1).
fn both_fit(window: &Window) -> bool {
    layout::both_fit(
        window.viewport_size().width.as_f32(),
        crate::state::layout::SIDEBAR_WIDTH,
    )
}

/// The crowded Main window with the right panel open on `tab`, its review
/// fed from the fixtures.
fn window(
    chrome: Chrome,
    panel: bool,
    tab: PanelTab,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<MainWindow>, Entity<ReviewState>) {
    let app = cx.new(|_| fixtures::crowded());
    let fits = both_fit(window);
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.open.right_panel = panel;
                saved.open.sidebar = !panel || fits;
            },
            cx,
        );
    });
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let review = main.read(cx).review().clone();
    let workspace = workspace_id(fixtures::SELECTED);
    review.update(cx, |review, cx| {
        review.receive_changes(data::changes(), cx);
        review.receive_review(Box::new(data::review()), cx);
        review.receive_commits(data::commits(), cx);
        for listing in data::listings() {
            review.receive_listing(workspace, listing, 0, cx);
        }
        review.update_view(workspace, |view| view.tab = tab, cx);
    });
    (main, review)
}

fn files(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::AllFiles, w, cx);
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        review.update_view(
            workspace,
            |view| {
                for dir in ["src", "src/ui"] {
                    if let Ok(dir) = ensemblr_core::RepoPath::parse(dir) {
                        view.tree.toggle(&dir);
                    }
                }
            },
            cx,
        );
    });
    main.into()
}

fn changes(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    window(chrome, true, PanelTab::Changes, w, cx).0.into()
}

fn changes_folders(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    review.update(cx, |review, cx| {
        review.receive_changes(data::quiet_changes(), cx);
        review.update_view(
            workspace_id(fixtures::SELECTED),
            |view| view.grouping = Grouping::Folders,
            cx,
        );
    });
    main.into()
}

fn changes_empty(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    review.update(cx, |review, cx| {
        review.receive_changes(data::no_changes(), cx);
    });
    main.into()
}

fn checks(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    checks: ensemblr_client::ChecksView,
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_changes(data::quiet_changes(), cx);
        review.receive_checks(Box::new(checks), cx);
    });
    main.into()
}

/// The Main window with a code surface over its centre.
struct SurfaceScene {
    main: Entity<MainWindow>,
    surface: Entity<CodeSurface>,
    /// The centre's box: left, top, width, height.
    centre: (f32, f32, f32, f32),
}

impl Render for SurfaceScene {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let (left, top, width, height) = self.centre;
        div().size_full().relative().child(self.main.clone()).child(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .rounded_tl(px(ensemblr_ui::chrome::PANEL_RADIUS - 1.))
                .overflow_hidden()
                .child(self.surface.clone()),
        )
    }
}

/// The centre's box at this window size, the sidebar and the right
/// panel as `panel` and the fit say (DL §3.3).
fn centre(window: &Window, panel: bool) -> (f32, f32, f32, f32) {
    let size = window.viewport_size();
    let (width, height) = (size.width.as_f32(), size.height.as_f32());
    let sidebar = !panel || both_fit(window);
    let regions = layout::regions(
        width,
        height,
        crate::state::layout::SIDEBAR_WIDTH,
        sidebar,
        panel,
    );
    let left = regions.sidebar.unwrap_or(PANEL_INSET) + 1.;
    let top = title_bar::HEIGHT + 1.;
    // The panel's inset and its two edges, then the dock's 28 px bar and
    // its hairline.
    let tall = height - title_bar::HEIGHT - PANEL_INSET - 2. - 28. - 1.;
    (left, top, regions.centre, tall)
}

/// A surface scene: the window, its panel as `panel` says on Changes,
/// and `content` previewed as `preview` over the centre.
fn surface(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    panel: bool,
    preview: Preview,
    content: Content,
    setup: impl FnOnce(&Entity<ReviewState>, &Entity<CodeDoc>, &mut Window, &mut App),
) -> AnyView {
    let (main, review) = window(chrome, panel, PanelTab::Changes, w, cx);
    let doc = cx.new(|cx| CodeDoc::offline(review.clone(), preview, content, cx));
    let surface = cx.new(|cx| CodeSurface::showing(review.clone(), doc.clone(), cx));
    setup(&review, &doc, w, cx);
    let centre = centre(w, panel);
    cx.new(|_| SurfaceScene {
        main,
        surface,
        centre,
    })
    .into()
}

fn diff_preview(path: &str) -> Preview {
    Preview::Diff {
        workspace: workspace_id(fixtures::SELECTED),
        source: data::SOURCE,
        path: ensemblr_core::RepoPath::parse(path).unwrap_or_else(|_| panic!("{path} is a path")),
    }
}

fn diff_unified(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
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

fn diff_split(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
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

fn diff_whole(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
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

fn markdown(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let preview = Preview::File {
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

fn conflict(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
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

fn merge(chrome: Chrome, w: &mut Window, cx: &mut App, blockers: Vec<Blocker>) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::checks(PrPill::Ready)), cx);
    });
    let preview = crate::model::review::merge::testing::preview(blockers);
    let title = crate::strings::review::dialogs::merge_title(preview.pr.number);
    let dialog = cx.new(|_| MergeDialog::showing(review, preview));
    // After the window's root exists: a dialog lives on it.
    w.defer(cx, move |window, cx| {
        window.open_dialog(cx, move |modal, _, _| {
            modal
                .width(px(560.))
                .title(title.clone())
                .child(dialog.clone())
        });
    });
    main.into()
}

fn discard(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    let preview = DiscardPreview {
        tracked: 3,
        untracked: 1,
        token: DiscardToken("fixture".to_owned()),
        sessions_running: 1,
    };
    let dialog = cx.new(|_| DiscardDialog::showing(review, DiscardScope::AllUncommitted, preview));
    let title = crate::strings::review::dialogs::discard_title(None);
    w.defer(cx, move |window, cx| {
        window.open_dialog(cx, move |modal, _, _| {
            modal
                .width(px(440.))
                .title(title.clone())
                .child(dialog.clone())
        });
    });
    main.into()
}

fn go_to_file(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    w.defer(cx, move |window, cx| {
        let search = cx.new(|cx| FileSearch::new(review, window, cx));
        search.update(cx, |search, cx| {
            search
                .input()
                .update(cx, |input, cx| input.set_value("review", window, cx));
            let found = |path: &str, positions: Vec<u32>| FileMatch {
                path: path.into(),
                dir: false,
                positions,
            };
            search.receive(
                vec![
                    found("src/state/review.rs", vec![10, 11, 12, 13, 14, 15]),
                    found("src/ui/review/changes.rs", vec![7, 8, 9, 10, 11, 12]),
                    found("src/ui/review/code_surface.rs", vec![7, 8, 9, 10, 11, 12]),
                    found(
                        "docs/plan/phase-10-review-and-prs.md",
                        vec![19, 20, 21, 22, 23, 24],
                    ),
                ],
                IndexState::Ready,
                cx,
            );
        });
        let top = window.viewport_size().height * 0.15;
        window.open_dialog(cx, move |modal, _, _| {
            modal
                .width(px(640.))
                .margin_top(top)
                .close_button(false)
                .child(search.clone())
        });
    });
    main.into()
}
