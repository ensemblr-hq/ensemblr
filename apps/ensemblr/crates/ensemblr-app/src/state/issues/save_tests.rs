use gpui::{AppContext as _, Entity, TestAppContext};

use super::refresh_tests::detail;
use crate::model::issues::Saving;
use crate::state::app::AppState;

/// An open editor on ENG-1 whose Save of a new title is on its way, as
/// `save_linear_issue` leaves it.
fn saving(cx: &mut TestAppContext) -> Entity<AppState> {
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, _| {
        app.issues.detail = Some(detail("Install it", "## Goal"));
        app.issues.editing = true;
        app.issues.edit_request = 1;
        app.issues.saving = Some(Saving {
            request: 1,
            draft: app.issues.draft,
        });
    });
    app
}

/// Linear took the Save of the title.
fn answer(app: &Entity<AppState>, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        let previous = detail("Install Ensemblr", "## Goal");
        let saved = Ok(detail("Install it", "## Goal"));
        app.answer_linear_edit(1, previous, saved, cx);
    });
}

#[gpui::test]
fn an_edit_typed_during_a_save_survives_its_answer(cx: &mut TestAppContext) {
    let app = saving(cx);
    // The description is typed while the title saves.
    app.update(cx, |app, _| app.linear_draft_changed());
    answer(&app, cx);
    app.read_with(cx, |app, _| {
        assert!(app.issues.editing, "the newer draft stays in the editor");
        assert_eq!(app.issues.saving, None);
        let shown = app.issues.detail.as_ref().expect("the saved issue");
        assert_eq!(
            shown.issue.title, "Install it",
            "set against the saved issue"
        );
    });
}

#[gpui::test]
fn a_save_of_an_unchanged_draft_closes_the_editor(cx: &mut TestAppContext) {
    let app = saving(cx);
    answer(&app, cx);
    app.read_with(cx, |app, _| {
        assert!(!app.issues.editing);
        assert_eq!(app.issues.saving, None);
    });
}

#[gpui::test]
fn a_save_overtaken_by_another_edit_is_still_answered(cx: &mut TestAppContext) {
    let app = saving(cx);
    app.update(cx, |app, _| app.issues.edit_request = 2);
    answer(&app, cx);
    app.read_with(cx, |app, _| assert_eq!(app.issues.saving, None));
}
