//! Builder C's scenes (plan §3.5): the right panel's four tabs (Agents with
//! an Orchestrator's delegation tree, a closed Leaf in it, and with none,
//! All files with folders open, Changes flat and by folder with every status and the
//! Conflicts group, Checks running, failing, ready, ready with work not
//! yet on the pull request, merged, refresh-failed,
//! with no pull request, with gh missing and while an agent works), a
//! missing worktree's banner,
//! the diff unified and split with
//! threads, a composer and a resolved thread, File mode, the Markdown
//! preview with its frontmatter and the Outside workspace badge, a pasted
//! picture taller than the surface, shrunk to fit, the merge
//! dialog with and without blockers, the discard dialog, the conflict
//! view, Go to File and the empty Changes tab, at every size, light and
//! dark, in both chromes, from fixture data alone.
//!
//! The diff, Markdown and conflict scenes show their code surface in a
//! preview tab of the chat tab strip, as Open Diff does (phase 10's
//! integration).

use ensemblr_client::{
    ContextUsage, DiscardPreview, DiscardScope, DiscardToken, FileMatch, FileRef, IndexState,
    SessionState, SessionSummary, WorkspacesEvent,
};
use ensemblr_core::review::merge::{Blocker, GitlabMergePolicy, ProjectMergeMethod, SquashOption};
use ensemblr_core::review::pr::PrPill;
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};
use gpui_component::WindowExt as _;

pub(super) mod activity;

use super::{Chromes, Scene, fixtures};
use crate::model::chat::TabKey;
use crate::model::layout;
use crate::model::review::PanelTab;
use crate::model::review::changes::Grouping;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};
use crate::ui::main_window::MainWindow;
use crate::ui::review::code_surface::CodeSurface;
use crate::ui::review::dialogs::{DiscardDialog, MergeDialog};
use crate::ui::review::file_search::FileSearch;
use crate::ui::review::fixtures as data;

/// A scene named `name` that `build` builds, at every size in both chromes.
fn scene(name: &'static str, build: fn(Chrome, &mut Window, &mut App) -> AnyView) -> Scene {
    Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    }
}

/// The review scenes for GitLab merge requests.
fn gitlab_scenes() -> Vec<Scene> {
    vec![
        scene("review-gitlab-checks-ready", |c, w, cx| {
            checks(c, w, cx, data::gitlab_checks(PrPill::Ready))
        }),
        scene("review-gitlab-checks-running", |c, w, cx| {
            checks(c, w, cx, data::gitlab_checks(PrPill::Checking))
        }),
        scene("review-gitlab-checks-failing", |c, w, cx| {
            checks(c, w, cx, data::gitlab_checks(PrPill::Failing))
        }),
        scene("review-gitlab-checks-warning-manual", |c, w, cx| {
            checks(c, w, cx, data::gitlab_warning_and_manual())
        }),
        scene("review-gitlab-checks-unknown-approvals", |c, w, cx| {
            checks(c, w, cx, data::gitlab_unknown_approvals())
        }),
        scene("review-gitlab-checks-awaiting-head", |c, w, cx| {
            checks(c, w, cx, data::gitlab_awaiting_head())
        }),
        scene("review-gitlab-checks-glab-missing", |c, w, cx| {
            checks(c, w, cx, data::glab_missing())
        }),
        scene("review-gitlab-checks-glab-signed-out", |c, w, cx| {
            checks(c, w, cx, data::glab_signed_out())
        }),
        scene("pr-merge-gitlab-squash-default", |c, w, cx| {
            merge_gitlab(c, w, cx, SquashOption::DefaultOn, Vec::new())
        }),
        scene("pr-merge-gitlab-squash-always", |c, w, cx| {
            merge_gitlab(c, w, cx, SquashOption::Always, Vec::new())
        }),
        scene("pr-merge-gitlab-squash-never", |c, w, cx| {
            merge_gitlab(c, w, cx, SquashOption::Never, Vec::new())
        }),
        scene("pr-merge-gitlab-blocked", |c, w, cx| {
            merge_gitlab(
                c,
                w,
                cx,
                SquashOption::DefaultOff,
                vec![Blocker::ChecksFailing {
                    names: vec!["unit".to_owned()],
                }],
            )
        }),
        scene("pr-merge-gitlab-queued", merge_gitlab_queued),
    ]
}

/// Every review scene.
pub(super) fn scenes() -> Vec<Scene> {
    let mut scenes = vec![
        scene("review-agents", agents),
        scene("review-agents-closed", agents_closed),
        scene("review-agents-empty", agents_empty),
        scene("agents-worktrees", agents_worktrees),
        scene("agents-worktree-one", agents_worktree_one),
        scene("changes-worktree-picker", changes_worktree_picker),
        scene("review-files", files),
        scene("review-files-icons", files_icons),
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
        scene("review-checks-unshipped", |c, w, cx| {
            checks(c, w, cx, data::unshipped())
        }),
        scene("review-checks-merged", |c, w, cx| {
            checks(c, w, cx, data::merged())
        }),
        scene("review-checks-draft", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Draft))
        }),
        scene("review-checks-closed", |c, w, cx| {
            checks(c, w, cx, data::checks(PrPill::Closed))
        }),
        scene("review-checks-agents-working", agents_working),
        scene("review-missing-worktree", missing_worktree),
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
        scene("review-diff-toggles-off", |c, w, cx| {
            diff_toggles(c, w, cx, false)
        }),
        scene("review-diff-toggles-on", |c, w, cx| {
            diff_toggles(c, w, cx, true)
        }),
        scene("review-markdown", markdown),
        scene("review-picture", picture),
        scene("review-conflict", conflict),
        scene("review-merge", |c, w, cx| merge(c, w, cx, Vec::new())),
        scene("review-merge-preparing", merge_preparing),
        scene("review-merge-blocked", |c, w, cx| {
            merge(
                c,
                w,
                cx,
                vec![Blocker::ChecksFailing {
                    names: vec!["test (linux)".to_owned(), "bench".to_owned()],
                }],
            )
        }),
        scene("review-discard", discard),
        scene("review-go-to-file", go_to_file),
        scene("review-go-to-file-no-match", go_to_file_no_match),
    ];
    scenes.extend(gitlab_scenes());
    scenes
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
    window_of(fixtures::crowded(), chrome, panel, tab, window, cx)
}

/// [`window`] over `app`.
fn window_of(
    app: AppState,
    chrome: Chrome,
    panel: bool,
    tab: PanelTab,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<MainWindow>, Entity<ReviewState>) {
    let app = cx.new(|_| app);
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

/// Session `n` of the Agents scene.
fn agent_id(n: u128) -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0a00 + n,
    ))
}

/// A Session of the selected Workspace in the Agents scene's delegation:
/// ranked `n`th, at `depth`, started by `parent`.
fn agent(
    n: u128,
    name: &str,
    (depth, parent): (u8, Option<u128>),
    state: SessionState,
    (used, said): (u64, &str),
) -> SessionSummary {
    SessionSummary {
        name: Some(name.to_owned()),
        rank: format!("{n:0>4}"),
        depth,
        parent: parent.map(agent_id),
        thinking: Some(ThinkingLevel::High),
        last_line: said.to_owned(),
        context: Some(ContextUsage {
            used,
            window: 200_000,
        }),
        ..SessionSummary::new(
            agent_id(n),
            workspace_id(fixtures::SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            state,
        )
    }
}

/// The selected Workspace's Orchestrator, its Manager with two Leaves and a
/// third that closed, a second chat, and a second Orchestrator with a
/// Manager of its own, its tree in another hue; the Manager's tab is open.
fn agents_app() -> AppState {
    let mut app = fixtures::idle_selected();
    let sessions = vec![
        agent(
            1,
            "Ship the Agents panel",
            (0, None),
            SessionState::Running,
            (128_400, "Waiting on the Manager's two Leaves."),
        ),
        agent(
            2,
            "Build the Agents tab",
            (1, Some(1)),
            SessionState::Running,
            (74_000, "Splitting the work between two Leaves."),
        ),
        SessionSummary {
            unread: 3,
            ..agent(
                3,
                "Write the model tests",
                (2, Some(2)),
                SessionState::Idle,
                (24_000, "Added six tests for the row order."),
            )
        },
        agent(
            4,
            "Wire the strip",
            (2, Some(2)),
            SessionState::AwaitingApproval,
            (41_500, "Wants to run cargo fmt."),
        ),
        SessionSummary {
            closed_at: Some(1_700_000_000_000),
            ..agent(
                5,
                "Check the narrow strip",
                (2, Some(2)),
                SessionState::Closed,
                (62_000, "The strip fits at 320 px."),
            )
        },
        agent(
            6,
            "Review the diff",
            (0, None),
            SessionState::Idle,
            (9_800, "Nothing else to review."),
        ),
        agent(
            7,
            "Triage the backlog",
            (0, None),
            SessionState::Idle,
            (31_000, "Two issues left to sort."),
        ),
        agent(
            8,
            "Sort the Linear issues",
            (1, Some(7)),
            SessionState::Running,
            (18_200, "Labelling the bugs."),
        ),
    ];
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
    app.chat_mut()
        .workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .active = Some(TabKey::Session(agent_id(2)));
    app
}

/// The Agents tab over two Orchestrators' trees, each in its hue, the
/// closed Leaf hidden, its models named from the catalogue.
fn agents(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    agents_window(false, chrome, w, cx)
}

/// The same with the closed agents shown by the toggle at the strip's end.
fn agents_closed(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    agents_window(true, chrome, w, cx)
}

/// The Agents scene, the closed agents shown or not.
fn agents_window(show_closed: bool, chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window_of(agents_app(), chrome, true, PanelTab::Agents, w, cx);
    let app = review.read(cx).app().clone();
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        let catalogue = super::chat::composer::catalogue();
        config.update(cx, |config, cx| config.set_catalogue(catalogue, cx));
    }
    review.update(cx, |review, cx| {
        review.update_view(
            workspace_id(fixtures::SELECTED),
            |view| view.show_closed_agents = show_closed,
            cx,
        );
    });
    main.into()
}

/// The Agents tab of a Workspace with no Session.
fn agents_empty(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    window_of(
        fixtures::idle_selected(),
        chrome,
        true,
        PanelTab::Agents,
        w,
        cx,
    )
    .0
    .into()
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

/// All files with a root of every kind of file the icons tell apart.
fn files_icons(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::AllFiles, w, cx);
    review.update(cx, |review, cx| {
        let workspace = workspace_id(fixtures::SELECTED);
        for listing in data::mixed_listings() {
            review.receive_listing(workspace, listing, 0, cx);
        }
        review.update_view(
            workspace,
            |view| {
                for dir in [".github", "src"] {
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
    // A compact chain too long for the panel, to show it gives up its start.
    let mut list = data::quiet_changes();
    list.files
        .push(crate::model::review::changes::testing::file(
            "apps/ensemblr/crates/ensemblr-app/src/ui/chat/composer/toolbar.rs",
            ensemblr_core::review::ChangeStatus::Modified,
            29,
            20,
        ));
    review.update(cx, |review, cx| {
        review.receive_changes(list, cx);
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

/// The Checks tab over `checks`, no agent at work in the Workspace, so
/// the title band's PR band shows its buttons.
fn checks(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    checks: ensemblr_client::ChecksView,
) -> AnyView {
    checks_in(fixtures::idle_selected(), chrome, w, cx, checks)
}

/// A ready PR while the Workspace's agent works: a spinner holds the PR
/// band's action.
fn agents_working(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    checks_in(
        fixtures::crowded(),
        chrome,
        w,
        cx,
        data::checks(PrPill::Ready),
    )
}

/// The Checks tab of `app`'s selected Workspace over `checks`.
fn checks_in(
    app: AppState,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    checks: ensemblr_client::ChecksView,
) -> AnyView {
    let (main, review) = window_of(app, chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_changes(data::quiet_changes(), cx);
        review.receive_checks(Box::new(checks), cx);
    });
    main.into()
}

/// The selected Workspace's worktree gone: the banner over the chat tabs,
/// the hairline under it, and its pull request's band still in the title
/// band.
fn missing_worktree(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    checks_in(
        fixtures::missing_worktree(),
        chrome,
        w,
        cx,
        data::checks(PrPill::Checking),
    )
}

/// A surface scene: the window, its panel as `panel` says on Changes,
/// and `content` previewed as `preview` in a preview tab in front.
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

/// The diff with the panel closed, so the toolbar has room for its icon
/// toggles: Wrap, Show hidden and Whole file all `on`, or all off.
fn diff_toggles(chrome: Chrome, w: &mut Window, cx: &mut App, on: bool) -> AnyView {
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

/// A pasted picture opened from its chip: taller than the surface, so it
/// shows shrunk to fit, the binary notice above it.
fn picture(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let path = ".context/attachments/ab/ensemblr-paste-1-0.png";
    let preview = Preview::File {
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
fn tall_picture() -> std::path::PathBuf {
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
pub(super) fn conflict(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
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
    let pill = if blockers.is_empty() {
        PrPill::Ready
    } else {
        PrPill::Failing
    };
    let checks = data::checks(pill);
    let mut preview = crate::model::review::merge::testing::preview(blockers);
    // The dialog counts the checks the panel behind it lists.
    if let Some(pr) = &checks.pr {
        preview.checks.clone_from(&pr.checks);
    }
    review.update(cx, |review, cx| review.receive_checks(Box::new(checks), cx));
    let dialog = cx.new(|_| MergeDialog::showing(review, preview));
    // After the window's root exists: a dialog lives on it. It opens as the
    // app opens it, so it sits and looks as it does there.
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_merge(dialog, window, cx);
    });
    main.into()
}

/// The merge dialog of a GitLab merge request, its project's squash
/// setting `squash`: no override, however the checks stand.
fn merge_gitlab(
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
    squash: SquashOption,
    blockers: Vec<Blocker>,
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    let pill = if blockers.is_empty() {
        PrPill::Ready
    } else {
        PrPill::Failing
    };
    let checks = data::gitlab_checks(pill);
    let policy = GitlabMergePolicy {
        method: ProjectMergeMethod::FastForward,
        squash,
    };
    let mut preview = crate::model::review::merge::testing::gitlab_preview(blockers, policy);
    if let Some(pr) = &checks.pr {
        preview.checks.clone_from(&pr.checks);
    }
    review.update(cx, |review, cx| review.receive_checks(Box::new(checks), cx));
    let dialog = cx.new(|_| MergeDialog::showing(review, preview));
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_merge(dialog, window, cx);
    });
    main.into()
}

/// The toast a merge request queued for a merge train leaves.
fn merge_gitlab_queued(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::gitlab_checks(PrPill::Ready)), cx);
    });
    let said = crate::strings::review::dialogs::merged_on(
        &ensemblr_core::review::merge::MergeOutcome::Queued { number: 482 },
        Some(ensemblr_core::forge::Forge::Gitlab),
    );
    w.defer(cx, move |window, cx| {
        window.push_notification(
            gpui_component::notification::Notification::success(said),
            cx,
        );
    });
    main.into()
}

/// The merge dialog while GitHub is asked: the summary's layout, with
/// bars where its answers go.
fn merge_preparing(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Checks, w, cx);
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(data::checks(PrPill::Ready)), cx);
    });
    let dialog = cx.new(|_| MergeDialog::preparing(review));
    w.defer(cx, move |window, cx| {
        crate::ui::review::dialogs::show_merge(dialog, window, cx);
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
        crate::ui::review::dialogs::show_discard(dialog, title, window, cx);
    });
    main.into()
}

fn go_to_file(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let found = |path: &str, positions: Vec<u32>| FileMatch {
        path: path.into(),
        dir: false,
        positions,
    };
    let matches = vec![
        found("src/state/review.rs", vec![10, 11, 12, 13, 14, 15]),
        found("src/ui/review/changes.rs", vec![7, 8, 9, 10, 11, 12]),
        found("src/ui/review/code_surface.rs", vec![7, 8, 9, 10, 11, 12]),
        found(
            "docs/plan/phase-10-review-and-prs.md",
            vec![19, 20, 21, 22, 23, 24],
        ),
    ];
    searching("review", matches, chrome, w, cx)
}

/// Go to File with a query nothing in the worktree matches.
fn go_to_file_no_match(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    searching("qxz", Vec::new(), chrome, w, cx)
}

/// Go to File open over the review, `query` typed and `matches` found.
fn searching(
    query: &'static str,
    matches: Vec<FileMatch>,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (main, review) = window(chrome, true, PanelTab::Changes, w, cx);
    w.defer(cx, move |window, cx| {
        let search = cx.new(|cx| FileSearch::new(review, window, cx));
        search.update(cx, |search, cx| {
            search
                .input()
                .update(cx, |input, cx| input.set_value(query, window, cx));
            search.receive(matches, IndexState::Ready, cx);
        });
        crate::ui::review::file_search::show(search, window, cx);
    });
    main.into()
}

/// Child worktree `n` of the selected Workspace in the worktree scenes.
fn child_id(n: u128) -> ensemblr_core::WorktreeId {
    ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0b00 + n,
    ))
}

/// The selected Workspace with three children: one working with commits
/// ahead and files uncommitted, one that conflicted, and one merged whose
/// closed Session is still listed.
#[expect(clippy::unwrap_used, reason = "fixture names and ids are valid")]
fn child_worktrees() -> Vec<ensemblr_client::WorktreeSummary> {
    use ensemblr_core::{BranchName, WorktreeName, WorktreeState};
    let child = |n: u128, name: &str, state| ensemblr_client::WorktreeSummary {
        id: child_id(n),
        name: WorktreeName::new(name).unwrap(),
        branch: BranchName::new(format!("you/alpha--{name}")).unwrap(),
        state,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: 0,
        working: 0,
        path: None,
    };
    vec![
        ensemblr_client::WorktreeSummary {
            ahead: Some(3),
            behind: Some(1),
            dirty: Some(2),
            sessions: 2,
            working: 1,
            ..child(1, "agents-panel", WorktreeState::Live)
        },
        ensemblr_client::WorktreeSummary {
            ahead: Some(2),
            behind: Some(0),
            dirty: Some(0),
            sessions: 1,
            ..child(2, "model-tests", WorktreeState::Live)
        },
        ensemblr_client::WorktreeSummary {
            ahead: Some(4),
            ..child(
                3,
                "old-spike",
                WorktreeState::Merged {
                    commit: ensemblr_core::bundle::GitOid::parse(&"b".repeat(40)).unwrap(),
                },
            )
        },
    ]
}

/// The Agents scene's delegation spread over the root and the children:
/// the Orchestrator in the root, its Manager in a child, a Leaf of that
/// Manager back in the root, another chat in the second child and a closed
/// one in the merged child.
fn agents_worktrees_app() -> AppState {
    agents_worktrees_placed(child_worktrees(), &[(2, 1), (3, 1), (6, 2), (5, 3)])
}

/// The Agents scene with `children` on the Workspace and each `(session,
/// child)` of `places` running in its child.
fn agents_worktrees_placed(
    children: Vec<ensemblr_client::WorktreeSummary>,
    places: &[(u128, u128)],
) -> AppState {
    let mut app = agents_app();
    let id = workspace_id(fixtures::SELECTED);
    if let Some(mut summary) = app.store().workspace(id).cloned() {
        summary.children = children;
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
    let mut sessions: Vec<SessionSummary> = app.store().sessions_of(id).cloned().collect();
    for (session, worktree) in places
        .iter()
        .map(|(session, child)| (agent_id(*session), Some(child_id(*child))))
    {
        if let Some(found) = sessions.iter_mut().find(|found| found.id == session) {
            found.worktree = worktree;
        }
    }
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
    app
}

/// The Agents tab with its rows marked by worktree: two live children and
/// a merged one, a delegation tree running across the root and the first
/// child, and the last merge back of the second child refused for
/// conflicts, its mark in the failed ink.
fn agents_worktrees(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    agents_worktrees_window(agents_worktrees_app(), true, chrome, w, cx)
}

/// The Agents tab with one child: the Manager and a Leaf of its tree work
/// in it, the rest in the root.
fn agents_worktree_one(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let one = child_worktrees().into_iter().take(1).collect();
    agents_worktrees_window(
        agents_worktrees_placed(one, &[(2, 1), (3, 1)]),
        false,
        chrome,
        w,
        cx,
    )
}

/// The Agents tab over `app`, the models named, a refused merge back on the
/// second child and the closed agents shown as `show_closed` says.
fn agents_worktrees_window(
    app: AppState,
    show_closed: bool,
    chrome: Chrome,
    w: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (main, review) = window_of(app, chrome, true, PanelTab::Agents, w, cx);
    let app = review.read(cx).app().clone();
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        let catalogue = super::chat::composer::catalogue();
        config.update(cx, |config, cx| config.set_catalogue(catalogue, cx));
    }
    review.update(cx, |review, cx| {
        review.set_merge_refusal(
            child_id(2),
            ensemblr_core::worktree::MergeRefusal::Conflicts {
                files: (1..=7)
                    .map(|n| format!("crates/app/src/file{n}.rs"))
                    .collect(),
            },
            cx,
        );
        review.update_view(
            workspace_id(fixtures::SELECTED),
            |view| view.show_closed_agents = show_closed,
            cx,
        );
    });
    main.into()
}

/// Changes with a child worktree picked: the picker names it and the rows
/// carry no Viewed marks.
fn changes_worktree_picker(chrome: Chrome, w: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window_of(
        agents_worktrees_app(),
        chrome,
        true,
        PanelTab::Changes,
        w,
        cx,
    );
    review.update(cx, |review, cx| {
        review.pick_worktree(workspace_id(fixtures::SELECTED), Some(child_id(1)), cx);
    });
    main.into()
}
