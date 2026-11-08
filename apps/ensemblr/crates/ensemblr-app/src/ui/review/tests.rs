//! The review views' behaviour (contract part C): the rows fill the list
//! one for one, a gap opens by splicing, the composer posts `AddComments`,
//! the merge dialog takes two steps, and Add to chat and Open diff ask the
//! chat and the tab strip.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::merge::Blocker;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::commands::on_file;
use super::dialogs::{MergeDialog, MergeStep};
use crate::command::review::ReviewCommand;
use crate::model::review::diff_rows::DiffRow;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::layout::Layout;
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState, ToChat};

/// An offline app showing Workspace 1, and its review side.
fn offline(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<ReviewState>) {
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

#[gpui::test]
fn every_row_is_one_item_of_the_list(cx: &mut TestAppContext) {
    let (_, review) = offline(cx);
    let doc = cx.new(|cx| CodeDoc::offline(review, diff_preview(), diff_content(), cx));
    doc.read_with(cx, |doc, _| {
        assert_ne!(doc.rows().len(), 0);
        assert_eq!(doc.list().item_count(), doc.rows().len());
    });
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
    let made = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&made);
    let (_, window) = cx.add_window_view(move |window, cx| {
        let dialog = cx.new(|_| MergeDialog::showing(review, blocked));
        *kept.borrow_mut() = Some(dialog.clone());
        gpui::base::Root::new(dialog, window, cx)
    });
    let dialog: Entity<MergeDialog> = made.borrow_mut().take().unwrap();
    // The first step shows the summary; Merge does nothing until the
    // override is ticked.
    window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.confirm(window, cx)));
    dialog.read_with(window, |dialog, _| {
        assert!(matches!(dialog.step(), MergeStep::Summary(_)));
    });
    dialog.update(window, |dialog, cx| dialog.set_ticked(true, cx));
    window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.confirm(window, cx)));
    dialog.read_with(window, |dialog, _| {
        assert!(matches!(dialog.step(), MergeStep::Merging(_)));
    });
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

#[gpui::test]
fn the_composer_posts_its_comment_as_add_comments(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    cx.update(ensemblr_ui::theme::init);
    let fake = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => crate::state::fake_daemon::subscribed(
            &json!([serde_json::to_value(project(1, "ensemblr")).unwrap()]),
            &json!([serde_json::to_value(workspace(1, 1, "Review the diff")).unwrap()]),
        ),
        Some("review") => review_answer(request),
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
