use std::cell::Cell;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, EntityId, TestAppContext};
use tokio::runtime::Runtime;

use super::Draft;
use crate::model::selection::{Selection, SettingsSection, Switch};
use crate::runtime::{self, Io};
use crate::state::app::AppState;

impl AppState {
    /// Stands in for an editor with edits, which a save leaves as they are,
    /// and returns the id it registered under.
    pub(crate) fn edit_unsaved(&mut self, cx: &mut gpui::Context<'_, Self>) -> EntityId {
        let editor = cx.entity_id();
        self.editing(editor, |_| {}, cx);
        self.drafting(editor, Draft::Unsaved, cx);
        editor
    }
}

/// An app on a new Automation's editor with edits, which counts its saves.
fn editing(cx: &mut TestAppContext) -> (Entity<AppState>, EntityId, Rc<Cell<usize>>, Runtime) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let saves = Rc::new(Cell::new(0));
    let counted = saves.clone();
    let editor = app.update(cx, |app, cx| {
        app.start_new_automation(cx);
        let editor = cx.entity_id();
        app.editing(editor, move |_| counted.set(counted.get() + 1), cx);
        app.drafting(editor, Draft::Unsaved, cx);
        editor
    });
    (app, editor, saves, runtime)
}

const NEW: Selection = Selection::NewAutomation(None);
const SETTINGS: Selection = Selection::Settings(SettingsSection::General);

/// The destinations a question can hold, apart from a restart, which takes a
/// window of its own.
fn destinations() -> [Switch; 2] {
    [Switch::Open(Some(SETTINGS)), Switch::CloseWindow]
}

/// Whether the app is where `to` leads.
fn arrived(app: &Entity<AppState>, to: &Switch, closed: usize, cx: &mut TestAppContext) -> bool {
    match to {
        Switch::Open(selection) => app.read_with(cx, |app, _| app.selection() == *selection),
        _ => closed == 1,
    }
}

/// Counts the times the app asks for the Main window to close.
fn closes(
    app: &Entity<AppState>,
    cx: &mut TestAppContext,
) -> (Rc<Cell<usize>>, gpui::Subscription) {
    let closed = Rc::new(Cell::new(0));
    let count = closed.clone();
    let watching = cx.update(|cx| {
        cx.subscribe(app, move |_, _: &super::CloseMain, _| {
            count.set(count.get() + 1);
        })
    });
    (closed, watching)
}

#[gpui::test]
fn a_clean_draft_leaves_at_once(cx: &mut TestAppContext) {
    let (app, editor, _, _runtime) = editing(cx);
    app.update(cx, |app, cx| {
        app.drafting(editor, Draft::Clean, cx);
        assert!(app.leave(Switch::CloseWindow, cx));
        assert!(!app.leave(Switch::Open(Some(SETTINGS)), cx));
        assert_eq!(app.selection(), Some(SETTINGS));
        assert!(!app.is_asking_to_discard());
    });
}

#[gpui::test]
fn keeping_or_discarding_answers_every_destination_once(cx: &mut TestAppContext) {
    for to in destinations() {
        let (app, _, saves, _runtime) = editing(cx);
        let (closed, _watching) = closes(&app, cx);
        app.update(cx, |app, cx| {
            assert!(!app.leave(to.clone(), cx));
            // The first destination stays.
            assert!(!app.leave(Switch::Quit, cx));
            app.keep_editing(cx);
            assert_eq!(app.selection(), Some(NEW));

            assert!(!app.leave(to.clone(), cx));
            app.discard_edits(cx);
            app.discard_edits(cx);
        });
        cx.run_until_parked();

        assert!(arrived(&app, &to, closed.get(), cx), "{to:?}");
        assert_eq!(saves.get(), 0);
    }
}

#[gpui::test]
fn saving_first_saves_once_and_goes_when_it_lands(cx: &mut TestAppContext) {
    for to in destinations() {
        let (app, editor, saves, _runtime) = editing(cx);
        let (closed, _watching) = closes(&app, cx);
        app.update(cx, |app, cx| {
            app.leave(to.clone(), cx);
            app.save_edits(cx);
            app.save_edits(cx);
            // Throwing away what is being saved is not on offer.
            app.discard_edits(cx);
        });
        cx.run_until_parked();
        assert_eq!(saves.get(), 1);
        app.read_with(cx, |app, _| assert!(app.is_saving_to_switch()));

        app.update(cx, |app, cx| {
            app.drafting(editor, Draft::Clean, cx);
            assert!(app.save_finished(editor, true, cx));
            assert!(!app.save_finished(editor, true, cx));
        });
        cx.run_until_parked();

        assert!(arrived(&app, &to, closed.get(), cx), "{to:?}");
    }
}

#[gpui::test]
fn a_save_that_fails_keeps_the_user_with_the_draft(cx: &mut TestAppContext) {
    let (app, editor, _, _runtime) = editing(cx);
    app.update(cx, |app, cx| {
        app.leave(Switch::Open(Some(SETTINGS)), cx);
        app.save_edits(cx);
        app.save_finished(editor, false, cx);
        assert!(!app.is_asking_to_discard());
        assert_eq!(app.selection(), Some(NEW));
    });
}

#[gpui::test]
fn a_save_already_on_its_way_is_waited_for(cx: &mut TestAppContext) {
    let (app, editor, saves, _runtime) = editing(cx);
    app.update(cx, |app, cx| {
        app.drafting(editor, Draft::Saving, cx);
        app.leave(Switch::Open(Some(SETTINGS)), cx);
        assert!(app.is_saving_to_switch());
        app.save_finished(editor, true, cx);
        assert_eq!(app.selection(), Some(SETTINGS));
    });
    assert_eq!(saves.get(), 0);
}

#[gpui::test]
fn a_save_nobody_waited_for_ends_the_question_without_leaving(cx: &mut TestAppContext) {
    let (app, editor, _, _runtime) = editing(cx);
    app.update(cx, |app, cx| {
        app.leave(Switch::Open(Some(SETTINGS)), cx);
        app.save_finished(editor, true, cx);
        assert!(app.is_asking_to_discard(), "newer edits are left");

        app.drafting(editor, Draft::Clean, cx);
        assert!(!app.is_asking_to_discard());
        assert_eq!(app.selection(), Some(NEW));
    });
}

#[gpui::test]
fn another_editor_takes_over_and_the_old_one_is_ignored(cx: &mut TestAppContext) {
    let (app, editor, _, _runtime) = editing(cx);
    let next = cx.new(|_| ()).entity_id();
    app.update(cx, |app, cx| {
        app.leave(Switch::Open(Some(SETTINGS)), cx);
        app.editing(next, |_| {}, cx);
        assert!(!app.is_asking_to_discard());

        app.drafting(editor, Draft::Unsaved, cx);
        assert!(!app.save_finished(editor, true, cx));
        assert!(!app.leave(Switch::Open(Some(SETTINGS)), cx));
        assert_eq!(app.selection(), Some(SETTINGS));
    });
}

#[gpui::test]
fn what_was_deleted_while_asking_opens_nothing(cx: &mut TestAppContext) {
    let (app, _, _, _runtime) = editing(cx);
    let task = "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap();
    app.update(cx, |app, cx| {
        app.select(Some(task), cx);
        app.discard_edits(cx);
        assert_eq!(app.selection(), None);
    });
}

#[gpui::test]
fn an_automation_deleted_elsewhere_closes_without_asking(cx: &mut TestAppContext) {
    let (app, _, _, _runtime) = editing(cx);
    let automation = "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap();
    app.update(cx, |app, cx| {
        app.discard_edits(cx);
        app.open(Some(Selection::Automation(automation)), cx);
        app.edit_unsaved(cx);
        app.automations_loaded(Vec::new(), cx);
        assert_eq!(app.selection(), None);
        assert!(!app.is_asking_to_discard());
    });
}
