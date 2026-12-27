use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Message;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{HarnessId, SessionId};

use super::{
    DIVIDER_ROOM, Fit, ICON_TAB, MORE_WIDTH, TAB_MIN, after_close, closable, dividers, divides,
    fit, go_to, groups, joins, more_room, order, shown_width, slot_width, step,
};
use crate::model::activity_marks::Marks;
use crate::model::chat::sub_agent::Kind;
use crate::model::chat::{ChatTabs, TabKey};
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::workspace_id;

/// Session `n` in `workspace` with the given `rank` and `state`.
pub(super) fn session(n: u128, workspace: u128, rank: &str, state: SessionState) -> SessionSummary {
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

/// A sub-agent of Session `parent` in Workspace 1, at `depth`.
pub(super) fn sub_agent(
    n: u128,
    parent: u128,
    depth: u8,
    rank: &str,
    state: SessionState,
) -> SessionSummary {
    SessionSummary {
        depth,
        parent: Some(SessionId::from_uuid(uuid::Uuid::from_u128(parent))),
        ..session(n, 1, rank, state)
    }
}

fn key(n: u128) -> TabKey {
    TabKey::Session(SessionId::from_uuid(uuid::Uuid::from_u128(n)))
}

/// Which tabs of `order` join the group before them, as the store says.
fn joined(store: &Store, order: &[TabKey]) -> Vec<bool> {
    joins(order, |session| {
        store
            .sessions
            .get(&session)
            .and_then(|summary| summary.parent)
    })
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
        fit(&widths, 1000., Some(9), MORE_WIDTH),
        Fit {
            shown: (0..10).collect(),
            more: Vec::new()
        }
    );
    // 500 wide: 416 for tabs once "N more" has its room, so four fit.
    let narrow = fit(&widths, 500., Some(8), MORE_WIDTH);
    assert_eq!(narrow.shown, vec![0, 1, 2, 8]);
    assert_eq!(narrow.more, vec![3, 4, 5, 6, 7, 9]);
    assert_eq!(
        fit(&widths, 500., Some(1), MORE_WIDTH).shown,
        vec![0, 1, 2, 3]
    );
    // Narrower than one tab and "N more": the open tab alone.
    assert_eq!(
        fit(&widths, MORE_WIDTH + 50., Some(4), MORE_WIDTH).shown,
        vec![4]
    );
    assert_eq!(fit(&widths, 500., None, MORE_WIDTH).shown, vec![0, 1, 2, 3]);
}

#[test]
fn more_keeps_room_for_both_glyphs_and_a_two_digit_count() {
    let marks = Marks {
        tasks: 15,
        goal: true,
        stale: false,
    };
    let room = more_room(Some(marks));
    assert!((room - MORE_WIDTH - marks.width()).abs() < f32::EPSILON);
    assert!((more_room(None) - MORE_WIDTH).abs() < f32::EPSILON);
    let widths = [100.; 10];
    let plain = fit(&widths, 500., Some(0), more_room(None));
    let marked = fit(&widths, 500., Some(0), room);
    let strip = |fit: &Fit| fit.shown.iter().map(|index| widths[*index]).sum::<f32>();
    assert!(strip(&plain) + more_room(None) <= 500.);
    assert!(strip(&marked) + room <= 500., "{marked:?}");
    assert!(
        marked.shown.len() < plain.shown.len(),
        "{plain:?} {marked:?}"
    );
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

    let said = |text: &str| Message::text(text);
    assert_eq!(
        close_loss(Some(&SessionState::Running), 0, None, false),
        Some(CloseLoss::Turn)
    );
    assert_eq!(
        close_loss(Some(&SessionState::Idle), 2, None, false),
        Some(CloseLoss::Queued(2))
    );
    assert_eq!(
        close_loss(None, 0, Some(&said("half a thought")), false),
        Some(CloseLoss::Text)
    );
    assert_eq!(
        close_loss(Some(&SessionState::Idle), 0, Some(&said("  \n")), false),
        None
    );
    assert_eq!(close_loss(None, 0, Some(&said("")), false), None);
    assert_eq!(close_loss(None, 0, None, false), None);
    let mut pasted = said("");
    pasted.tray.push(Attachment {
        kind: AttachmentKind::File,
        name: "a.log".to_owned(),
        path: "a.log".into(),
        bytes: 3,
        preview: None,
    });
    assert_eq!(
        close_loss(None, 0, Some(&pasted), false),
        Some(CloseLoss::Text)
    );
    // A failed send's echo, or a paste still being stored, is unsent too.
    assert_eq!(
        close_loss(Some(&SessionState::Idle), 0, None, true),
        Some(CloseLoss::Text)
    );
}

#[test]
fn a_draft_reopening_names_its_unadopted_session_again() {
    let mut tabs = ChatTabs::default();
    let (workspace, id) = (
        workspace_id(1),
        SessionId::from_uuid(uuid::Uuid::from_u128(9)),
    );
    assert_eq!(tabs.pending_opening(workspace, 1), None);
    tabs.opening(workspace, 1, id);
    assert_eq!(tabs.pending_opening(workspace, 1), Some(id));
    tabs.opening(workspace, 1, id);
    assert_eq!(tabs.workspaces[&workspace].opening.len(), 1);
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
    tabs.drafts.entry(TabKey::Draft(5)).or_default().message = Message::text("typed meanwhile");
    tabs.keep_unstored(TabKey::Draft(5), Message::text("pasted"), "full".to_owned());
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
    tabs.keep_unstored(TabKey::Draft(5), Message::default(), "gone".to_owned());
    assert_eq!(
        tabs.unstored[&key(9)],
        (Message::text("pasted"), "gone".to_owned())
    );
    assert!(!tabs.unstored.contains_key(&TabKey::Draft(5)));
    assert_eq!(tabs.settle(workspace, 5, false), key(9));
    assert_eq!(tabs.workspaces[&workspace].opening.len(), 0);
}

#[test]
fn only_an_open_draft_tab_not_yet_opening_a_session_is_free() {
    let mut tabs = ChatTabs::default();
    let workspace = workspace_id(1);
    assert_eq!(tabs.free_front_draft(workspace), None);
    let entry = tabs.workspaces.entry(workspace).or_default();
    entry.drafts = vec![4, 5];
    entry.active = Some(key(9));
    assert_eq!(tabs.free_front_draft(workspace), None);

    tabs.workspaces.get_mut(&workspace).unwrap().active = Some(TabKey::Draft(5));
    assert_eq!(tabs.free_front_draft(workspace), Some(5));
    assert_eq!(tabs.free_front_draft(workspace_id(2)), None);

    tabs.opening(workspace, 5, SessionId::from_uuid(uuid::Uuid::from_u128(9)));
    assert_eq!(tabs.free_front_draft(workspace), None);
    let entry = tabs.workspaces.get_mut(&workspace).unwrap();
    entry.active = Some(TabKey::Draft(4));
    entry.branching = vec![4];
    assert_eq!(tabs.free_front_draft(workspace), None);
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

fn store_of(sessions: Vec<SessionSummary>) -> Store {
    let mut store = Store::default();
    store.apply(WorkspacesEvent::SessionsChanged(sessions));
    store
}

#[test]
fn a_root_is_followed_by_its_sub_agents_depth_first_and_the_drafts_stay_last() {
    let store = store_of(vec![
        session(2, 1, "b", SessionState::Idle),
        sub_agent(20, 2, 1, "a", SessionState::Idle),
        session(1, 1, "a", SessionState::Running),
        sub_agent(12, 10, 2, "b", SessionState::Idle),
        sub_agent(10, 1, 1, "a", SessionState::Running),
        sub_agent(11, 10, 2, "a", SessionState::Running),
        session(3, 1, "c", SessionState::Idle),
        session(30, 2, "a", SessionState::Idle),
    ]);
    let mut tabs = ChatTabs::default();
    tabs.workspaces.entry(workspace_id(1)).or_default().drafts = vec![7];

    let shown = order(&store, &tabs, workspace_id(1));

    assert_eq!(
        shown,
        vec![
            key(1),
            key(10),
            key(11),
            key(12),
            key(2),
            key(20),
            key(3),
            TabKey::Draft(7)
        ]
    );
    assert_eq!(
        joined(&store, &shown),
        vec![false, true, true, true, false, true, false, false]
    );
}

#[test]
fn a_sub_agent_whose_parent_closed_or_is_closing_stands_alone() {
    let store = store_of(vec![
        session(1, 1, "a", SessionState::Idle),
        session(2, 1, "b", SessionState::Closed),
        sub_agent(20, 2, 1, "c", SessionState::Idle),
        session(3, 1, "d", SessionState::Idle),
        sub_agent(30, 3, 1, "e", SessionState::Idle),
    ]);
    let mut tabs = ChatTabs::default();

    let shown = order(&store, &tabs, workspace_id(1));
    assert_eq!(shown, vec![key(1), key(20), key(3), key(30)]);
    assert_eq!(joined(&store, &shown), vec![false, false, false, true]);

    // The user closed the third chat a moment ago: its sub-agent stands
    // alone too, at once.
    tabs.closing(
        workspace_id(1),
        SessionId::from_uuid(uuid::Uuid::from_u128(3)),
    );
    let shown = order(&store, &tabs, workspace_id(1));
    assert_eq!(shown, vec![key(1), key(20), key(30)]);
    assert_eq!(joined(&store, &shown), vec![false, false, false]);
}

#[test]
fn a_divider_goes_between_two_groups_when_either_has_sub_agents() {
    // Plain chats next to plain chats: none, as before.
    assert_eq!(dividers(&[false, false, false]), vec![false; 3]);
    assert_eq!(dividers(&[]), Vec::<bool>::new());
    assert_eq!(dividers(&[true]), vec![false]);
    // A group with sub-agents against a plain chat on each side.
    assert_eq!(
        dividers(&[false, false, true, true, false, false]),
        vec![false, true, false, false, true, false]
    );
    // Two groups with sub-agents; a draft tab after the last one.
    assert_eq!(
        dividers(&[false, true, false, true, true, false]),
        vec![false, false, true, false, false, true]
    );
    // The first tab never has one, whatever it is.
    assert_eq!(dividers(&[true, true, false]), vec![false, false, true]);
}

#[test]
fn a_sub_agents_tab_is_its_icon_until_it_is_open() {
    assert!((shown_width(Kind::Chat, false, 120.) - 120.).abs() < f32::EPSILON);
    assert!((shown_width(Kind::Chat, true, 120.) - 120.).abs() < f32::EPSILON);
    for kind in [Kind::Manager, Kind::Leaf] {
        assert!((shown_width(kind, false, 120.) - ICON_TAB).abs() < f32::EPSILON);
        assert!((shown_width(kind, true, 120.) - 120.).abs() < f32::EPSILON);
    }
    // Its padding on both sides and its icon, narrower than any labelled tab.
    const { assert!(ICON_TAB < TAB_MIN) };
    assert!(
        (ICON_TAB + ensemblr_ui::space::INLINE - super::TAB_CHROME).abs() < f32::EPSILON,
        "a labelled tab adds the gap and the label to the icon tab"
    );
    // A divider's room goes to the tab that starts its group.
    assert!(
        (slot_width(Kind::Leaf, false, 120., true) - ICON_TAB - DIVIDER_ROOM).abs() < f32::EPSILON
    );
    assert!((slot_width(Kind::Chat, true, 120., false) - 120.).abs() < f32::EPSILON);
}

#[test]
fn icon_only_tabs_leave_room_for_more_of_them_in_the_strip() {
    // Four chat tabs of 100 and a Manager with two Leaves, icons only.
    let widths = [100., ICON_TAB, ICON_TAB, ICON_TAB, 100., 100., 100.];
    let total: f32 = widths.iter().sum();
    assert_eq!(
        fit(&widths, total, Some(0), MORE_WIDTH).more,
        Vec::<usize>::new()
    );
    // One short: "N more" takes its room, and the last tab goes in it.
    let tight = fit(&widths, total - 1., Some(0), MORE_WIDTH);
    assert_eq!(tight.shown, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(tight.more, vec![6]);
    // Ten icons at 300 wide: five fit beside "N more", where labelled tabs
    // at their narrowest would fit three.
    assert_eq!(fit(&[ICON_TAB; 10], 300., None, MORE_WIDTH).shown.len(), 5);
    assert_eq!(fit(&[TAB_MIN; 10], 300., None, MORE_WIDTH).shown.len(), 3);
}

#[test]
fn a_roots_tab_always_closes_and_a_sub_agents_only_while_it_is_not_working() {
    let failed = SessionState::Failed {
        failure: TurnFailure::Other,
    };
    let working = [
        SessionState::Starting,
        SessionState::Running,
        SessionState::AwaitingApproval,
        SessionState::AwaitingAnswer,
        SessionState::AwaitingPlanReview,
    ];
    for state in working {
        assert!(closable(&session(1, 1, "a", state)), "a root, {state:?}");
        for depth in [1, 2] {
            let summary = SessionSummary {
                depth,
                ..session(1, 1, "a", state)
            };
            assert!(!closable(&summary), "depth {depth}, {state:?}");
        }
    }
    for state in [SessionState::Idle, failed] {
        for depth in [0, 1, 2] {
            let summary = SessionSummary {
                depth,
                ..session(1, 1, "a", state)
            };
            assert!(closable(&summary), "depth {depth}, {state:?}");
        }
    }
}

#[test]
fn each_tab_knows_its_group_and_a_divider_spans_tabs_hidden_between_groups() {
    let joined = [false, true, true, false, false, true];
    assert_eq!(
        groups(&joined),
        vec![
            (0, true),
            (0, true),
            (0, true),
            (3, false),
            (4, true),
            (4, true)
        ]
    );
    // An Orchestrator's group, then (the plain chat in "N more") another's.
    assert!(divides((0, true), (4, true)));
    // A plain chat next to a plain chat, or a tab of the same group: none.
    assert!(!divides((3, false), (5, false)));
    assert!(!divides((0, true), (0, true)));
}

/// Chat tabs of Workspace 1 whose only tab is the draft Ensemblr opened
/// itself, number 1.
fn with_auto_draft() -> ChatTabs {
    let mut tabs = ChatTabs::default();
    let entry = tabs.workspaces.entry(workspace_id(1)).or_default();
    entry.drafts = vec![1];
    entry.auto = Some(1);
    entry.active = Some(TabKey::Draft(1));
    tabs
}

/// A Store holding `sessions`.
fn holding(sessions: Vec<SessionSummary>) -> Store {
    let mut store = Store::default();
    store.apply(WorkspacesEvent::SessionsChanged(sessions));
    store
}

#[test]
fn sessions_arriving_replace_the_untouched_automatic_draft() {
    let mut tabs = with_auto_draft();
    let store = holding(vec![
        session(3, 1, "b", SessionState::Idle),
        session(2, 1, "a", SessionState::Idle),
    ]);

    tabs.replace_auto_drafts(&store);

    assert_eq!(order(&store, &tabs, workspace_id(1)), vec![key(2), key(3)]);
    assert_eq!(tabs.workspaces[&workspace_id(1)].active, Some(key(2)));
}

#[test]
fn a_replaced_draft_that_wasnt_open_leaves_the_open_tab() {
    let mut tabs = with_auto_draft();
    let entry = tabs.workspaces.entry(workspace_id(1)).or_default();
    entry.drafts.push(2);
    entry.active = Some(TabKey::Draft(2));
    let store = holding(vec![session(2, 1, "a", SessionState::Idle)]);

    tabs.replace_auto_drafts(&store);

    assert_eq!(tabs.workspaces[&workspace_id(1)].drafts, vec![2]);
    assert_eq!(
        tabs.workspaces[&workspace_id(1)].active,
        Some(TabKey::Draft(2))
    );
}

#[test]
fn a_draft_holding_anything_or_opened_on_purpose_stays() {
    use ensemblr_core::WorktreeId;
    use ensemblr_core::modes::SessionModes;

    let store = holding(vec![session(2, 1, "a", SessionState::Idle)]);
    let touched: [fn(&mut ChatTabs); 9] = [
        |tabs| tabs.workspaces.get_mut(&workspace_id(1)).unwrap().auto = None,
        |tabs| draft_1(tabs).message = Message::text("go"),
        |tabs| draft_1(tabs).model = Some("opus".to_owned()),
        |tabs| {
            draft_1(tabs).modes = SessionModes {
                afk: true,
                ..SessionModes::default()
            };
        },
        |tabs| draft_1(tabs).linked = vec!["/elsewhere".into()],
        |tabs| {
            draft_1(tabs).worktree = Some(WorktreeId::from_uuid(uuid::Uuid::from_u128(5)));
        },
        |tabs| {
            let named = SessionId::from_uuid(uuid::Uuid::from_u128(9));
            tabs.opening(workspace_id(1), 1, named);
        },
        |tabs| {
            tabs.workspaces
                .get_mut(&workspace_id(1))
                .unwrap()
                .branching
                .push(1);
        },
        |tabs| tabs.keep_unstored(TabKey::Draft(1), Message::default(), "full".to_owned()),
    ];
    for (case, touch) in touched.into_iter().enumerate() {
        let mut tabs = with_auto_draft();
        touch(&mut tabs);
        tabs.replace_auto_drafts(&store);
        assert_eq!(
            tabs.workspaces[&workspace_id(1)].drafts,
            vec![1],
            "case {case}"
        );
    }
}

/// What draft tab 1 holds.
fn draft_1(tabs: &mut ChatTabs) -> &mut crate::model::chat::draft::Draft {
    tabs.drafts.entry(TabKey::Draft(1)).or_default()
}

#[test]
fn neither_a_sub_agent_nor_a_closed_session_replaces_the_draft() {
    let store = holding(vec![
        sub_agent(3, 2, 1, "a", SessionState::Idle),
        session(2, 1, "b", SessionState::Closed),
    ]);
    let mut tabs = with_auto_draft();

    tabs.replace_auto_drafts(&store);

    assert_eq!(tabs.workspaces[&workspace_id(1)].drafts, vec![1]);
}
