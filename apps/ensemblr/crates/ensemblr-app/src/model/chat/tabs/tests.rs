use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::{HarnessId, SessionId};

use super::{
    Fit, MORE_WIDTH, TAB_MAX, TAB_MIN, after_close, fit, go_to, order, step, tab_width,
    tab_width_for,
};
use crate::model::chat::{ChatTabs, TabKey};
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::workspace_id;

fn session(n: u128, workspace: u128, rank: &str, state: SessionState) -> SessionSummary {
    SessionSummary {
        rank: rank.to_owned(),
        ..SessionSummary::new(
            SessionId::from_uuid(uuid::Uuid::from_u128(n)),
            workspace_id(workspace),
            HarnessId::ClaudeCode,
            None,
            state,
        )
    }
}

fn key(n: u128) -> TabKey {
    TabKey::Session(SessionId::from_uuid(uuid::Uuid::from_u128(n)))
}

#[test]
fn tabs_go_by_rank_then_id_without_the_closed_and_drafts_last() {
    let mut store = Store::default();
    store.apply(WorkspacesEvent::SessionsChanged(vec![
        session(1, 1, "V", SessionState::Idle),
        session(2, 1, "F", SessionState::Running),
        session(3, 1, "F", SessionState::Idle),
        session(4, 1, "a", SessionState::Closed),
        session(5, 2, "A", SessionState::Idle),
    ]));
    let mut tabs = ChatTabs::default();
    tabs.workspaces.entry(workspace_id(1)).or_default().drafts = vec![7, 3];
    assert_eq!(
        order(&store, &tabs, workspace_id(1)),
        vec![key(2), key(3), key(1), TabKey::Draft(7), TabKey::Draft(3)]
    );
    assert_eq!(order(&store, &tabs, workspace_id(9)), Vec::new());
}

#[test]
fn fit_keeps_the_open_tab() {
    let widths = [100.; 10];
    assert_eq!(
        fit(&widths, 1000., Some(9)),
        Fit {
            shown: (0..10).collect(),
            more: Vec::new()
        }
    );
    // 500 wide: 416 for tabs once "N more" has its room, so four fit.
    let narrow = fit(&widths, 500., Some(8));
    assert_eq!(narrow.shown, vec![0, 1, 2, 8]);
    assert_eq!(narrow.more, vec![3, 4, 5, 6, 7, 9]);
    assert_eq!(fit(&widths, 500., Some(1)).shown, vec![0, 1, 2, 3]);
    // Narrower than one tab and "N more": the open tab alone.
    assert_eq!(fit(&widths, MORE_WIDTH + 50., Some(4)).shown, vec![4]);
    assert_eq!(fit(&widths, 500., None).shown, vec![0, 1, 2, 3]);
}

#[test]
fn a_tab_is_as_wide_as_its_label_within_bounds() {
    assert!((tab_width("ab") - TAB_MIN).abs() < f32::EPSILON);
    assert!((tab_width(&"x".repeat(80)) - 220.).abs() < f32::EPSILON);
    let middle = tab_width("Fix the dock height");
    assert!(middle > 96. && middle < 220., "{middle}");
    // A measured label: its own width plus the same chrome, no slack left.
    assert!((tab_width_for(0.) - TAB_MIN).abs() < f32::EPSILON);
    assert!((tab_width_for(1_000.) - TAB_MAX).abs() < f32::EPSILON);
    assert!((tab_width_for(100.) - tab_width_for(90.) - 10.).abs() < f32::EPSILON);
}

#[test]
fn direct_and_relative_tab_navigation_stop_or_wrap_at_the_edges() {
    let tabs = [key(1), key(2), key(3)];
    assert_eq!(go_to(&tabs, 1), Some(key(1)));
    assert_eq!(go_to(&tabs, 3), Some(key(3)));
    assert_eq!(go_to(&tabs, 4), None);
    assert_eq!(go_to(&tabs, 9), Some(key(3)));
    assert_eq!(go_to(&[], 9), None);
    assert_eq!(step(&tabs, Some(key(3)), true), Some(key(1)));
    assert_eq!(step(&tabs, Some(key(1)), false), Some(key(3)));
    assert_eq!(step(&tabs, None, false), Some(key(3)));
    assert_eq!(after_close(&tabs, key(2)), Some(key(3)));
    assert_eq!(after_close(&tabs, key(3)), Some(key(2)));
    assert_eq!(after_close(&[key(1)], key(1)), None);
}

#[test]
fn closing_asks_first_only_when_it_would_lose_a_turn_a_queue_or_text() {
    use super::{CloseLoss, close_loss};
    use ensemblr_client::SessionState;

    assert_eq!(
        close_loss(Some(&SessionState::Running), 0, ""),
        Some(CloseLoss::Turn)
    );
    assert_eq!(
        close_loss(Some(&SessionState::Idle), 2, ""),
        Some(CloseLoss::Queued(2))
    );
    assert_eq!(close_loss(None, 0, "half a thought"), Some(CloseLoss::Text));
    assert_eq!(close_loss(Some(&SessionState::Idle), 0, "  \n"), None);
    assert_eq!(close_loss(None, 0, ""), None);
}

#[test]
fn a_draft_tab_becomes_its_sessions_once_however_often_the_summary_lands() {
    let mut tabs = ChatTabs::default();
    let workspace = workspace_id(1);
    let entry = tabs.workspaces.entry(workspace).or_default();
    entry.drafts = vec![4, 5];
    entry.active = Some(TabKey::Draft(5));
    let named = SessionId::from_uuid(uuid::Uuid::from_u128(9));
    tabs.opening(workspace, 5, named);
    tabs.drafts.entry(TabKey::Draft(5)).or_default().message =
        ensemblr_core::message::Message::text("typed meanwhile");
    let mut store = Store::default();

    tabs.adopt(&store);
    assert_eq!(tabs.workspaces[&workspace].drafts, vec![4, 5]);

    store.apply(WorkspacesEvent::SessionsChanged(vec![session(
        9,
        1,
        "a",
        SessionState::Starting,
    )]));
    tabs.adopt(&store);
    tabs.adopt(&store);

    let shown = order(&store, &tabs, workspace);
    assert_eq!(shown, vec![key(9), TabKey::Draft(4)]);
    assert_eq!(tabs.workspaces[&workspace].active, Some(key(9)));
    assert_eq!(tabs.drafts[&key(9)].message.text, "typed meanwhile");
    assert!(!tabs.drafts.contains_key(&TabKey::Draft(5)));
    assert_eq!(tabs.settle(workspace, 5, false), key(9));
    assert_eq!(tabs.workspaces[&workspace].opening.len(), 0);
}

#[test]
fn a_refused_first_message_waits_for_a_late_summary_and_an_answered_one_does_not() {
    let mut tabs = ChatTabs::default();
    let workspace = workspace_id(1);
    tabs.workspaces.entry(workspace).or_default().drafts = vec![5, 6];
    let (five, six) = (
        SessionId::from_uuid(uuid::Uuid::from_u128(5)),
        SessionId::from_uuid(uuid::Uuid::from_u128(6)),
    );
    tabs.opening(workspace, 5, five);
    tabs.opening(workspace, 6, six);

    assert_eq!(tabs.settle(workspace, 5, false), TabKey::Draft(5));
    assert_eq!(tabs.settle(workspace, 6, true), TabKey::Draft(6));

    let waiting: Vec<u32> = tabs.workspaces[&workspace]
        .opening
        .iter()
        .map(|opening| opening.draft)
        .collect();
    assert_eq!(waiting, vec![5]);
}
