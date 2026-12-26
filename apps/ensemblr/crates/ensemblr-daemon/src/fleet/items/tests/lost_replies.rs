//! Exchanges in which one message never arrives (ADR 0259): what a member
//! removes stays gone, nothing vanishes, and one whole exchange later everyone
//! holds the same version. The messages are carried by hand, so nothing here
//! waits; only the answer to `Give`, which brings neither side anything, is lost
//! on a real connection.

use std::sync::atomic::Ordering;

use ensemblr_core::integrations::{IssueLink, LinkTracker};

use super::*;
use crate::integrations::links::tests::{self as picks, container};
use crate::integrations::trackers::now_ms;

/// Which message of an exchange never arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lost {
    /// The answer to `Exchange`.
    Exchanged,
    /// `Give`.
    Give,
    /// None of them.
    Nothing,
}

/// How far an exchange gets.
const LOST: [Lost; 3] = [Lost::Exchanged, Lost::Give, Lost::Nothing];

/// The kinds of item the Fleet shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Linear,
    Kaneo,
    Infisical,
    Row,
    Pick,
}

/// One item, the services it is of and the Machines that may hold it.
struct World {
    kind: Kind,
    linear: ensemblr_linear::fake::FakeLinear,
    kaneo: FakeKaneo,
    infisical: FakeInfisical,
    nodes: Vec<Node>,
    /// Each node's Project of [`ORIGIN`]'s repository.
    projects: Vec<ProjectId>,
}

impl World {
    /// `count` Machines of one Fleet that pass nothing on by themselves. The
    /// first had an item of `kind` before it joined.
    async fn new(kind: Kind, count: usize) -> Self {
        let mut world = Self {
            kind,
            linear: linear::fake().await,
            kaneo: kaneo().await,
            infisical: infisical().await,
            nodes: Vec::new(),
            projects: Vec::new(),
        };
        for _ in 0..count {
            let node = linear::node(&world.linear, false).await;
            stop(&node);
            world.projects.push(node.project(Some(ORIGIN)).await.0);
            world.nodes.push(node);
        }
        world.change(0, "first").await;
        for a in 0..count {
            for b in a + 1..count {
                pair(&world.nodes[a], &world.nodes[b]).await;
            }
        }
        for node in &world.nodes {
            node.shared().fleet.gossip.clear();
        }
        world
    }

    /// Connects, sets or picks the item on node `at`, over the one it has. `value`
    /// tells the versions of a kind that has one apart.
    async fn change(&self, at: usize, value: &str) {
        let node = &self.nodes[at];
        match self.kind {
            Kind::Linear => {
                linear::connect(node, &self.linear).await;
            }
            Kind::Kaneo => {
                node.add_kaneo(&self.kaneo).await;
            }
            Kind::Infisical => node.add_infisical(&self.infisical).await,
            Kind::Row => node.set(SecretScope::App, "ROW", value).await,
            Kind::Pick => {
                self.pick(at, Some(&[container("kept"), container(value)]))
                    .await;
            }
        }
    }

    /// Takes away what node `at` holds: the account, the row, or every link by
    /// following the settings file.
    async fn remove(&self, at: usize) {
        let client = &self.nodes[at].client;
        let overview = client.integrations_overview().await.unwrap();
        match self.kind {
            Kind::Linear => {
                client.linear_sign_out(overview.linear[0].id).await.unwrap();
            }
            Kind::Kaneo => {
                client.kaneo_sign_out(overview.kaneo[0].id).await.unwrap();
            }
            Kind::Infisical => {
                let accounts = client.infisical_accounts().await.unwrap();
                client
                    .remove_infisical_account(accounts[0].id)
                    .await
                    .unwrap();
            }
            Kind::Row => {
                client
                    .delete_secret_row(SecretScope::App, "ROW".to_owned())
                    .await
                    .unwrap();
            }
            Kind::Pick => self.pick(at, None).await,
        }
    }

    /// Picks `links` on node `at` for its Project.
    async fn pick(&self, at: usize, links: Option<&[IssueLink]>) {
        picks::pick(
            self.nodes[at].shared(),
            self.projects[at],
            LinkTracker::Linear,
            links,
            now_ms(),
        )
        .await;
    }

    /// What node `at` holds of the item, its value included where the kind has
    /// one; `None` for nothing.
    async fn holds(&self, at: usize) -> Option<String> {
        let node = &self.nodes[at];
        let overview = node.client.integrations_overview().await.unwrap();
        match self.kind {
            Kind::Linear => {
                let account = overview.linear.first()?;
                Some(linear::token(node, account.id, true).await)
            }
            Kind::Kaneo => overview
                .kaneo
                .first()
                .map(|account| account.address.clone()),
            Kind::Infisical => node.client_secret().await,
            Kind::Row => node.value(None, "ROW").await,
            Kind::Pick => node
                .picked(self.projects[at], LinkTracker::Linear)
                .await
                .map(|ids| ids.join(" ")),
        }
    }

    /// The version node `at` holds, a tombstone's too.
    fn version(&self, at: usize) -> Option<Stamp> {
        let key = match self.kind {
            Kind::Linear => linear::organization(),
            Kind::Kaneo => ItemKey::Kaneo {
                address: self.kaneo.endpoints.web.clone(),
                user: kaneo_user(&self.nodes, at)?,
            },
            Kind::Infisical => ItemKey::Infisical {
                site_url: self.infisical.url(),
                client_id: CLIENT_ID.to_owned(),
            },
            Kind::Row => ItemKey::AppRow {
                name: "ROW".to_owned(),
            },
            Kind::Pick => ItemKey::IssueLinks {
                origin: "github.com/acme/web".to_owned(),
                tracker: LinkTracker::Linear,
            },
        };
        super::super::version(self.nodes[at].shared(), &key).unwrap()
    }

    /// Node `caller` exchanges with `member`, and `lost` never arrives. Checks
    /// that each value was sent at the stamp its sender had stored by then, and
    /// that none is stored at revision 0.
    async fn exchange(&self, caller: usize, member: usize, lost: Lost) {
        let (a, b) = (&self.nodes[caller], &self.nodes[member]);
        let offer = super::super::offer(a.shared(), a.key(), false)
            .await
            .unwrap();
        let answer = super::super::answer(b.shared(), b.key(), Some(a.key()), offer, false)
            .await
            .unwrap();
        stored_as_sent(b, &answer.items);
        if lost != Lost::Exchanged {
            let give = super::super::give(a.shared(), a.key(), Some(b.key()), &answer.want, false)
                .await
                .unwrap();
            stored_as_sent(a, &give);
            if lost != Lost::Give {
                assert_eq!(apply(b.shared(), b.key(), give).await.left_out, []);
            }
            assert_eq!(apply(a.shared(), a.key(), answer.items).await.left_out, []);
        }
        for node in [a, b] {
            assert_eq!(unshared_stamps(node), 0);
        }
    }

    /// Checks that every node holds `expected`, all at one version.
    async fn all_hold(&self, expected: Option<&str>, case: &str) {
        for at in 0..self.nodes.len() {
            assert_eq!(self.holds(at).await.as_deref(), expected, "{case}");
            assert_eq!(self.version(at), self.version(0), "{case}");
        }
        assert!(self.version(0).unwrap().revision > 1, "{case}");
    }
}

/// Checks that `node` stores each of `items`, which it has packed and nobody has
/// received, at the stamp it goes out with, above revision 0.
fn stored_as_sent(node: &Node, items: &[FleetItem]) {
    for item in items {
        let stored = super::super::version(node.shared(), &item.key).unwrap();
        assert_eq!(stored, Some(item.stamp));
        assert!(item.stamp.revision > 0);
    }
}

/// How many stamps `node` stores at revision 0.
fn unshared_stamps(node: &Node) -> u32 {
    let count = "SELECT count(*) FROM fleet_items WHERE json_extract(stamp, '$.revision') = 0";
    let store = node.shared().state.store();
    store
        .read(|sql| Ok(sql.query_row(count, [], |row| row.get(0))?))
        .unwrap()
}

/// Kaneo's id of the user the fake signs in, from the names of the items node
/// `at` of `nodes` has stamps for.
fn kaneo_user(nodes: &[Node], at: usize) -> Option<String> {
    let stamps = super::super::stamps(nodes[at].shared()).unwrap();
    stamps.into_keys().find_map(|key| match key {
        ItemKey::Kaneo { user, .. } => Some(user),
        _ => None,
    })
}

/// Breaks the first exchange of two members off in every way, with the item on
/// either side, then has each that holds it remove or change it.
async fn two_members(kind: Kind) {
    for lost in LOST {
        for (caller, member) in [(0, 1), (1, 0)] {
            for (actor, removes) in [(0, true), (0, false), (1, true), (1, false)] {
                let case = format!("{kind:?} {lost:?} {caller} calls, {actor} acts, {removes}");
                let world = World::new(kind, 2).await;
                world.exchange(caller, member, lost).await;
                if world.holds(actor).await.is_none() {
                    continue;
                }
                if removes {
                    world.remove(actor).await;
                } else {
                    world.change(actor, "second").await;
                }
                let kept = world.holds(actor).await;
                assert_eq!(kept.is_none(), removes, "{case}");

                world.exchange(caller, member, Lost::Nothing).await;

                world.all_hold(kept.as_deref(), &case).await;
            }
        }
    }
}

/// Breaks an exchange of the first two of three members off in every way, then
/// has a removal go round through the third, from either end.
async fn three_members(kind: Kind) {
    for lost in LOST {
        for (caller, member) in [(0, 1), (1, 0)] {
            for remover in [0, 2] {
                let case = format!("{kind:?} {lost:?} {caller} calls, {remover} removes");
                let world = World::new(kind, 3).await;
                world.exchange(caller, member, lost).await;
                world.exchange(2, 1, Lost::Nothing).await;
                world.exchange(2, 0, Lost::Nothing).await;
                assert!(world.holds(0).await.is_some(), "{case}: it vanished");
                assert_eq!(world.holds(2).await, world.holds(0).await, "{case}");

                world.remove(remover).await;
                let route = if remover == 0 {
                    [(2, 0), (1, 2)]
                } else {
                    [(1, 2), (0, 1)]
                };
                for (from, to) in route {
                    world.exchange(from, to, Lost::Nothing).await;
                }

                world.all_hold(None, &case).await;
                world.exchange(caller, member, Lost::Nothing).await;
                world.all_hold(None, &case).await;
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_member_removes_after_its_answer_to_give_was_lost_stays_gone() {
    for kind in [
        Kind::Linear,
        Kind::Kaneo,
        Kind::Infisical,
        Kind::Row,
        Kind::Pick,
    ] {
        let case = format!("{kind:?}");
        let world = World::new(kind, 2).await;
        let (caller, member) = (world.nodes[0].shared(), world.nodes[1].shared());

        member.fleet.lose_given.store(true, Ordering::Relaxed);
        let heard = gossip::ask_members(caller).await;
        assert_eq!(heard.completed.len(), 0, "{case}: the answer arrived");
        assert_eq!(world.version(0), world.version(1), "{case}");
        assert!(world.holds(1).await.is_some(), "{case}: it never arrived");

        world.remove(1).await;
        let heard = gossip::ask_members(caller).await;
        assert_eq!(heard.completed.len(), 1, "{case}");
        world.all_hold(None, &case).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_account_after_a_broken_off_exchange() {
    two_members(Kind::Linear).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_account_after_a_broken_off_exchange() {
    two_members(Kind::Kaneo).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_infisical_account_after_a_broken_off_exchange() {
    two_members(Kind::Infisical).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_row_after_a_broken_off_exchange() {
    two_members(Kind::Row).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_after_a_broken_off_exchange() {
    two_members(Kind::Pick).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_linear_account_removed_through_a_third_member() {
    three_members(Kind::Linear).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_account_removed_through_a_third_member() {
    three_members(Kind::Kaneo).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_infisical_account_removed_through_a_third_member() {
    three_members(Kind::Infisical).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_row_removed_through_a_third_member() {
    three_members(Kind::Row).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_dropped_through_a_third_member() {
    three_members(Kind::Pick).await;
}
