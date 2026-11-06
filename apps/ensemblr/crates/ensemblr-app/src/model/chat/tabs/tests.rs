use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::{HarnessId, SessionId};

use super::{Fit, MORE_WIDTH, after_close, fit, go_to, order, step, tab_width};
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
    assert!((tab_width("ab") - 96.).abs() < f32::EPSILON);
    assert!((tab_width(&"x".repeat(80)) - 220.).abs() < f32::EPSILON);
    let middle = tab_width("Fix the dock height");
    assert!(middle > 96. && middle < 220., "{middle}");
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
