//! Issue links between daemons and on one (ADR 0276): who ends up with which
//! list, and what the Backlog shows by it.

use ensemblr_core::integrations::{IssueLink, LinkKind, LinkTracker};
use ensemblr_linear::fake::{FakeLinear, Issue, org};

use super::*;
use crate::integrations::trackers::now_ms;

/// The other address of [`ORIGIN`]'s repository.
const SAME_ORIGIN: &str = "https://github.com/Acme/Web";

/// The normalised [`ORIGIN`], as the Fleet names it.
const ORIGIN_KEY: &str = "github.com/acme/web";

/// A link to the team or Kaneo project `id`.
fn container(id: &str) -> IssueLink {
    IssueLink {
        kind: LinkKind::Container,
        id: id.to_owned(),
        name: format!("Name of {id}"),
    }
}

/// A link to the Linear project `id`.
fn project_link(id: &str) -> IssueLink {
    IssueLink {
        kind: LinkKind::Project,
        ..container(id)
    }
}

/// What the Fleet calls the pick of [`ORIGIN`]'s repository for `tracker`.
fn key(tracker: LinkTracker) -> ItemKey {
    ItemKey::IssueLinks {
        origin: ORIGIN_KEY.to_owned(),
        tracker,
    }
}

/// Waits until a pick made now is later than every one before.
async fn later() {
    let now = now_ms();
    until("the clock moves on", || std::future::ready(now_ms() > now)).await;
}

impl Node {
    /// Picks `links` for `project`, or drops its pick with `None`.
    async fn pick(&self, project: ProjectId, tracker: LinkTracker, links: Option<&[&str]>) {
        let links = links.map(|ids| ids.iter().map(|id| container(id)).collect());
        self.client
            .set_issue_links(project, tracker, links)
            .await
            .unwrap();
    }

    /// The ids picked for `project`, as Settings reads them; `None` for no pick.
    async fn picked(&self, project: ProjectId, tracker: LinkTracker) -> Option<Vec<String>> {
        let view = self.client.read_repo_settings(project, None).await.unwrap();
        let links = match tracker {
            LinkTracker::Linear => view.issue_links.linear,
            LinkTracker::Kaneo => view.issue_links.kaneo,
        };
        Some(links.picked?.into_iter().map(|link| link.id).collect())
    }

    /// Whether what is picked for `project` is `ids`, or nothing for `None`.
    async fn has(&self, project: ProjectId, tracker: LinkTracker, ids: Option<&[&str]>) -> bool {
        let ids = ids.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect());
        self.picked(project, tracker).await == ids
    }

    /// The identifiers on its Backlog, in order.
    async fn backlog(&self) -> Vec<String> {
        let feed = self.client.subscribe_trackers().await.unwrap();
        let mut identifiers: Vec<String> = feed
            .issues()
            .iter()
            .map(|issue| issue.identifier.clone())
            .collect();
        identifiers.sort();
        identifiers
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

/// A fake Linear with ENG-1, in the project `next`, and ENG-2, in none.
async fn linear_with_issues() -> FakeLinear {
    let fake = FakeLinear::start().await.unwrap();
    let issue = |id: &str, identifier: &str| Issue {
        id: id.to_owned(),
        identifier: identifier.to_owned(),
        team_id: "team".to_owned(),
        title: "An issue".to_owned(),
        state_type: "unstarted".to_owned(),
        priority: 2,
        updated_at: "2026-10-20T10:00:00.000Z".to_owned(),
    };
    fake.seed(org(
        "org",
        "Organization",
        "team",
        vec![issue("one", "ENG-1"), issue("two", "ENG-2")],
    ));
    fake.put_in_project("one", "next", "Ensemblr Next");
    fake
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
        b.backlog().await == ["ENG-1", "ENG-2"]
    })
    .await;

    a.client
        .set_issue_links(on_a, LinkTracker::Linear, Some(vec![project_link("next")]))
        .await
        .unwrap();

    until("B lists the project's issue alone", || async {
        b.backlog().await == ["ENG-1"]
    })
    .await;
    assert!(b.has(on_b, LinkTracker::Linear, Some(&["next"])).await);

    a.pick(on_a, LinkTracker::Linear, None).await;
    until("B lists both again", || async {
        b.backlog().await == ["ENG-1", "ENG-2"]
    })
    .await;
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
    a.client
        .set_issue_links(on_a, LinkTracker::Linear, Some(vec![project_link("next")]))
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
        !b.backlog().await.is_empty()
    })
    .await;
    assert_eq!(b.backlog().await, ["ENG-1"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_empty_pick_arrives_as_empty_and_a_dropped_one_as_none() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["team"])).await;
    until("B has the pick", || b.has(on_b, tracker, Some(&["team"]))).await;

    a.pick(on_a, tracker, Some(&[])).await;
    until("B has the empty pick", || b.has(on_b, tracker, Some(&[]))).await;

    b.pick(on_b, tracker, None).await;
    until("A has no pick", || a.has(on_a, tracker, None)).await;
    assert!(a.stamp().unwrap().deleted);
    quiet(&[&a, &b]).await;
    assert!(b.has(on_b, tracker, None).await);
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
    a.pick(on_a, tracker, Some(&["a-one"])).await;
    a.pick(on_a, tracker, Some(&["a-two"])).await;
    later().await;
    b.pick(on_b, tracker, Some(&["b"])).await;
    exchange(&b, &a).await;
    for (node, project) in [(&a, on_a), (&b, on_b)] {
        assert!(
            node.has(project, tracker, Some(&["a-two"])).await,
            "the list changed more often wins"
        );
    }

    b.pick(on_b, tracker, Some(&["b-later-lost"])).await;
    later().await;
    a.pick(on_a, tracker, Some(&["a-last"])).await;
    exchange(&b, &a).await;
    for (node, project) in [(&a, on_a), (&b, on_b)] {
        assert!(
            node.has(project, tracker, Some(&["a-last"])).await,
            "of as many changes the later pick wins, whole"
        );
    }
    assert_eq!(a.stamp(), b.stamp());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_beats_a_drop_made_apart_with_as_many_changes() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["team"])).await;
    until("B has the pick", || b.has(on_b, tracker, Some(&["team"]))).await;
    quiet(&[&a, &b]).await;
    stop(&a);
    stop(&b);

    a.pick(on_a, tracker, Some(&["kept"])).await;
    later().await;
    b.pick(on_b, tracker, None).await;
    exchange(&a, &b).await;

    assert!(a.has(on_a, tracker, Some(&["kept"])).await);
    assert!(b.has(on_b, tracker, Some(&["kept"])).await);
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
    until("A drops it", || a.has(on_a, tracker, None)).await;
    let dropped = a.stamp();
    leftovers(a.shared()).await;
    assert_eq!(a.stamp(), dropped, "a member keeps its tombstones");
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
            .pick(first.1, LinkTracker::Linear, Some(&[first.2]))
            .await;
        later().await;
        second
            .0
            .pick(second.1, LinkTracker::Linear, Some(&[second.2]))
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
async fn a_joining_machines_pick_outlives_a_drop_and_loses_to_a_later_one() {
    let (fleet, member, on_fleet, _) = cloned().await;
    let tracker = LinkTracker::Linear;
    let older = Node::start().await;
    let (on_older, _) = older.project(Some(ORIGIN)).await;
    older.pick(on_older, tracker, Some(&["older"])).await;
    later().await;
    fleet.pick(on_fleet, tracker, Some(&["fleets"])).await;

    pair(&fleet, &older).await;
    quiet(&[&fleet, &member, &older]).await;
    assert!(older.has(on_older, tracker, Some(&["fleets"])).await);

    fleet.pick(on_fleet, tracker, None).await;
    quiet(&[&fleet, &member, &older]).await;
    let joining = Node::start().await;
    let (on_joining, _) = joining.project(Some(ORIGIN)).await;
    joining.pick(on_joining, tracker, Some(&["joining"])).await;
    pair(&fleet, &joining).await;

    until("the Fleet takes the joining Machine's pick", || {
        fleet.has(on_fleet, tracker, Some(&["joining"]))
    })
    .await;
    assert!(joining.has(on_joining, tracker, Some(&["joining"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_received_list_its_tracker_cant_keep_is_left_out() {
    let (a, _b, on_a, _) = cloned().await;
    a.pick(on_a, LinkTracker::Kaneo, Some(&["web"])).await;
    let item = |links: Option<Vec<IssueLink>>| FleetItem {
        key: key(LinkTracker::Kaneo),
        stamp: Stamp {
            revision: 9,
            deleted: false,
            renewal: 0,
            fresh: 9,
            by: a.key(),
        },
        value: links.map(|links| ItemValue::IssueLinks { links }),
    };

    for broken in [item(Some(vec![project_link("next")])), item(None)] {
        let taken = apply(a.shared(), a.key(), vec![broken]).await;
        assert_eq!(taken.left_out, [key(LinkTracker::Kaneo)]);
    }

    assert!(a.has(on_a, LinkTracker::Kaneo, Some(&["web"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_moves_to_the_origin_its_repository_gets_and_is_shared_from_there() {
    let (a, b) = paired().await;
    let tracker = LinkTracker::Linear;
    let (on_a, root) = a.project(None).await;
    let (on_b, _) = b.project(Some(ORIGIN)).await;
    a.pick(on_a, tracker, Some(&["from-quick-start"])).await;

    git(&root, &["remote", "add", "origin", ORIGIN]);
    assert!(
        a.has(on_a, tracker, Some(&["from-quick-start"])).await,
        "it is in effect before it has moved"
    );
    share_soon(a.shared());

    until("B has the pick", || {
        b.has(on_b, tracker, Some(&["from-quick-start"]))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_pick_gives_way_to_the_origins_own_and_outlives_its_tombstone() {
    let (a, _b, on_a, _) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["the-origins"])).await;
    let (second, root) = a.project(None).await;
    a.pick(second, tracker, Some(&["own"])).await;
    git(&root, &["remote", "add", "origin", ORIGIN]);

    assert!(a.has(second, tracker, Some(&["the-origins"])).await);
    a.pick(on_a, tracker, None).await;
    assert!(
        a.has(second, tracker, None).await,
        "the Project's own was dropped"
    );

    let (third, root) = a.project(None).await;
    a.pick(third, tracker, Some(&["after"])).await;
    git(&root, &["remote", "add", "origin", ORIGIN]);
    let dropped = a.stamp().unwrap();
    assert!(dropped.deleted);
    let holding = held(a.shared(), a.key()).unwrap();

    let moved = holding[&key(tracker)].stamp;
    assert!(moved > dropped && !moved.deleted);
    assert!(a.has(on_a, tracker, Some(&["after"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_projects_of_one_origin_share_a_pick_which_outlives_them() {
    let a = Node::start().await;
    let tracker = LinkTracker::Kaneo;
    let (one, root) = a.project(Some(ORIGIN)).await;
    let (two, _) = a.project(Some(SAME_ORIGIN)).await;
    let (lonely, lonely_root) = a.project(None).await;
    a.pick(one, tracker, Some(&["web"])).await;
    a.pick(lonely, tracker, Some(&["own"])).await;
    assert!(a.has(two, tracker, Some(&["web"])).await);

    for project in [one, two, lonely] {
        a.client.remove_project(project).await.unwrap();
    }

    let again = a.client.add_project(&root).await.unwrap().id;
    assert!(a.has(again, tracker, Some(&["web"])).await);
    let again = a.client.add_project(&lonely_root).await.unwrap().id;
    assert!(a.has(again, tracker, None).await);
    let left: u32 = a
        .shared()
        .state
        .store()
        .read(|sql| Ok(sql.query_row("SELECT count(*) FROM issue_links", [], |row| row.get(0))?))
        .unwrap();
    assert_eq!(left, 1, "a pick under a Project's id goes with it");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_the_tracker_cant_keep_and_an_unknown_project_are_refused() {
    let a = Node::start().await;
    let (project, _) = a.project(None).await;
    let refused = |project, links| {
        a.client
            .set_issue_links(project, LinkTracker::Kaneo, Some(links))
    };

    assert!(refused(project, vec![project_link("next")]).await.is_err());
    assert!(refused(project, vec![container("")]).await.is_err());
    assert!(
        refused(ProjectId::from_uuid(uuid::Uuid::nil()), Vec::new())
            .await
            .is_err()
    );
    assert!(a.has(project, LinkTracker::Kaneo, None).await);
}
