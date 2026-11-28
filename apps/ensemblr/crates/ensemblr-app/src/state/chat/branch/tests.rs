use ensemblr_client::{ClientError, Failure, SessionState, SessionSummary};
use ensemblr_core::HarnessId;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::timeline::BranchState;
use gpui::{AppContext as _, Entity, TestAppContext};

use super::{answered, begin};
use crate::model::chat::TabKey;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::chat::fixtures;

const AT: TimelineSeq = TimelineSeq(3);

/// The crowded fixtures with the selected Workspace's Session, and its
/// timeline.
fn world(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<SessionTimeline>) {
    let app = cx.new(|_| crate::ui::snapshots::chat::timeline::app(SessionState::Idle));
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), Vec::new(), Vec::new(), None));
    (app, timeline)
}

fn active(app: &Entity<AppState>, cx: &mut TestAppContext) -> Option<TabKey> {
    app.read_with(cx, |app, _| {
        let workspace = app.store().sessions[&fixtures::session()].workspace;
        app.chat()
            .workspaces
            .get(&workspace)
            .and_then(|tabs| tabs.active)
    })
}

fn branch(timeline: &Entity<SessionTimeline>, cx: &mut TestAppContext) -> Option<BranchState> {
    timeline.read_with(cx, |timeline, _| {
        timeline.branch().map(|(_, state)| state.clone())
    })
}

#[gpui::test]
fn the_press_shows_the_branch_on_its_way_at_once(cx: &mut TestAppContext) {
    let (app, timeline) = world(cx);

    let asked = cx.update(|cx| begin(&app, &timeline, AT, cx));

    assert!(asked.is_some());
    assert_eq!(branch(&timeline, cx), Some(BranchState::Pending));
    let Some(TabKey::Draft(draft)) = active(&app, cx) else {
        panic!("the branch's tab isn't in front: {:?}", active(&app, cx));
    };
    app.read_with(cx, |app, _| {
        let workspace = app.store().sessions[&fixtures::session()].workspace;
        assert!(app.chat().is_branching(workspace, draft));
    });
}

#[gpui::test]
fn a_second_press_while_one_is_on_its_way_makes_no_branch(cx: &mut TestAppContext) {
    let (app, timeline) = world(cx);

    let first = cx.update(|cx| begin(&app, &timeline, AT, cx));
    let second = cx.update(|cx| begin(&app, &timeline, AT, cx));

    assert!(first.is_some());
    assert!(second.is_none(), "a double click asked twice");
}

#[gpui::test]
fn a_refused_branch_closes_its_tab_and_says_why_under_the_prompt(cx: &mut TestAppContext) {
    let (app, timeline) = world(cx);
    let asked = cx.update(|cx| begin(&app, &timeline, AT, cx)).unwrap();

    let refusal = ClientError::Daemon(Failure::HarnessStartFailed {
        harness: HarnessId::ClaudeCode,
        cause: ensemblr_core::failure::StartCause::Unknown,
        detail: None,
    });
    cx.update(|cx| answered(&asked, Err(refusal), cx));

    assert!(
        matches!(branch(&timeline, cx), Some(BranchState::Failed(_))),
        "{:?}",
        branch(&timeline, cx)
    );
    assert_eq!(active(&app, cx), Some(TabKey::Session(fixtures::session())));
    // Try again asks once more.
    assert!(cx.update(|cx| begin(&app, &timeline, AT, cx)).is_some());
}

#[gpui::test]
fn an_opened_branch_leaves_the_prompt_at_rest(cx: &mut TestAppContext) {
    let (app, timeline) = world(cx);
    let asked = cx.update(|cx| begin(&app, &timeline, AT, cx)).unwrap();
    let summary = SessionSummary::new(
        asked.id,
        app.read_with(cx, |app, _| {
            app.store().sessions[&fixtures::session()].workspace
        }),
        HarnessId::ClaudeCode,
        None,
        SessionState::Starting,
    );

    cx.update(|cx| answered(&asked, Ok(summary), cx));

    assert_eq!(branch(&timeline, cx), None);
}
