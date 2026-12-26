//! Issue links between daemons and on one (ADR 0278): who ends up with which
//! list, and what the Backlog shows by it.

use ensemblr_core::integrations::{IssueLink, LinkChange, LinkTracker};
use ensemblr_core::setup::{CheckProblem, CheckState};

use super::*;
use crate::integrations::links::tests::{
    self as picks, backlog, container, kaneo_stands, linear_with_issues, moved, project_link,
};
use crate::integrations::trackers::now_ms;

/// The other address of [`ORIGIN`]'s repository.
const SAME_ORIGIN: &str = "https://github.com/Acme/Web";

/// The normalised [`ORIGIN`], as the Fleet names it.
const ORIGIN_KEY: &str = "github.com/acme/web";

/// What the Fleet calls the pick of [`ORIGIN`]'s repository for `tracker`.
fn key(tracker: LinkTracker) -> ItemKey {
    ItemKey::IssueLinks {
        origin: ORIGIN_KEY.to_owned(),
        tracker,
    }
}

impl Node {
    /// Picks `links` for `project`, or to follow its settings file with `None`,
    /// at `at`.
    async fn pick_at(
        &self,
        project: ProjectId,
        tracker: LinkTracker,
        links: Option<&[&str]>,
        at: i64,
    ) {
        let links: Option<Vec<IssueLink>> =
            links.map(|ids| ids.iter().map(|id| container(id)).collect());
        picks::pick(self.shared(), project, tracker, links.as_deref(), at).await;
    }

    /// [`pick_at`](Self::pick_at) this moment.
    async fn pick(&self, project: ProjectId, tracker: LinkTracker, links: Option<&[&str]>) {
        self.pick_at(project, tracker, links, now_ms()).await;
    }

    /// The ids picked for `project`, as Settings reads them; `None` for one that
    /// follows its settings file.
    pub(super) async fn picked(
        &self,
        project: ProjectId,
        tracker: LinkTracker,
    ) -> Option<Vec<String>> {
        picks::picked(&self.client, project, tracker).await
    }

    /// Whether what is picked for `project` is `ids`, or nothing for `None`.
    async fn has(&self, project: ProjectId, tracker: LinkTracker, ids: Option<&[&str]>) -> bool {
        let ids = ids.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect());
        self.picked(project, tracker).await == ids
    }

    /// The stamp it holds for the Linear pick of [`ORIGIN`]'s repository.
    fn stamp(&self) -> Option<Stamp> {
        super::super::version(self.shared(), &key(LinkTracker::Linear)).unwrap()
    }
}

/// Two Machines that share a pick for [`ORIGIN`]'s repository, for tests of
/// what sharing costs.
pub(super) async fn share_a_pick(a: &Node, b: &Node) {
    let (project, _) = a.project(Some(ORIGIN)).await;
    let (theirs, _) = b.project(Some(SAME_ORIGIN)).await;
    a.pick(project, LinkTracker::Linear, Some(&["team"])).await;
    until("B has the pick", || {
        b.has(theirs, LinkTracker::Linear, Some(&["team"]))
    })
    .await;
    quiet(&[a, b]).await;
}

/// Two paired Machines in step, each with a Project of one repository.
async fn cloned() -> (Node, Node, ProjectId, ProjectId) {
    let (a, b) = paired().await;
    let (on_a, _) = a.project(Some(ORIGIN)).await;
    let (on_b, _) = b.project(Some(SAME_ORIGIN)).await;
    (a, b, on_a, on_b)
}

/// Exchanges once from each side, with both nodes' own gossip stopped, and
/// asserts each exchange completed.
async fn exchange(a: &Node, b: &Node) {
    for node in [a, b] {
        let asked = gossip::ask_members(node.shared()).await;
        assert_eq!((asked.members, asked.completed.len()), (1, 1));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_reaches_the_other_member_and_changes_its_backlog() {
    let fake = linear_with_issues().await;
    let (a, b) = (
        linear::node(&fake, false).await,
        linear::node(&fake, false).await,
    );
    linear::connect(&a, &fake).await;
    pair(&a, &b).await;
    let (on_a, _) = a.project(Some(ORIGIN)).await;
    let (on_b, _) = b.project(Some(SAME_ORIGIN)).await;
    until("B has the account", || async {
        !b.client
            .integrations_overview()
            .await
            .unwrap()
            .linear
            .is_empty()
    })
    .await;
    b.client.refresh_trackers(true).await.unwrap();
    until("B lists both issues", || async {
        backlog(&b.client).await == ["ENG-1", "ENG-2"]
    })
    .await;
    let mut feed = b.client.subscribe_trackers().await.unwrap();

    let next = LinkChange::Add {
        link: project_link("next"),
    };
    a.client
        .change_issue_links(on_a, LinkTracker::Linear, next)
        .await
        .unwrap();

    assert_eq!(moved(&mut feed).await, (vec![], vec!["two".to_owned()]));
    assert!(b.has(on_b, LinkTracker::Linear, Some(&["next"])).await);

    a.pick(on_a, LinkTracker::Linear, None).await;
    assert_eq!(moved(&mut feed).await, (vec!["two".to_owned()], vec![]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_that_arrives_before_its_account_is_kept_and_applies_once_it_is_there() {
    let fake = linear_with_issues().await;
    let (a, b) = (
        linear::node(&fake, false).await,
        linear::node(&fake, false).await,
    );
    pair(&a, &b).await;
    let (on_a, _) = a.project(Some(ORIGIN)).await;
    let (on_b, _) = b.project(Some(SAME_ORIGIN)).await;
    let next = LinkChange::Add {
        link: project_link("next"),
    };
    a.client
        .change_issue_links(on_a, LinkTracker::Linear, next)
        .await
        .unwrap();
    until("B has the pick", || {
        b.has(on_b, LinkTracker::Linear, Some(&["next"]))
    })
    .await;
    leftovers(b.shared()).await;
    quiet(&[&a, &b]).await;
    assert!(
        b.has(on_b, LinkTracker::Linear, Some(&["next"])).await,
        "a Machine without the account keeps the pick"
    );

    linear::connect(&a, &fake).await;
    until("B has the account", || async {
        !b.client
            .integrations_overview()
            .await
            .unwrap()
            .linear
            .is_empty()
    })
    .await;
    b.client.refresh_trackers(true).await.unwrap();

    until("B lists the project's issue", || async {
        !backlog(&b.client).await.is_empty()
    })
    .await;
    assert_eq!(backlog(&b.client).await, ["ENG-1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_pick_arrives_as_empty_and_following_the_file_as_no_list() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["team"])).await;
    until("B has the pick", || b.has(on_b, tracker, Some(&["team"]))).await;

    a.pick(on_a, tracker, Some(&[])).await;
    until("B has the empty pick", || b.has(on_b, tracker, Some(&[]))).await;

    b.pick(on_b, tracker, None).await;
    until("A follows the file", || a.has(on_a, tracker, None)).await;
    assert!(!a.stamp().unwrap().deleted, "it is a choice like any other");
    quiet(&[&a, &b]).await;
    assert!(b.has(on_b, tracker, None).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_passes_a_locked_keyring_on_either_side() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    stop(&a);
    stop(&b);
    for (n, locked) in (0..).zip([&a, &b]) {
        let keyring = locked.shared().integrations.keyring.clone();
        let (store, script) = keyring.lock_for_tests();
        let (from_a, from_b) = (format!("a-{n}"), format!("b-{n}"));

        a.pick(on_a, tracker, Some(&[&from_a])).await;
        let asked = gossip::ask_members(a.shared()).await;
        assert_eq!(asked.completed.len(), 0, "the rest still needs the keyring");
        assert!(b.has(on_b, tracker, Some(&[&from_a])).await);

        b.pick(on_b, tracker, Some(&[&from_b])).await;
        gossip::ask_members(a.shared()).await;
        assert!(a.has(on_a, tracker, Some(&[&from_b])).await);
        assert_eq!(lock(&script).len(), 1, "the keyring was never opened");
        keyring.replace_for_tests(store);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_link_never_comes_back() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["one", "two"])).await;
    until("B has both", || b.has(on_b, tracker, Some(&["one", "two"]))).await;
    quiet(&[&a, &b]).await;
    stop(&a);
    stop(&b);

    a.pick(on_a, tracker, Some(&["two"])).await;
    b.pick(on_b, LinkTracker::Kaneo, Some(&["web"])).await;
    exchange(&b, &a).await;
    for node in [&a, &b] {
        leftovers(node.shared()).await;
    }
    exchange(&b, &a).await;

    assert!(a.has(on_a, tracker, Some(&["two"])).await);
    assert!(b.has(on_b, tracker, Some(&["two"])).await);
    assert!(a.has(on_a, LinkTracker::Kaneo, Some(&["web"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_made_apart_end_the_same_on_both() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    stop(&a);
    stop(&b);
    a.pick_at(on_a, tracker, Some(&["a-one"]), 200).await;
    a.pick_at(on_a, tracker, Some(&["a-two"]), 100).await;
    b.pick_at(on_b, tracker, Some(&["b"]), 300).await;
    exchange(&b, &a).await;
    for (node, project) in [(&a, on_a), (&b, on_b)] {
        assert!(
            node.has(project, tracker, Some(&["a-two"])).await,
            "the list changed more often wins, whatever the clocks say"
        );
    }

    b.pick_at(on_b, tracker, Some(&["b-earlier"]), 50).await;
    a.pick_at(on_a, tracker, Some(&["a-later"]), 60).await;
    exchange(&b, &a).await;
    for (node, project) in [(&a, on_a), (&b, on_b)] {
        assert!(
            node.has(project, tracker, Some(&["a-later"])).await,
            "of as many changes the later pick wins, whole"
        );
    }

    a.pick_at(on_a, tracker, Some(&["a-at-once"]), 70).await;
    b.pick_at(on_b, tracker, Some(&["b-at-once"]), 70).await;
    exchange(&a, &b).await;
    let settled = a.picked(on_a, tracker).await.unwrap();
    assert!(["a-at-once", "b-at-once"].contains(&settled[0].as_str()));
    assert_eq!(b.picked(on_b, tracker).await, Some(settled));
    assert_eq!(a.stamp(), b.stamp());
}

#[tokio::test(flavor = "multi_thread")]
async fn of_a_pick_and_a_return_to_the_file_made_apart_the_later_counts() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    stop(&a);
    stop(&b);
    a.pick_at(on_a, tracker, Some(&["earlier"]), 10).await;
    b.pick_at(on_b, tracker, None, 20).await;
    exchange(&a, &b).await;
    assert!(a.has(on_a, tracker, None).await);
    assert!(b.has(on_b, tracker, None).await);

    a.pick_at(on_a, tracker, Some(&["later"]), 40).await;
    b.pick_at(on_b, tracker, None, 30).await;
    exchange(&a, &b).await;
    assert!(a.has(on_a, tracker, Some(&["later"])).await);
    assert!(b.has(on_b, tracker, Some(&["later"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_and_a_kaneo_change_made_apart_both_stay() {
    let (a, b, on_a, on_b) = cloned().await;
    stop(&a);
    stop(&b);
    a.pick(on_a, LinkTracker::Linear, Some(&["team"])).await;
    b.pick(on_b, LinkTracker::Kaneo, Some(&["web"])).await;

    exchange(&a, &b).await;

    for (node, project) in [(&a, on_a), (&b, on_b)] {
        assert!(
            node.has(project, LinkTracker::Linear, Some(&["team"]))
                .await
        );
        assert!(node.has(project, LinkTracker::Kaneo, Some(&["web"])).await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_for_a_repository_not_cloned_yet_waits_and_applies() {
    let (a, b) = paired().await;
    let (on_a, _) = a.project(Some(ORIGIN)).await;
    a.pick(on_a, LinkTracker::Linear, Some(&["team"])).await;
    until("B holds the pick", || async { b.stamps() == 1 }).await;

    let (on_b, _) = b.project(Some(SAME_ORIGIN)).await;

    assert!(b.has(on_b, LinkTracker::Linear, Some(&["team"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repository_without_an_origin_is_never_sent() {
    let (a, b) = paired().await;
    let (lonely, _) = a.project(None).await;

    a.pick(lonely, LinkTracker::Linear, Some(&["team"])).await;
    quiet(&[&a, &b]).await;

    assert!(a.has(lonely, LinkTracker::Linear, Some(&["team"])).await);
    assert_eq!((a.stamps(), b.stamps()), (0, 0));
    assert_eq!(a.shared().fleet.values_sent(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_third_machine_learns_a_pick_through_the_one_member_it_reaches() {
    let (a, b, c) = (
        Node::start().await,
        Node::start().await,
        Node::start().await,
    );
    a.listen(Listen::Off).await;
    c.listen(Listen::Off).await;
    pair(&b, &a).await;
    pair(&b, &c).await;
    quiet(&[&a, &b, &c]).await;
    let (on_a, _) = a.project(Some(ORIGIN)).await;
    let (on_c, _) = c.project(Some(ORIGIN)).await;

    a.pick(on_a, LinkTracker::Linear, Some(&["team"])).await;
    until("B has it", || async { b.stamps() == 1 }).await;
    share_soon(c.shared());

    until("C has it", || {
        c.has(on_c, LinkTracker::Linear, Some(&["team"]))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn upkeep_leaves_the_stamps_of_picks_alone() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["team"])).await;
    until("B has the pick", || b.has(on_b, tracker, Some(&["team"]))).await;
    quiet(&[&a, &b]).await;
    let before = (a.stamp(), b.stamp());
    assert!(before.0.is_some());

    for node in [&a, &b] {
        leftovers(node.shared()).await;
        leftovers(node.shared()).await;
    }

    assert_eq!((a.stamp(), b.stamp()), before);
    b.pick(on_b, tracker, None).await;
    until("A follows the file", || a.has(on_a, tracker, None)).await;
    let followed = a.stamp();
    leftovers(a.shared()).await;
    assert_eq!(a.stamp(), followed);
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_forgets_shared_picks_and_keeps_those_never_shared() {
    let (a, b, on_a, on_b) = cloned().await;
    let (lonely, _) = b.project(None).await;
    b.pick(lonely, LinkTracker::Linear, Some(&["mine"])).await;
    a.pick(on_a, LinkTracker::Linear, Some(&["team"])).await;
    b.pick(on_b, LinkTracker::Kaneo, Some(&["web"])).await;
    until("both have both", || async {
        b.has(on_b, LinkTracker::Linear, Some(&["team"])).await
            && a.has(on_a, LinkTracker::Kaneo, Some(&["web"])).await
    })
    .await;
    quiet(&[&a, &b]).await;

    a.client.fleet_remove(b.key()).await.unwrap();

    until("B left", || b.left()).await;
    assert!(b.has(on_b, LinkTracker::Linear, None).await);
    assert!(b.has(on_b, LinkTracker::Kaneo, None).await);
    assert!(b.has(lonely, LinkTracker::Linear, Some(&["mine"])).await);
    assert_eq!(b.stamps(), 0);
    assert!(a.has(on_a, LinkTracker::Linear, Some(&["team"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_later_of_two_picks_from_before_the_first_exchange_is_kept() {
    for a_is_later in [false, true] {
        let (a, b) = (Node::start().await, Node::start().await);
        let (on_a, _) = a.project(Some(ORIGIN)).await;
        let (on_b, _) = b.project(Some(SAME_ORIGIN)).await;
        let sides = [(&a, on_a, "of-a"), (&b, on_b, "of-b")];
        let (first, second) = if a_is_later {
            (sides[1], sides[0])
        } else {
            (sides[0], sides[1])
        };
        first
            .0
            .pick_at(first.1, LinkTracker::Linear, Some(&[first.2]), 10)
            .await;
        second
            .0
            .pick_at(second.1, LinkTracker::Linear, Some(&[second.2]), 20)
            .await;

        pair(&a, &b).await;
        quiet(&[&a, &b]).await;

        for (node, project, _) in sides {
            assert!(
                node.has(project, LinkTracker::Linear, Some(&[second.2]))
                    .await
            );
        }
        assert_eq!(a.stamp(), b.stamp());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_pick_and_its_removal_have_setup_look_again_on_both_machines() {
    let (a, b, on_a, on_b) = cloned().await;
    let mut feeds = [
        a.client.subscribe_setup().await.unwrap(),
        b.client.subscribe_setup().await.unwrap(),
    ];
    for feed in &mut feeds {
        kaneo_stands(feed, &CheckState::Passed).await;
    }

    a.pick(on_a, LinkTracker::Kaneo, Some(&["web"])).await;
    let unconnected = CheckState::Warning(CheckProblem::KaneoNotConnected);
    for feed in &mut feeds {
        kaneo_stands(feed, &unconnected).await;
    }

    b.pick(on_b, LinkTracker::Kaneo, Some(&[])).await;
    for feed in &mut feeds {
        kaneo_stands(feed, &CheckState::Passed).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_joining_machines_later_choice_counts_and_its_earlier_one_does_not() {
    let (fleet, member, on_fleet, _) = cloned().await;
    let tracker = LinkTracker::Linear;
    for (fleets, joinings, at, joins_wins) in [
        (Some(&["fleets"][..]), Some(&["joining"][..]), 10, false),
        (None, Some(&["joining"][..]), 10, false),
        (Some(&["fleets"][..]), None, 90, true),
        (None, Some(&["joining"][..]), 90, true),
    ] {
        fleet.pick_at(on_fleet, tracker, fleets, 50).await;
        quiet(&[&fleet, &member]).await;
        let joining = Node::start().await;
        let (on_joining, _) = joining.project(Some(ORIGIN)).await;
        joining.pick_at(on_joining, tracker, joinings, at).await;

        pair(&fleet, &joining).await;
        quiet(&[&fleet, &member, &joining]).await;

        let kept = if joins_wins { joinings } else { fleets };
        assert!(fleet.has(on_fleet, tracker, kept).await, "{kept:?}");
        assert!(joining.has(on_joining, tracker, kept).await, "{kept:?}");
        assert_eq!(fleet.stamp(), joining.stamp());
        fleet.client.fleet_remove(joining.key()).await.unwrap();
        until("it left", || joining.left()).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_received_pick_that_is_none_or_was_never_shared_is_left_out() {
    let (a, _b, on_a, _) = cloned().await;
    a.pick(on_a, LinkTracker::Kaneo, Some(&["web"])).await;
    let item = |revision, deleted, value| FleetItem {
        key: key(LinkTracker::Kaneo),
        stamp: Stamp {
            revision,
            deleted,
            renewal: 0,
            fresh: i64::MAX,
            by: a.key(),
        },
        value,
    };
    let list = |links| Some(ItemValue::IssueLinks { links: Some(links) });

    for broken in [
        item(9, false, list(vec![project_link("next")])),
        item(9, false, None),
        item(9, true, None),
        item(0, false, list(vec![container("other")])),
    ] {
        let taken = apply(a.shared(), a.key(), vec![broken]).await;
        assert_eq!(taken.left_out, [key(LinkTracker::Kaneo)]);
    }

    assert!(a.has(on_a, LinkTracker::Kaneo, Some(&["web"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn sharing_a_pick_from_before_the_origin_gives_it_to_the_other_members() {
    let (a, b) = paired().await;
    let tracker = LinkTracker::Linear;
    let (on_a, root) = a.project(None).await;
    let (on_b, _) = b.project(Some(ORIGIN)).await;
    a.pick(on_a, tracker, Some(&["from-quick-start"])).await;
    git(&root, &["remote", "add", "origin", ORIGIN]);
    share_soon(a.shared());
    quiet(&[&a, &b]).await;
    assert!(a.has(on_a, tracker, Some(&["from-quick-start"])).await);
    assert!(b.has(on_b, tracker, None).await, "nothing moves by itself");
    assert_eq!(a.stamps(), 0);

    a.client
        .change_issue_links(on_a, tracker, LinkChange::Share)
        .await
        .unwrap();

    until("B has the pick", || {
        b.has(on_b, tracker, Some(&["from-quick-start"]))
    })
    .await;
    assert!(a.has(on_a, tracker, Some(&["from-quick-start"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_that_cant_be_read_is_never_written_over_until_the_user_replaces_it() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Kaneo;
    a.pick(on_a, tracker, Some(&["web"])).await;
    until("B has the pick", || b.has(on_b, tracker, Some(&["web"]))).await;
    quiet(&[&a, &b]).await;
    stop(&a);
    stop(&b);
    picks::damage(a.shared(), ORIGIN_KEY, tracker);

    a.pick(on_a, LinkTracker::Linear, Some(&["team"])).await;
    for links in [Some(&["newer"][..]), Some(&[][..]), None] {
        b.pick(on_b, tracker, links).await;
        exchange(&a, &b).await;
        exchange(&b, &a).await;
        assert_eq!(picks::damaged(a.shared()), 1, "{links:?}");
    }
    assert!(
        b.has(on_b, LinkTracker::Linear, Some(&["team"])).await,
        "the other pick goes through"
    );

    b.pick(on_b, tracker, Some(&["newest"])).await;
    a.client
        .change_issue_links(on_a, tracker, LinkChange::FollowFile)
        .await
        .unwrap();
    exchange(&a, &b).await;
    exchange(&b, &a).await;

    assert_eq!(picks::damaged(a.shared()), 0);
    let settled = a.picked(on_a, tracker).await;
    assert_eq!(b.picked(on_b, tracker).await, settled);
}
