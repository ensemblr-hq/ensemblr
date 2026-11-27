use std::ops::Range;

use ensemblr_core::SessionId;

use super::{Landing, landing};

/// The displayed tree's numbered Session and its depth.
fn node(id: u128, depth: u8) -> (SessionId, u8) {
    (SessionId::from_uuid(uuid::Uuid::from_u128(id)), depth)
}

/// The move `dragged` would make at `x` over `tree`, with one measured span per visible tab.
fn at(
    tree: &[(SessionId, u8)],
    spans: &[Option<Range<f32>>],
    dragged: u128,
    x: f32,
) -> Option<Landing> {
    landing(tree, node(dragged, 0).0, x, |id| {
        let index = tree.iter().position(|(tab, _)| *tab == id)?;
        spans.get(index)?.clone()
    })
}

/// The move before `id`, with its line starting at `x`.
fn before(id: u128, x: f32) -> Landing {
    Landing {
        before: Some(node(id, 0).0),
        x,
        trailing: false,
    }
}

#[test]
fn roots_move_past_whole_groups_using_the_outer_edges() {
    let tree = [node(1, 0), node(2, 0), node(3, 1), node(4, 2), node(5, 0)];
    let spans = [
        Some(0. ..70.),
        Some(79. ..160.),
        Some(160. ..198.),
        Some(198. ..329.),
        Some(338. ..418.),
    ];
    assert_eq!(
        at(&tree, &spans, 1, 204.),
        Some(before(5, 338.)),
        "midpoint of the group"
    );
    assert_eq!(
        at(&tree, &spans, 1, 333.),
        Some(before(5, 338.)),
        "divider room"
    );
    assert_eq!(at(&tree, &spans, 5, -20.), Some(before(1, 0.)));
    assert_eq!(
        at(&tree, &spans, 5, 100.),
        Some(before(2, 79.)),
        "leading half of the group"
    );
    assert_eq!(
        at(&tree, &spans, 5, 70.),
        Some(before(2, 79.)),
        "exact trailing edge"
    );
    assert_eq!(at(&tree, &spans, 1, 203.), None);
    assert_eq!(at(&tree, &spans, 1, 20.), None);
}

#[test]
fn managers_carry_their_leaves_and_leaves_move_only_among_their_siblings() {
    let tree = [
        node(1, 0),
        node(2, 1),
        node(3, 2),
        node(4, 2),
        node(5, 1),
        node(6, 2),
        node(7, 0),
    ];
    let spans = [
        Some(0. ..90.),
        Some(90. ..128.),
        Some(128. ..166.),
        Some(166. ..260.),
        Some(260. ..298.),
        Some(298. ..336.),
        Some(345. ..420.),
    ];
    assert_eq!(at(&tree, &spans, 5, 20.), Some(before(2, 90.)));
    assert_eq!(
        at(&tree, &spans, 2, 330.),
        Some(Landing {
            before: None,
            x: 336.,
            trailing: true
        })
    );
    assert_eq!(at(&tree, &spans, 4, 145.), Some(before(3, 128.)));
    assert_eq!(
        at(&tree, &spans, 3, 399.),
        Some(Landing {
            before: None,
            x: 260.,
            trailing: true
        })
    );
    assert_eq!(at(&tree, &spans, 6, 20.), None, "a sole child has no move");
    assert_eq!(at(&tree, &spans, 99, 20.), None, "the source has closed");
}

#[test]
fn overflow_keeps_hidden_blocks_in_the_order() {
    let tree = [node(1, 0), node(2, 0), node(3, 0), node(4, 0), node(5, 0)];
    let spans = [
        Some(0. ..70.),
        Some(70. ..140.),
        None,
        Some(150. ..220.),
        None,
    ];
    assert_eq!(
        at(&tree, &spans, 1, 138.),
        Some(Landing {
            before: Some(node(3, 0).0),
            x: 140.,
            trailing: true,
        })
    );
    assert_eq!(
        at(&tree, &spans, 1, 143.),
        Some(Landing {
            before: Some(node(3, 0).0),
            x: 140.,
            trailing: true
        })
    );
    assert_eq!(at(&tree, &spans, 1, 145.), Some(before(4, 150.)));
    assert_eq!(at(&tree, &spans, 1, 155.), Some(before(4, 150.)));
    assert_eq!(
        at(&tree, &spans, 1, 220.),
        Some(Landing {
            before: Some(node(5, 0).0),
            x: 220.,
            trailing: true,
        })
    );
    assert_eq!(
        at(&tree, &spans, 1, 221.),
        Some(Landing {
            before: None,
            x: 220.,
            trailing: true,
        })
    );
}

#[test]
fn the_first_gap_is_reachable_when_only_a_later_sibling_is_visible() {
    let tree = [node(1, 0), node(2, 1), node(3, 1)];
    let spans = [None, None, Some(0. ..70.)];
    assert_eq!(at(&tree, &spans, 3, -1.), Some(before(2, 0.)));
    assert_eq!(at(&tree, &spans, 3, 10.), None);
    assert_eq!(at(&tree, &spans, 3, 80.), None);
}

#[test]
fn a_sub_agent_without_an_open_ancestor_drags_as_a_root() {
    use crate::model::chat::ChatTabs;
    use crate::model::chat::tabs::{
        tests::{session, sub_agent},
        tree,
    };
    use crate::model::workspaces::{Store, testing::workspace_id};
    use ensemblr_client::SessionState::{Closed, Idle};

    let mut store = Store::default();
    for summary in [
        session(1, 1, "", Idle),
        session(2, 1, "", Closed),
        sub_agent(3, 2, 1, "", Idle),
        session(4, 1, "", Idle),
    ] {
        store.sessions.insert(summary.id, summary);
    }
    let displayed = tree(&store, &ChatTabs::default(), workspace_id(1));
    let spans = [Some(0. ..70.), Some(70. ..108.), Some(108. ..178.)];
    assert_eq!(at(&displayed, &spans, 3, 0.), Some(before(1, 0.)));
    assert_eq!(
        at(&displayed, &spans, 3, 180.),
        Some(Landing {
            before: None,
            x: 178.,
            trailing: true,
        })
    );
}
