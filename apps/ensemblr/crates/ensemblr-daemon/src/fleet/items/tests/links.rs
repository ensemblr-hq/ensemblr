//! Issue links between daemons and on one (ADR 0276): who ends up with which
//! list, and what the Backlog shows by it.

use ensemblr_client::ClientError;
use ensemblr_client::integrations::TrackersEvent;
use ensemblr_client::settings::Followed;
use ensemblr_core::integrations::{IssueLink, LinearIssueId, LinkKind, LinkTracker, TrackerKey};
use ensemblr_core::setup::{CheckId, CheckProblem, CheckState};
use ensemblr_linear::fake::{FakeLinear, Issue, org};

use ensemblr_protocol::IntegrationsFailure;
use ensemblr_protocol::settings::SeenLinks;
use rusqlite::params;

use super::*;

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

/// Whether `answer` is the refusal `failure`.
fn is_refusal(answer: &Result<(), ClientError>, failure: &IntegrationsFailure) -> bool {
    matches!(answer, Err(ClientError::Daemon(Failure::Integrations(said))) if said == failure)
}

impl Node {
    /// The list Settings shows for `tracker` of `project`, as a change names it.
    async fn seen(&self, project: ProjectId, tracker: LinkTracker) -> SeenLinks {
        let view = self.client.read_repo_settings(project, None).await.unwrap();
        view.issue_links.seen(tracker)
    }

    /// Asks to make `links` the pick for `tracker` of `project`, from the list
    /// Settings shows now. Returns the answer.
    async fn set_links(
        &self,
        project: ProjectId,
        tracker: LinkTracker,
        links: Option<Vec<IssueLink>>,
    ) -> Result<(), ClientError> {
        let seen = self.seen(project, tracker).await;
        self.client
            .set_issue_links(project, tracker, seen, links)
            .await
    }

    /// Picks `links` for `project`, or drops its pick with `None`.
    async fn pick(&self, project: ProjectId, tracker: LinkTracker, links: Option<&[&str]>) {
        let links = links.map(|ids| ids.iter().map(|id| container(id)).collect());
        self.set_links(project, tracker, links).await.unwrap();
    }

    /// Picks `links` for `project` of [`ORIGIN`]'s repository, or drops its
    /// pick, as [`pick`](Self::pick) does with the clock at `at`. Nothing may
    /// share it before this returns.
    async fn pick_at(
        &self,
        project: ProjectId,
        tracker: LinkTracker,
        links: Option<&[&str]>,
        at: i64,
    ) {
        self.pick(project, tracker, links).await;
        let write = |sql: &rusqlite::Transaction<'_>| {
            let key = key(tracker);
            if let Some((stamp, _)) = super::super::stamp_of(sql, &key)? {
                super::super::put(sql, &key, &Stamp { fresh: at, ..stamp }, None)?;
            }
            sql.execute(
                "UPDATE issue_links SET picked_at = ?1 WHERE scope_id = ?2 AND tracker = ?3",
                params![at, ORIGIN_KEY, tracker.as_str()],
            )?;
            Ok(())
        };
        self.shared().state.store().local(write).unwrap();
    }

    /// Takes the stamp off the pick for `tracker` of [`ORIGIN`]'s repository, as
    /// though it had been made before this Machine joined.
    fn unshare(&self, tracker: LinkTracker) {
        let write = |sql: &rusqlite::Transaction<'_>| {
            sql.execute(
                "DELETE FROM fleet_items WHERE item = ?1",
                [key(tracker).to_text()],
            )?;
            Ok(())
        };
        self.shared().state.store().local(write).unwrap();
    }

    /// Damages the pick for `tracker` of [`ORIGIN`]'s repository.
    fn damage(&self, tracker: LinkTracker) {
        let write = |sql: &rusqlite::Transaction<'_>| {
            let damaged = sql.execute(
                "UPDATE issue_links SET links = '[{' WHERE scope_id = ?1 AND tracker = ?2",
                params![ORIGIN_KEY, tracker.as_str()],
            )?;
            assert_eq!(damaged, 1);
            Ok(())
        };
        self.shared().state.store().local(write).unwrap();
    }

    /// The ids picked for `project`, as Settings reads them; `None` for no pick.
    async fn picked(&self, project: ProjectId, tracker: LinkTracker) -> Option<Vec<String>> {
        let view = self.client.read_repo_settings(project, None).await.unwrap();
        let links = view.issue_links.of(tracker).picked.as_ref()?;
        Some(links.iter().map(|link| link.id.clone()).collect())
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
    let mut feed = b.client.subscribe_trackers().await.unwrap();

    a.set_links(on_a, LinkTracker::Linear, Some(vec![project_link("next")]))
        .await
        .unwrap();

    assert_eq!(moved(&mut feed).await, (vec![], vec!["two".to_owned()]));
    assert!(b.has(on_b, LinkTracker::Linear, Some(&["next"])).await);

    a.pick(on_a, LinkTracker::Linear, None).await;
    assert_eq!(moved(&mut feed).await, (vec!["two".to_owned()], vec![]));
}

/// The ids of the Linear issues the next change of `feed` that has any puts on
/// the Backlog, and of those it takes off.
async fn moved(
    feed: &mut ensemblr_client::integrations::TrackersFeed,
) -> (Vec<String>, Vec<String>) {
    let id = |key: &TrackerKey| match key {
        TrackerKey::Linear { issue, .. } => issue.to_string(),
        other => panic!("not a Linear issue: {other:?}"),
    };
    loop {
        let event = tokio::time::timeout(PATIENCE, feed.next()).await;
        let TrackersEvent::Changed {
            upserts, removed, ..
        } = event.expect("the Backlog changes").unwrap()
        else {
            continue;
        };
        if !upserts.is_empty() || !removed.is_empty() {
            return (
                upserts.iter().map(|issue| id(&issue.key)).collect(),
                removed.iter().map(id).collect(),
            );
        }
    }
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
    a.set_links(on_a, LinkTracker::Linear, Some(vec![project_link("next")]))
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
async fn a_pick_beats_a_drop_made_apart_with_as_many_changes() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["team"])).await;
    until("B has the pick", || b.has(on_b, tracker, Some(&["team"]))).await;
    quiet(&[&a, &b]).await;
    stop(&a);
    stop(&b);

    a.pick_at(on_a, tracker, Some(&["kept"]), 10).await;
    b.pick_at(on_b, tracker, None, 20).await;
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
async fn a_joining_machines_pick_outlives_a_drop_and_loses_to_a_later_one() {
    let (fleet, member, on_fleet, _) = cloned().await;
    let tracker = LinkTracker::Linear;
    let older = Node::start().await;
    let (on_older, _) = older.project(Some(ORIGIN)).await;
    older.pick_at(on_older, tracker, Some(&["older"]), 10).await;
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
        a.client.set_issue_links(
            project,
            LinkTracker::Kaneo,
            SeenLinks::default(),
            Some(links),
        )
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

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_whose_exchange_broke_off_can_still_be_changed_and_dropped() {
    let tracker = LinkTracker::Linear;
    for change in [None, Some(&[][..])] {
        let (a, b, on_a, on_b) = cloned().await;
        stop(&a);
        stop(&b);
        a.pick_at(on_a, tracker, Some(&["before-the-fleet"]), 100)
            .await;
        a.unshare(tracker);
        let given = everything(&a).await;
        assert_eq!(given[0].stamp.revision, 0);
        let taken = apply(b.shared(), b.key(), given).await;
        assert_eq!(taken.left_out, []);
        assert!(b.has(on_b, tracker, Some(&["before-the-fleet"])).await);

        a.pick_at(on_a, tracker, change, 50).await;
        exchange(&a, &b).await;

        assert!(a.has(on_a, tracker, change).await, "{change:?}");
        assert!(b.has(on_b, tracker, change).await, "{change:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn outside_a_fleet_a_pick_becomes_the_origins_as_soon_as_there_is_one() {
    let a = Node::start().await;
    let tracker = LinkTracker::Linear;
    let (first, root) = a.project(None).await;
    a.pick(first, tracker, Some(&["team"])).await;
    git(&root, &["remote", "add", "origin", ORIGIN]);

    let (clone, _) = a.project(Some(SAME_ORIGIN)).await;
    assert!(a.has(clone, tracker, Some(&["team"])).await);

    git(
        &root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:acme/other.git",
        ],
    );
    assert!(
        a.has(first, tracker, None).await,
        "another origin is another repository"
    );
    assert!(a.has(clone, tracker, Some(&["team"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_whose_repository_got_an_origin_outlives_its_project() {
    let a = Node::start().await;
    let tracker = LinkTracker::Linear;
    let (first, root) = a.project(None).await;
    a.pick(first, tracker, Some(&["team"])).await;
    git(&root, &["remote", "add", "origin", ORIGIN]);

    a.client.remove_project(first).await.unwrap();

    let (clone, _) = a.project(Some(SAME_ORIGIN)).await;
    assert!(a.has(clone, tracker, Some(&["team"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_made_from_another_origins_list_is_refused() {
    let a = Node::start().await;
    let tracker = LinkTracker::Linear;
    let (project, root) = a.project(Some(ORIGIN)).await;
    a.pick(project, tracker, Some(&["x", "y"])).await;
    let seen = a.seen(project, tracker).await;
    git(
        &root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:acme/other.git",
        ],
    );
    a.pick(project, tracker, Some(&["others"])).await;

    let answer = a
        .client
        .set_issue_links(project, tracker, seen, Some(vec![container("x")]))
        .await;

    assert!(is_refusal(&answer, &IntegrationsFailure::IssueLinksChanged));
    assert!(a.has(project, tracker, Some(&["others"])).await);
    git(&root, &["remote", "set-url", "origin", ORIGIN]);
    assert!(a.has(project, tracker, Some(&["x", "y"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_made_from_a_list_another_machine_changed_since_is_refused() {
    let (a, b, on_a, on_b) = cloned().await;
    let tracker = LinkTracker::Linear;
    a.pick(on_a, tracker, Some(&["x", "y"])).await;
    until("B has both", || b.has(on_b, tracker, Some(&["x", "y"]))).await;
    let seen = b.seen(on_b, tracker).await;
    a.pick(on_a, tracker, Some(&["y"])).await;
    until("B has the removal", || b.has(on_b, tracker, Some(&["y"]))).await;

    let stale = Some(vec![container("x"), container("y"), container("z")]);
    let answer = b.client.set_issue_links(on_b, tracker, seen, stale).await;

    assert!(is_refusal(&answer, &IntegrationsFailure::IssueLinksChanged));
    quiet(&[&a, &b]).await;
    assert!(a.has(on_a, tracker, Some(&["y"])).await);
    assert!(b.has(on_b, tracker, Some(&["y"])).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_that_cant_be_read_hides_no_other_and_isnt_taken_for_none() {
    let fake = linear_with_issues().await;
    let a = linear::node(&fake, false).await;
    let account = linear::connect(&a, &fake).await;
    let tracker = LinkTracker::Linear;
    let (broken, _) = a.project(Some(ORIGIN)).await;
    a.pick(broken, tracker, Some(&["team"])).await;
    a.damage(tracker);
    a.client.refresh_trackers(true).await.unwrap();
    assert!(a.backlog().await.is_empty(), "it takes nothing");

    let (other, _) = a.project(None).await;
    a.set_links(other, tracker, Some(vec![project_link("next")]))
        .await
        .unwrap();

    assert!(a.has(other, tracker, Some(&["next"])).await);
    until("the other repository's issue is listed", || async {
        a.backlog().await == ["ENG-1"]
    })
    .await;
    let seen = a.seen(broken, tracker).await;
    assert!(seen.links.unreadable && seen.links.picked.is_none());
    let unreadable = IntegrationsFailure::IssueLinksUnreadable;
    for links in [Some(vec![container("team")]), None] {
        let answer = a.set_links(broken, tracker, links).await;
        assert!(is_refusal(&answer, &unreadable));
    }
    let created = a
        .client
        .create_workspace(NewWorkspace {
            id: None,
            project: broken,
            source: SourceRequest::LinearIssue {
                account,
                issue: LinearIssueId::new("one"),
            },
            base: None,
            name: None,
            prompt: None,
        })
        .await;
    assert!(is_refusal(&created.map(drop), &unreadable));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_that_cant_be_read_stops_no_other_from_being_shared() {
    let (a, b, on_a, on_b) = cloned().await;
    a.pick(on_a, LinkTracker::Kaneo, Some(&["web"])).await;
    until("B has the pick", || {
        b.has(on_b, LinkTracker::Kaneo, Some(&["web"]))
    })
    .await;
    quiet(&[&a, &b]).await;
    a.damage(LinkTracker::Kaneo);

    a.pick(on_a, LinkTracker::Linear, Some(&["team"])).await;
    until("B has the other pick", || {
        b.has(on_b, LinkTracker::Linear, Some(&["team"]))
    })
    .await;
    b.pick(on_b, LinkTracker::Kaneo, Some(&["newer"])).await;
    b.pick(on_b, LinkTracker::Linear, Some(&["newer"])).await;

    until("A has the newer one", || {
        a.has(on_a, LinkTracker::Linear, Some(&["newer"]))
    })
    .await;
    let kaneo = a.seen(on_a, LinkTracker::Kaneo).await;
    assert!(kaneo.links.unreadable, "nothing is written over it");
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

/// Follows the Setup subscription `feed` until its Kaneo check stands at
/// `state`.
async fn kaneo_stands(feed: &mut ensemblr_client::settings::SetupSubscription, state: &CheckState) {
    let stands = |report: &ensemblr_core::setup::SetupReport| {
        let mut checks = report.checks.iter();
        checks.any(|check| check.id == CheckId::Kaneo && check.state == *state)
    };
    let mut there = stands(feed.start());
    while !there {
        let next = tokio::time::timeout(PATIENCE, feed.next()).await;
        if let Followed::Changed(report) = next.expect("Setup changes").unwrap() {
            there = stands(&report);
        }
    }
}
