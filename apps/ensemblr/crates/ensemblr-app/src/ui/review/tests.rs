//! The review views' behaviour (contract part C): the rows fill the list
//! one for one, a gap opens by splicing, the composer posts `AddComments`,
//! the merge dialog takes two steps, and Add to chat and Open diff ask the
//! chat and the tab strip.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::merge::Blocker;
use ensemblr_core::review::pr::{CheckState, PrPill, PrState};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::{Value, json};

use super::commands::on_file;
use super::dialogs::{MERGE_BODY, MergeDialog, MergeStep, show_merge};
use crate::command::review::ReviewCommand;
use crate::model::review::checks::testing::check;
use crate::model::review::diff_rows::DiffRow;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::layout::Layout;
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState, ToChat};

/// An offline app showing Workspace 1, and its review side.
pub(super) fn offline(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<ReviewState>) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(ensemblr_client::WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "Review the diff")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
        app.select(workspace_id(1), cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    let review = cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx));
    (app, review)
}

fn diff_preview() -> Preview {
    Preview::Diff {
        worktree: None,
        workspace: workspace_id(1),
        source: ensemblr_core::review::DiffSource::AllChanges,
        path: ensemblr_core::RepoPath::parse("src/state/review.rs").unwrap(),
    }
}

/// The diff fixture the snapshots draw.
fn diff_content() -> Content {
    super::fixtures::diff_content()
}

/// Where the app looks for the fake's socket.
fn places(socket: &std::path::Path) -> ensemblr_core::paths::Places {
    let dir = std::env::temp_dir().join("ensemblr-app-review-test-places");
    ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: socket.to_path_buf(),
    }
}

/// A preview of the worktree file at `path`.
/// A preview of the Workspace file `path`.
pub(super) fn file_preview(path: &str) -> Preview {
    Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: ensemblr_client::FileRef::Workspace {
            path: ensemblr_core::RepoPath::parse(path).unwrap(),
        },
    }
}

/// A file read as `text`, `None` for a binary one.
/// A read file holding `text`, or a binary one with `None`.
pub(super) fn file_content(text: Option<&str>) -> Content {
    Content::File {
        answer: Box::new(ensemblr_client::TextAnswer {
            hash: ensemblr_core::review::ContentHash::from_bytes([0x42; 20]),
            text: text.map(str::to_owned),
            bytes: 2048,
            lines: 1,
            truncated: false,
            outside: false,
            resolved: None,
        }),
        lines: text.map(|text| crate::model::review::text::Lines::new(text.into())),
        root: None,
    }
}

#[gpui::test]
fn a_tab_reads_the_worktree_it_was_opened_in_whatever_the_picker_shows(cx: &mut TestAppContext) {
    let child = ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
    let (fake, _runtime, review) = connected(cx, review_answer);
    let preview = |worktree| Preview::File {
        workspace: workspace_id(1),
        worktree,
        file: ensemblr_client::FileRef::Workspace {
            path: ensemblr_core::RepoPath::parse(".context/attachments/ab/pasted.png").unwrap(),
        },
    };
    let read = |fake: &FakeDaemon| {
        fake.requests("review")
            .iter()
            .filter(|request| request["review"] == "read_text")
            .map(|request| request["worktree"].clone())
            .collect::<Vec<_>>()
    };

    for (picked, opened) in [(Some(child), None), (None, Some(child))] {
        let before = read(&fake).len();
        review.update(cx, |review, cx| {
            review.pick_worktree(workspace_id(1), picked, cx);
        });
        let _doc = cx.new(|cx| CodeDoc::new(review.clone(), preview(opened), cx));
        wait_until(cx, |_| read(&fake).len() > before);

        assert_eq!(read(&fake)[before], serde_json::json!(opened));
    }

    let mut tabs = crate::model::chat::previews::Previews::default();
    tabs.open(preview(None));
    tabs.keep();
    tabs.open(preview(Some(child)));
    assert_eq!(
        tabs.tabs().len(),
        2,
        "the root's and the child's stay apart"
    );
}

#[test]
fn only_an_empty_file_is_said_to_be_empty() {
    use super::code_surface::no_rows;
    use crate::strings::review::surface as words;

    let said =
        |text, unfetched| no_rows(&file_content(text), unfetched).map(ensemblr_lang::Msg::get);

    assert_eq!(said(Some(""), false), Some(words::EMPTY_FILE.get()));
    assert_eq!(said(None, false), None, "the notice names a binary file");
    assert_eq!(said(None, true), Some(words::PICTURE_UNFETCHED.get()));
}

#[gpui::test]
fn a_picture_file_shows_its_picture_and_an_svg_its_text_with_source_on(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let picture = |path: &str, text: Option<&str>, cx: &mut TestAppContext| {
        let shown = format!("/w/{path}");
        cx.new(|cx| {
            let mut doc =
                CodeDoc::offline(review.clone(), file_preview(path), file_content(text), cx);
            doc.set_picture(shown.into());
            doc
        })
    };
    let png = picture("shot.png", None, cx);
    let svg = picture("logo.svg", Some("<svg/>"), cx);
    let text = cx.new(|cx| {
        CodeDoc::offline(
            review,
            file_preview("notes.txt"),
            file_content(Some("hi")),
            cx,
        )
    });
    png.read_with(cx, |doc, _| {
        assert_eq!(
            doc.shown_picture(false),
            Some(std::path::Path::new("/w/shot.png"))
        );
        assert!(
            doc.shown_picture(true).is_some(),
            "a binary picture has no source"
        );
        assert!(!doc.picture_has_source());
    });
    svg.read_with(cx, |doc, _| {
        assert!(doc.shown_picture(false).is_some());
        assert!(
            doc.shown_picture(true).is_none(),
            "Source shows an SVG's text"
        );
        assert!(doc.picture_has_source());
    });
    text.read_with(cx, |doc, _| assert!(doc.shown_picture(false).is_none()));
}

#[gpui::test]
fn opening_a_gap_splices_its_rows_in(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let doc = cx.new(|cx| CodeDoc::offline(review, diff_preview(), diff_content(), cx));
    let (before, key) = doc.read_with(cx, |doc, _| {
        let key = doc
            .rows()
            .iter()
            .rev()
            .find_map(|row| match row {
                DiffRow::Gap { key, .. } => Some(*key),
                _ => None,
            })
            .unwrap();
        (doc.rows().len(), key)
    });
    doc.update(cx, |doc, cx| {
        doc.open_gap(
            key,
            crate::state::review::code_doc::interact::Open::Down,
            cx,
        );
    });
    doc.read_with(cx, |doc, _| {
        assert!(doc.rows().len() > before);
        assert_eq!(doc.list().item_count(), doc.rows().len());
    });
}

#[gpui::test]
fn the_merge_dialog_takes_two_steps_and_the_override_first(cx: &mut TestAppContext) {
    // Offline, the merge's failure is a toast: the window can show one.
    cx.update(gpui_component::init);
    let (_, review) = offline(cx);
    let blocked = crate::model::review::merge::testing::preview(vec![Blocker::ChecksFailing {
        names: vec!["test (linux)".to_owned()],
    }]);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let dialog = window.update(|window, cx| {
        let dialog = cx.new(|_| MergeDialog::showing(review, blocked));
        show_merge(&dialog, window, cx);
        dialog
    });
    window.run_until_parked();
    let toasts = |window: &mut VisualTestContext| {
        window.run_until_parked();
        window.update(|window, cx| window.notifications(cx).len())
    };
    // Merge does nothing until the override is ticked.
    window.update(ensemblr_ui::dialog::submit);
    assert_eq!(toasts(window), 0);
    dialog.update(window, |dialog, cx| dialog.set_ticked(true, cx));
    window.run_until_parked();
    window.simulate_keystrokes("enter");
    assert_eq!(toasts(window), 0, "Enter merged past the failing checks");
    window.update(ensemblr_ui::dialog::submit);
    assert_eq!(toasts(window), 1);
}

#[gpui::test]
fn the_merge_dialog_waits_at_the_height_its_summary_takes(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, review) = offline(cx);
    // The panel behind the dialog shows the pull request the summary is of.
    let checks = crate::model::review::checks::testing::view(
        PrState::Open,
        PrPill::Ready,
        vec![
            check("lint", CheckState::Pass),
            check("test (linux)", CheckState::Pass),
        ],
    );
    review.update(cx, |review, cx| review.receive_checks(Box::new(checks), cx));
    let made = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&made);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let dialog = cx.new(|_| MergeDialog::preparing(review));
        *kept.borrow_mut() = Some(dialog.clone());
        gpui::base::Root::new(dialog, window, cx)
    });
    let dialog: Entity<MergeDialog> = made.borrow_mut().take().unwrap();
    window.run_until_parked();
    let waiting = window.debug_bounds(MERGE_BODY).unwrap().size;

    let preview = crate::model::review::merge::testing::preview(Vec::new());
    dialog.update(window, |dialog, cx| {
        dialog.receive(Ok(Box::new(preview)), cx);
    });
    window.run_until_parked();
    dialog.read_with(window, |dialog, _| {
        assert!(matches!(dialog.step(), MergeStep::Summary(_)));
    });
    assert_eq!(window.debug_bounds(MERGE_BODY).unwrap().size, waiting);
}

#[gpui::test]
fn attach_and_open_ask_the_chat_and_the_tab_strip(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let (chat, tabs) = (Rc::clone(&seen), Rc::clone(&seen));
    cx.update(|cx| {
        cx.subscribe(&review, move |_, event: &ToChat, _| {
            chat.borrow_mut().push(format!("{event:?}"));
        })
        .detach();
        cx.subscribe(&review, move |_, event: &Preview, _| {
            tabs.borrow_mut().push(format!("{event:?}"));
        })
        .detach();
    });
    let path = ensemblr_core::RepoPath::parse("src/state/review.rs").unwrap();
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        on_file(
            ReviewCommand::AttachToChat,
            &review,
            path.clone(),
            window,
            cx,
        );
        on_file(ReviewCommand::OpenDiff, &review, path.clone(), window, cx);
    });
    let seen = seen.borrow();
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert!(seen[0].starts_with("Paths"), "{seen:?}");
    assert!(seen[1].starts_with("Diff"), "{seen:?}");
}

/// The tab-strip events `review` emits from now on.
pub(super) fn opened(
    review: &Entity<ReviewState>,
    cx: &mut TestAppContext,
) -> Rc<RefCell<Vec<Preview>>> {
    let seen: Rc<RefCell<Vec<Preview>>> = Rc::default();
    let tabs = Rc::clone(&seen);
    cx.update(|cx| {
        cx.subscribe(review, move |_, event: &Preview, _| {
            tabs.borrow_mut().push(event.clone());
        })
        .detach();
    });
    seen
}

#[gpui::test]
fn a_file_command_over_a_commit_diff_keeps_the_commit_the_user_reads(cx: &mut TestAppContext) {
    use ensemblr_core::review::{CommitId, DiffSource};
    let (_, review) = offline(cx);
    // The panel shows All changes, where the file is in conflict.
    review.update(cx, |review, cx| {
        review.receive_changes(super::fixtures::changes(), cx);
    });
    let path = ensemblr_core::RepoPath::parse("src/merge.rs").unwrap();
    let commit = DiffSource::Commit {
        commit: CommitId::from_bytes([7; 20]),
    };
    let front = Preview::Diff {
        worktree: None,
        workspace: workspace_id(1),
        source: commit,
        path: path.clone(),
    };
    let doc = cx.new(|cx| CodeDoc::offline(review.clone(), front, diff_content(), cx));
    review.update(cx, |review, _| review.set_active(&doc));
    let seen = opened(&review, cx);
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        super::commands::run(ReviewCommand::OpenDiff, &review, window, cx);
    });
    let seen = seen.borrow();
    assert!(
        matches!(seen.as_slice(), [Preview::Diff { source, path: opened, .. }] if *source == commit && *opened == path),
        "{seen:?}"
    );
}

#[gpui::test]
fn a_file_command_over_an_outside_file_acts_on_nothing(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    review.update(cx, |review, cx| {
        review.update_view(
            workspace_id(1),
            |view| {
                view.cursor = Some(ensemblr_core::RepoPath::parse("src/merge.rs").unwrap());
            },
            cx,
        );
    });
    let outside = Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: ensemblr_client::FileRef::External {
            path: "/etc/notes.md".into(),
        },
    };
    let doc = cx.new(|cx| {
        CodeDoc::offline(
            review.clone(),
            outside,
            super::fixtures::notes_content(),
            cx,
        )
    });
    review.update(cx, |review, _| review.set_active(&doc));
    let seen = opened(&review, cx);
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        super::commands::run(ReviewCommand::OpenDiff, &review, window, cx);
    });
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
}

#[gpui::test]
fn a_file_command_acts_only_on_a_cursor_the_shown_list_holds(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    review.update(cx, |review, cx| {
        review.receive_changes(super::fixtures::changes(), cx);
    });
    let seen = opened(&review, cx);
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    for (path, opens) in [("src/left_behind.rs", false), ("src/merge.rs", true)] {
        seen.borrow_mut().clear();
        window.update(|window, cx| {
            review.update(cx, |review, cx| {
                review.update_view(
                    workspace_id(1),
                    |view| view.cursor = Some(ensemblr_core::RepoPath::parse(path).unwrap()),
                    cx,
                );
            });
            super::commands::run(ReviewCommand::OpenDiff, &review, window, cx);
        });
        assert_eq!(
            !seen.borrow().is_empty(),
            opens,
            "{path}: {:?}",
            seen.borrow()
        );
    }
}

#[gpui::test]
fn file_mode_over_conflict_markers_comments_on_the_file_and_copies_no_hunk(
    cx: &mut TestAppContext,
) {
    use ensemblr_core::review::ContentHash;
    let (_, review) = offline(cx);
    let hash = ContentHash::from_bytes([0x5a; 20]);
    let text: std::sync::Arc<str> = std::sync::Arc::from(
        "fn merge() {\n<<<<<<< ours\n    a();\n=======\n    b();\n>>>>>>> theirs\n}\n",
    );
    cx.update(|cx| crate::state::review::text_cache::TextCache::put(hash, text, cx));
    let Content::Diff {
        diff,
        old,
        new,
        conflict,
        ..
    } = super::fixtures::conflict_content()
    else {
        panic!("a conflict is a diff");
    };
    let content = Content::Diff {
        diff,
        old,
        new,
        conflict,
        markers: Some(hash),
    };
    let preview = Preview::Conflict {
        workspace: workspace_id(1),
        path: ensemblr_core::RepoPath::parse("src/merge.rs").unwrap(),
    };
    let doc = cx.new(|cx| CodeDoc::offline(review.clone(), preview, content, cx));
    review.update(cx, |review, cx| {
        review.set_prefs(|prefs| prefs.whole = true, cx);
    });
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        doc.update(cx, |doc, cx| doc.start_comment(None, window, cx));
    });
    doc.read_with(cx, |doc, _| {
        assert!(
            doc.rows()
                .iter()
                .any(|row| matches!(row, DiffRow::Composer { line: None, .. })),
            "a file-level composer shows over the markers"
        );
        assert!(
            (0..doc.rows().len()).all(|row| doc.hunk_text(row).is_none()),
            "no hunk sits on the marker text"
        );
    });
}

#[gpui::test]
fn add_comment_over_rendered_markdown_shows_the_source_and_notes_the_file(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let doc = cx.new(|cx| {
        CodeDoc::offline(
            review.clone(),
            file_preview("README.md"),
            file_content(Some("# Hi\n\nWords.\n")),
            cx,
        )
    });
    review.update(cx, |review, _| review.set_active(&doc));
    assert!(doc.read_with(cx, |doc, _| doc.renders_markdown(false)));
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        super::commands::run(ReviewCommand::AddComment, &review, window, cx);
    });
    assert!(review.read_with(cx, |review, _| review.prefs().source));
    doc.read_with(cx, |doc, _| {
        assert!(
            doc.rows()
                .iter()
                .any(|row| matches!(row, DiffRow::Composer { line: None, .. })),
            "a file-level composer in the source rows"
        );
    });
}

#[gpui::test]
fn the_keyboard_stays_on_its_line_when_a_file_note_lands_above_it(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let doc = cx.new(|cx| CodeDoc::offline(review, diff_preview(), diff_content(), cx));
    let (rows, line) = doc.update(cx, |doc, cx| {
        let row = (1..doc.rows().len())
            .rev()
            .find(|row| doc.line_of(*row).is_some())
            .unwrap();
        doc.set_cursor(row, cx);
        (doc.rows().len(), doc.line_of(row))
    });
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        doc.update(cx, |doc, cx| doc.start_comment(None, window, cx));
    });
    doc.read_with(cx, |doc, _| {
        assert!(
            doc.rows().len() > rows,
            "the file-level composer took a row"
        );
        assert_eq!(doc.line_of(doc.cursor()), line);
    });
}

/// The fake's answer to a review request.
fn review_answer(request: &Value) -> Value {
    match request["review"].as_str() {
        Some("subscribe_review") => json!({"ok": {"type": "review", "review": "review_subscribed",
            "view": {"comments": [], "github": {"threads": [], "fetched_at": null, "failure": null}, "todos": []}}}),
        Some("add_comments") => json!({"ok": {"type": "review", "review": "comments_added",
            "comments": ["018f1a2b-0000-7000-8000-000000000001"]}}),
        _ => json!({"err": {"code": "unsupported"}}),
    }
}

/// The review side of an app connected to a fake daemon showing Workspace
/// 1, whose review requests `review` answers. Keep the runtime alive.
fn connected(
    cx: &mut TestAppContext,
    review: impl Fn(&Value) -> Value + Send + Sync + 'static,
) -> (FakeDaemon, tokio::runtime::Runtime, Entity<ReviewState>) {
    connected_with(cx, workspace(1, 1, "Review the diff"), review)
}

/// [`connected`] with `summary` as Workspace 1.
pub(super) fn connected_with(
    cx: &mut TestAppContext,
    summary: ensemblr_client::WorkspaceSummary,
    review: impl Fn(&Value) -> Value + Send + Sync + 'static,
) -> (FakeDaemon, tokio::runtime::Runtime, Entity<ReviewState>) {
    FakeDaemon::allow(cx);
    cx.update(ensemblr_ui::theme::init);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => crate::state::fake_daemon::subscribed(
            &json!([serde_json::to_value(project(1, "ensemblr")).unwrap()]),
            &json!([serde_json::to_value(&summary).unwrap()]),
        ),
        Some("review") => review(request),
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let places = places(fake.socket());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().workspaces().count() == 1)
    });
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    let layout = cx.new(|_| Layout::in_memory());
    let review = cx.new(|cx| ReviewState::new(app.clone(), cx).laid_out_by(layout, cx));
    (fake, runtime, review)
}

/// The fake's answer to Refresh: `answer`, the rest as `review_answer`.
fn refresh_answers(answer: Value) -> impl Fn(&Value) -> Value + Send + Sync + 'static {
    move |request| match request["review"].as_str() {
        Some("refresh_pull_request") => answer.clone(),
        _ => review_answer(request),
    }
}

/// How many times the app asked the fake to refresh.
fn refreshes(fake: &FakeDaemon) -> usize {
    fake.requests("review")
        .iter()
        .filter(|request| request["review"] == "refresh_pull_request")
        .count()
}

#[gpui::test]
fn refresh_spins_until_the_daemon_answers_and_a_second_click_sends_nothing(
    cx: &mut TestAppContext,
) {
    let (fake, _runtime, review) = connected(cx, refresh_answers(done()));
    review.update(cx, |review, cx| {
        review.refresh(None, cx);
        review.refresh(None, cx);
    });
    assert!(review.read_with(cx, |review, _| review.refreshing()));
    wait_until(cx, |cx| {
        review.read_with(cx, |review, _| !review.refreshing())
    });
    assert_eq!(refreshes(&fake), 1);
}

#[gpui::test]
fn refresh_stops_spinning_when_the_daemon_refuses(cx: &mut TestAppContext) {
    let refused = json!({"err": {"code": "unsupported"}});
    let (fake, _runtime, review) = connected(cx, refresh_answers(refused));
    review.update(cx, |review, cx| review.refresh(None, cx));
    assert!(review.read_with(cx, |review, _| review.refreshing()));
    wait_until(cx, |cx| {
        review.read_with(cx, |review, _| !review.refreshing())
    });
    assert_eq!(refreshes(&fake), 1);
}

#[gpui::test]
fn the_composer_posts_its_comment_as_add_comments(cx: &mut TestAppContext) {
    let (fake, _runtime, review) = connected(cx, review_answer);
    let doc = cx.new(|cx| CodeDoc::offline(review, diff_preview(), diff_content(), cx));
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    window.update(|window, cx| {
        doc.update(cx, |doc, cx| {
            doc.start_comment(Some((Side::New, 30)), window, cx);
            if let Some(composer) = doc.composer() {
                composer.input.update(cx, |input, cx| {
                    input.set_value("Return early here.", window, cx);
                });
            }
            doc.submit_comment(window, cx);
        });
    });
    wait_until(cx, |cx| {
        doc.read_with(cx, |doc, _| doc.composer().is_none())
    });
    let posted = fake.requests("review");
    let added: Vec<&Value> = posted
        .iter()
        .filter(|request| request["review"] == "add_comments")
        .collect();
    assert_eq!(added.len(), 1, "{posted:?}");
    assert_eq!(added[0]["comments"][0]["body"], "Return early here.");
    assert_eq!(added[0]["comments"][0]["line"], 30);
}

#[gpui::test]
fn a_posted_comment_closes_only_its_own_composer(cx: &mut TestAppContext) {
    let (fake, _runtime, review) = connected(cx, review_answer);
    let doc = cx.new(|cx| CodeDoc::offline(review, diff_preview(), diff_content(), cx));
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    let write = |doc: &CodeDoc, text: &str, window: &mut gpui::Window, cx: &mut gpui::App| {
        if let Some(composer) = doc.composer() {
            composer
                .input
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
    };
    window.update(|window, cx| {
        doc.update(cx, |doc, cx| {
            doc.start_comment(Some((Side::New, 30)), window, cx);
            write(doc, "Return early here.", window, cx);
            doc.submit_comment(window, cx);
            // Cancelled while it is on its way, and another one started.
            doc.cancel_comment(window, cx);
            doc.start_comment(Some((Side::New, 31)), window, cx);
            write(doc, "A second thought.", window, cx);
        });
    });
    // The post's own answer, not another request's, is what the draft has
    // to outlive.
    wait_until(cx, |cx| doc.read_with(cx, |doc, _| doc.answered() == 1));
    assert_eq!(
        fake.requests("review")
            .iter()
            .filter(|request| request["review"] == "add_comments")
            .count(),
        1
    );
    doc.read_with(cx, |doc, cx| {
        let composer = doc.composer().expect("the second draft stays open");
        assert_eq!(composer.line, Some(31));
        assert!(!composer.sending);
        assert_eq!(
            composer.input.read(cx).value().to_string(),
            "A second thought."
        );
    });
}

#[gpui::test]
fn the_changes_tab_lays_out_what_the_feed_brings(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let tab = cx.new(|cx| super::changes::ChangesTab::new(review.clone(), cx));
    review.update(cx, |review, cx| {
        review.receive_changes(super::fixtures::changes(), cx);
    });
    cx.run_until_parked();
    tab.read_with(cx, |tab, _| assert_ne!(tab.row_count(), 0));
}

#[gpui::test]
fn each_split_column_scrolls_sideways_on_its_own(cx: &mut TestAppContext) {
    use crate::state::review::code_doc::scroll_slot;
    let (_, review) = offline(cx);
    let doc = cx.new(|cx| CodeDoc::offline(review, diff_preview(), diff_content(), cx));
    doc.update(cx, |doc, cx| {
        doc.scroll_x(scroll_slot(Side::New, true), -40., 400., 100., cx);
    });
    doc.read_with(cx, |doc, _| {
        assert!((doc.offset(Side::New, true) - 40.).abs() < f32::EPSILON);
        assert!(doc.offset(Side::Old, true).abs() < f32::EPSILON);
        // Unified rows keep the first column's offset.
        assert!(doc.offset(Side::New, false).abs() < f32::EPSILON);
    });
}

#[gpui::test]
fn the_selected_row_is_the_shown_workspaces_file_in_the_preview_tab_in_front(
    cx: &mut TestAppContext,
) {
    let (_, review) = offline(cx);
    let front_path = |preview: Option<Preview>, cx: &mut TestAppContext| {
        review.update(cx, |review, cx| {
            review.set_front(preview, cx);
            review.front_path().map(ToString::to_string)
        })
    };

    assert_eq!(
        front_path(Some(diff_preview()), cx).as_deref(),
        Some("src/state/review.rs")
    );
    let file = Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: ensemblr_client::FileRef::Workspace {
            path: ensemblr_core::RepoPath::parse("README.md").unwrap(),
        },
    };
    assert_eq!(front_path(Some(file), cx).as_deref(), Some("README.md"));
    // A chat tab in front, another Workspace's preview, a file outside the
    // worktree: no row is selected.
    assert_eq!(front_path(None, cx), None);
    let elsewhere = Preview::Conflict {
        workspace: workspace_id(2),
        path: ensemblr_core::RepoPath::parse("src/state/review.rs").unwrap(),
    };
    assert_eq!(front_path(Some(elsewhere), cx), None);
    let external = Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: ensemblr_client::FileRef::External {
            path: "/etc/hosts".into(),
        },
    };
    assert_eq!(front_path(Some(external), cx), None);
}

/// What draws the All files tab's tool, as the tab strip's end does.
struct FilesTools(Entity<super::files::FilesTab>);

impl gpui::Render for FilesTools {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::ParentElement as _;
        gpui::div().child(super::files::tools(&self.0, cx))
    }
}

#[gpui::test]
fn the_all_files_search_button_opens_go_to_file(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (_, review) = offline(cx);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let files = cx.new(|cx| super::files::FilesTab::new(review, cx));
        let tools = cx.new(|_| FilesTools(files));
        gpui::base::Root::new(tools, window, cx)
    });
    window.run_until_parked();
    assert!(!window.update(gpui_component::WindowExt::has_active_dialog));

    let button = ensemblr_ui::probe::bounds("files-go-to-file").expect("Go to file drew");
    window.simulate_click(button.center(), gpui::Modifiers::none());
    window.run_until_parked();

    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
}

fn apply_code(code: ensemblr_ui::theme::CodeTheme, cx: &mut TestAppContext) {
    cx.update(|cx| {
        ensemblr_ui::theme::apply(
            ensemblr_ui::theme::Look::Ensemblr,
            ensemblr_ui::theme::Palette::default(),
            ensemblr_ui::theme::Contrast::default(),
            code,
            cx,
        );
    });
}

/// The first keyword's colour on a one-line Rust file.
fn keyword_colour(doc: &Entity<CodeDoc>, cx: &mut TestAppContext) -> gpui::Hsla {
    doc.read_with(cx, |doc, _| {
        let runs = doc.colours(Side::New).expect("coloured").line(0);
        runs.iter()
            .find(|(range, _)| range.start == 0)
            .and_then(|(_, style)| style.color)
            .expect("`fn` has a colour")
    })
}

#[gpui::test]
fn a_late_colouring_never_styles_the_text_that_replaced_it(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let doc = cx.new(|cx| {
        CodeDoc::offline(
            review,
            file_preview("a.rs"),
            file_content(Some("fn main() {}")),
            cx,
        )
    });
    doc.update(cx, |doc, cx| {
        doc.colour_in_background();
        // An agent rewrites the file while its colouring runs: the new
        // text, binary here, has no colours of its own to take the slot.
        let mut edited = file_content(Some("let x = 1;"));
        if let Content::File { answer, .. } = &mut edited {
            answer.hash = ensemblr_core::review::ContentHash::from_bytes([0x43; 20]);
        }
        doc.receive(edited, cx);
        doc.receive(file_content(None), cx);
    });
    cx.run_until_parked();
    doc.read_with(cx, |doc, _| assert!(doc.colours(Side::New).is_none()));
}

#[gpui::test]
fn an_open_file_recolours_when_the_code_theme_changes(cx: &mut TestAppContext) {
    use ensemblr_ui::theme::CodeTheme;
    let (_, review) = offline(cx);
    apply_code(CodeTheme::Catppuccin, cx);
    let doc = cx.new(|cx| {
        CodeDoc::offline(
            review,
            file_preview("a.rs"),
            file_content(Some("fn main() {}")),
            cx,
        )
    });
    let before = keyword_colour(&doc, cx);

    apply_code(CodeTheme::Github, cx);
    let after = keyword_colour(&doc, cx);

    assert_ne!(before, after);
    let surface = cx.update(|cx| crate::state::review::highlight::surface(cx));
    assert_eq!(
        ensemblr_ui::highlight::readable(after, surface),
        after,
        "already at 4.5:1 on the cut's surface"
    );
}

#[gpui::test]
fn the_cache_key_and_surface_follow_the_code_theme(cx: &mut TestAppContext) {
    use crate::state::review::highlight::{Key, surface};
    use ensemblr_ui::theme::{CodeTheme, code_surface};
    let hash = ensemblr_core::review::ContentHash::from_bytes([7; 20]);
    let _ = offline(cx);
    apply_code(CodeTheme::Catppuccin, cx);
    let (one, surface_one) = cx.update(|cx| (Key::of(hash, "rust", cx), surface(cx)));
    apply_code(CodeTheme::Solarized, cx);
    let (two, surface_two, cut) =
        cx.update(|cx| (Key::of(hash, "rust", cx), surface(cx), code_surface(cx)));

    assert_ne!(one, two);
    assert_ne!(surface_one, surface_two);
    assert_eq!(Some(surface_two), cut.map(|(background, _)| background));
}

#[gpui::test]
fn the_pr_editor_shows_each_workspaces_own_draft(cx: &mut TestAppContext) {
    let (app, review) = offline(cx);
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(ensemblr_client::WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "First"), workspace(2, 1, "Second")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
        app.select(workspace_id(1), cx);
    });
    cx.run_until_parked();
    let tab = cx.new(|cx| super::checks::ChecksTab::new(review.clone(), cx));
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    let title = |window: &mut VisualTestContext| {
        window.update(|window, cx| {
            let (title, _, _) = tab.update(cx, |tab, cx| tab.fields(window, cx));
            title.read(cx).value().to_string()
        })
    };
    assert_eq!(title(window), "");
    review.update(window, |review, _| {
        review.set_draft(|draft| draft.title = "First's title".to_owned());
    });
    app.update(window, |app, cx| app.select(workspace_id(2), cx));
    window.run_until_parked();
    assert_eq!(title(window), "", "the second Workspace has no draft");
    app.update(window, |app, cx| app.select(workspace_id(1), cx));
    window.run_until_parked();
    assert_eq!(title(window), "First's title");
}

/// The fixture's merged pull request as Checks shows it, its head on
/// `branch`, the branch the daemon found it by.
fn merged_on(branch: ensemblr_core::BranchName) -> ensemblr_client::ChecksView {
    let view = crate::model::review::checks::testing::view(
        PrState::Merged { at: 0 },
        PrPill::Merged,
        Vec::new(),
    );
    let pr = view
        .pr
        .map(|snapshot| ensemblr_core::review::pr::PrSnapshot {
            pr: ensemblr_core::review::pr::PrRef {
                head: branch,
                ..snapshot.pr
            },
            ..snapshot
        });
    ensemblr_client::ChecksView { pr, ..view }
}

#[gpui::test]
fn a_continued_workspace_drops_its_merged_prs_title_and_description(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    cx.run_until_parked();
    let merged = merged_on(workspace(1, 1, "Review the diff").branch);
    review.update(cx, |review, cx| review.receive_checks(Box::new(merged), cx));
    review.read_with(cx, |review, _| {
        assert_eq!(
            review.draft().title,
            "Diff view: split, wrap and inline comments"
        );
    });
    let continued = ensemblr_client::ChecksView {
        github: true,
        ..ensemblr_client::ChecksView::default()
    };
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(continued), cx);
    });
    review.read_with(cx, |review, _| {
        assert_eq!(review.draft(), crate::state::review::PrDraft::default());
    });
}

#[gpui::test]
fn a_draft_goes_empty_when_continues_reply_moves_the_branch_before_checks_clears(
    cx: &mut TestAppContext,
) {
    let (app, review) = offline(cx);
    cx.run_until_parked();
    let merged_branch = workspace(1, 1, "Review the diff").branch;
    let merged = merged_on(merged_branch.clone());
    review.update(cx, |review, cx| review.receive_checks(Box::new(merged), cx));
    review.read_with(cx, |review, _| {
        assert_eq!(
            review.draft().title,
            "Diff view: split, wrap and inline comments"
        );
    });
    let successor = ensemblr_client::WorkspaceSummary {
        branch: ensemblr_core::BranchName::new("you/review-the-diff-v1").unwrap(),
        ..workspace(1, 1, "Review the diff")
    };
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(ensemblr_client::WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![successor],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    cx.run_until_parked();
    review.read_with(cx, |review, _| {
        assert_eq!(review.shown().workspace, Some(workspace_id(1)));
        assert_eq!(review.draft(), crate::state::review::PrDraft::default());
    });
    let late = merged_on(merged_branch);
    review.update(cx, |review, cx| review.receive_checks(Box::new(late), cx));
    review.read_with(cx, |review, _| {
        assert_eq!(review.draft(), crate::state::review::PrDraft::default());
    });
}

#[gpui::test]
fn a_draft_written_before_any_pull_request_stays(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    cx.run_until_parked();
    review.update(cx, |review, _| {
        review.set_draft(|draft| draft.title = "Mine".to_owned());
    });
    review.update(cx, |review, cx| {
        review.receive_checks(Box::new(ensemblr_client::ChecksView::default()), cx);
    });
    review.read_with(cx, |review, _| assert_eq!(review.draft().title, "Mine"));
}

/// Runs `command` on `review` in a new window that shows toasts, and waits
/// for one. Returns that window.
fn toasted<'a>(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    cx.run_until_parked();
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.update(|window, cx| super::commands::run(command, review, window, cx));
    let handle = window.update(|window, _| window.window_handle());
    wait_until(window, |cx| {
        cx.update_window(handle, |_, window, cx| window.notifications(cx).len() == 1)
            .expect("the window stays")
    });
    window
}

#[gpui::test]
fn resolve_conflicts_says_why_it_was_refused(cx: &mut TestAppContext) {
    let (_fake, _runtime, review) = connected(cx, review_answer);
    toasted(ReviewCommand::ResolveConflicts, &review, cx);
}

#[gpui::test]
fn fix_errors_says_why_it_was_refused(cx: &mut TestAppContext) {
    let (_fake, _runtime, review) = connected(cx, review_answer);
    toasted(ReviewCommand::FixErrors, &review, cx);
}

#[gpui::test]
fn fix_errors_with_nothing_failing_any_more_asks_no_agent(cx: &mut TestAppContext) {
    let passing = super::fixtures::checks(PrPill::Ready);
    let passing = serde_json::to_value(passing).expect("it serialises");
    let (fake, _runtime, review) = connected(cx, move |request| match request["review"].as_str() {
        Some("subscribe_checks") => {
            json!({"ok": {"type": "review", "review": "checks_subscribed", "checks": passing}})
        }
        _ => review_answer(request),
    });
    let window = toasted(ReviewCommand::FixErrors, &review, cx);
    window.run_until_parked();
    assert!(
        fake.requests("review")
            .iter()
            .all(|request| request["review"] != "send_action")
    );
}
