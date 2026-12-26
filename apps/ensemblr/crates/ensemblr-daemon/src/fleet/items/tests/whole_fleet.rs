//! Exchanges among whole Fleets in which something can't be read, sent or
//! applied (ADR 0259): the rest goes through, and nothing is lost by it.

use super::linear::{connect, expire, fake, node, organization, token, world};
use super::*;
use crate::integrations::linear::{accounts, problem::Problem, tokens};
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::fake::FakeLinear;
use ensemblr_protocol::KaneoAccountState;

/// The app's row `name` as the Fleet calls it.
fn app_row(name: &str) -> ItemKey {
    ItemKey::AppRow { name: name.into() }
}

/// The row item `name` holding `value` at `revision`, written by `by`.
fn row_item(name: &str, value: &str, revision: u64, by: MachineKey) -> FleetItem {
    FleetItem {
        key: app_row(name),
        stamp: Stamp {
            revision,
            deleted: false,
            renewal: 0,
            fresh: 0,
            by,
        },
        value: Some(ItemValue::Row {
            value: SecretValue::new(value.into()),
            updated_at: "2026-01-01T00:00:00Z".into(),
        }),
    }
}

/// Deletes from `node`'s keyring the value of its shared app row `name`.
async fn lose_row(node: &Node, name: &str) {
    let keyring = &node.shared().integrations.keyring;
    keyring.delete(&keys::shared_app_row(name)).await.unwrap();
}

/// Runs `sql` on `node`'s local tables.
fn batch(node: &Node, sql: &str) {
    let mut store = node.shared().state.store();
    store.local(|db| Ok(db.execute_batch(sql)?)).unwrap();
}

/// Makes every write to `table` of `node`'s store fail until `allow`.
pub(super) fn refuse(node: &Node, write: &str, table: &str) {
    let trigger = format!(
        "CREATE TEMP TRIGGER refused BEFORE {write} ON {table} \
         BEGIN SELECT RAISE(FAIL, 'injected'); END"
    );
    batch(node, &trigger);
}

/// Ends what [`refuse`] started on `node`.
fn allow(node: &Node) {
    batch(node, "DROP TRIGGER refused");
}

/// `node`'s stamp of `key`.
fn stamp(node: &Node, key: &ItemKey) -> Option<Stamp> {
    super::super::version(node.shared(), key).unwrap()
}

/// `node` joins `of`'s Fleet with neither passing anything on by itself; with
/// `calls` it can't be dialled, else `of` can't, so [`rounds`] has one side do
/// all the calling.
async fn join(of: &Node, node: &Node, calls: bool) {
    stop(of);
    stop(node);
    let deaf = if calls { node } else { of };
    deaf.listen(Listen::Off).await;
    pair(of, node).await;
}

/// Has each of `callers` exchange with the members it reaches, `times` over.
async fn rounds(callers: &[&Node], times: usize) {
    for _ in 0..times {
        for caller in callers {
            let heard = gossip::ask_members(caller.shared()).await;
            assert!(!heard.completed.is_empty(), "no exchange went through");
        }
    }
}

/// A member with a Reconnect required Linear account, a shared row without a
/// value and an Infisical account without its secret.
async fn broken(linear: &FakeLinear, infisical: &FakeInfisical) -> Node {
    let a = node(linear, false).await;
    let id = connect(&a, linear).await;
    a.add_infisical(infisical).await;
    a.set(SecretScope::App, "LOST", "lost").await;
    a.set(SecretScope::App, "FROM_A", "a").await;
    a.client.fleet_join().await.unwrap();
    share_all(a.shared(), a.key()).await;
    accounts::require_reconnect(a.shared(), id);
    lose_row(&a, "LOST").await;
    let identity = a.client.infisical_accounts().await.unwrap()[0].id;
    let keyring = &a.shared().integrations.keyring;
    let secret = keys::infisical_client_secret(identity);
    keyring.delete(&secret).await.unwrap();
    a
}

#[tokio::test(flavor = "multi_thread")]
async fn what_one_member_cant_send_holds_nothing_else_up_for_a_third_machine() {
    for calls in [true, false] {
        let (linear, infisical) = (fake().await, infisical().await);
        let a = broken(&linear, &infisical).await;
        let (b, c) = (Node::start().await, Node::start().await);
        b.set(SecretScope::App, "FROM_B", "b").await;
        c.set(SecretScope::App, "FROM_C", "c").await;
        join(&a, &b, calls).await;
        join(&a, &c, calls).await;
        let callers = if calls { vec![&b, &c] } else { vec![&a] };
        rounds(&callers, 2).await;

        for node in [&a, &b, &c] {
            for (name, value) in [("FROM_A", "a"), ("FROM_B", "b"), ("FROM_C", "c")] {
                assert_eq!(node.value(None, name).await.as_deref(), Some(value));
            }
        }
        for node in [&b, &c] {
            assert_eq!(accounts::all(node.shared()), []);
            assert_eq!(node.client.infisical_accounts().await.unwrap(), []);
            assert_eq!(node.value(None, "LOST").await, None);
        }
        let sent = || [&a, &b, &c].map(|node| node.shared().fleet.values_sent());
        for node in [&a, &b, &c] {
            node.shared().fleet.gossip.clear();
        }
        let before = sent();
        rounds(&callers, 1).await;
        assert_eq!(sent(), before);
        for node in [&a, &b, &c] {
            assert_eq!(node.shared().fleet.gossip.pending_len(), 0);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_interrupted_first_receipt_recovers_through_an_exchange() {
    for b_calls in [true, false] {
        let linear = fake().await;
        let (a, b) = (node(&linear, false).await, node(&linear, false).await);
        let a_id = connect(&a, &linear).await;
        stop(&a);
        stop(&b);
        pair(&a, &b).await;
        let items = everything(&a).await;
        refuse(&b, "INSERT", "linear_accounts");
        let taken = apply(b.shared(), b.key(), items).await;
        assert_eq!(taken.left_out, [organization()]);
        allow(&b);
        let received = tokens::pair(&a.shared().integrations.keyring, a_id).await;
        let stray = LinearAccountId::from_uuid(uuid::Uuid::now_v7());
        let keyring = &b.shared().integrations.keyring;
        tokens::keep_pair(keyring, stray, &received.unwrap(), || Ok(()))
            .await
            .unwrap();

        let caller = if b_calls { &b } else { &a };
        let heard = gossip::ask_members(caller.shared()).await;

        assert_eq!(heard.about(&organization()).completed, 1);
        let b_id = accounts::all(b.shared())[0].id;
        assert_eq!(token(&a, a_id, true).await, token(&b, b_id, true).await);
        assert_eq!(stamp(&a, &organization()), stamp(&b, &organization()));
        assert_eq!(stamp(&a, &organization()).unwrap().revision, 1);
        assert!(tokens::access(b.shared(), b_id).await.is_ok());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_that_syncs_while_another_refreshes_is_never_asked_to_reconnect() {
    let (_linear, a, b, a_id, b_id) = world().await;
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reading = {
        let (shared, done) = (Arc::clone(b.shared()), Arc::clone(&done));
        let client = b.client.clone();
        tokio::spawn(async move {
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                client.refresh_trackers(true).await.unwrap();
                let used = tokens::access(&shared, b_id).await;
                assert_ne!(used.err(), Some(Problem::ReconnectRequired));
                assert!(!accounts::get(&shared, b_id).unwrap().reconnect);
            }
        })
    };
    for _ in 0..10 {
        expire(&a, a_id);
        tokens::access(a.shared(), a_id).await.unwrap();
        until("the new pair to reach the other member", || async {
            token(&a, a_id, true).await == token(&b, b_id, true).await
        })
        .await;
    }
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    reading.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn deleting_an_own_row_beside_a_shared_one_leaves_the_shared_one_everywhere() {
    let (a, b) = paired().await;
    let (first, _) = a.project(Some(ORIGIN)).await;
    let (theirs, _) = b.project(Some(ORIGIN)).await;
    a.set(SecretScope::Repository(first), "TOKEN", ROW_VALUE)
        .await;
    until("B has the shared row", || async {
        b.value(Some(theirs), "TOKEN").await.is_some()
    })
    .await;
    let (second, path) = a.project(None).await;
    let scope = SecretScope::Repository(second);
    a.set(scope, "TOKEN", "typed before the origin").await;
    git(&path, &["remote", "add", "origin", ORIGIN]);
    assert_eq!(
        a.rows(scope).await["TOKEN"].reach,
        SecretRowReach::OnlyHere {
            covers_shared: true
        }
    );

    a.client
        .delete_secret_row(scope, "TOKEN".into())
        .await
        .unwrap();
    quiet(&[&a, &b]).await;

    for (node, project) in [(&a, first), (&a, second), (&b, theirs)] {
        assert_eq!(
            node.value(Some(project), "TOKEN").await.as_deref(),
            Some(ROW_VALUE)
        );
    }
}

/// A member took the first version of a row and its answer was lost; the user
/// then types a new value on the Machine that offered it.
#[tokio::test(flavor = "multi_thread")]
async fn editing_an_offered_row_reaches_a_member_that_already_has_the_old_value() {
    let (a, b) = paired().await;
    stop(&a);
    stop(&b);
    let place = rows::Place::Own(SecretScope::App);
    let old = ensemblr_secrets::Secret::from("old".to_owned());
    let keyring = &a.shared().integrations.keyring;
    keyring
        .set_and_commit(&place.key("EDITED"), "Secret", &old, || {
            let mut store = a.shared().state.store();
            store
                .local(|sql| rows::upsert(sql, &place, "EDITED", 3, "before", false))
                .map_err(|_| Failure::Internal)
        })
        .await
        .unwrap();
    apply(b.shared(), b.key(), everything(&a).await).await;
    share_all(b.shared(), b.key()).await;
    assert_eq!(stamp(&b, &app_row("EDITED")).unwrap().revision, 1);
    assert_eq!(
        a.rows(SecretScope::App).await["EDITED"].reach,
        SecretRowReach::Shared
    );

    a.set(SecretScope::App, "EDITED", "new").await;
    gossip::ask_members(a.shared()).await;

    for node in [&a, &b] {
        assert_eq!(node.value(None, "EDITED").await.as_deref(), Some("new"));
        assert_eq!(
            node.rows(SecretScope::App).await["EDITED"].reach,
            SecretRowReach::Shared
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_joining_machines_working_account_repairs_the_fleets() {
    for calls in [true, false] {
        let linear = fake().await;
        let (a, c) = (node(&linear, false).await, node(&linear, false).await);
        let a_id = connect(&a, &linear).await;
        a.client.fleet_join().await.unwrap();
        share_all(a.shared(), a.key()).await;
        accounts::require_reconnect(a.shared(), a_id);
        let c_id = connect(&c, &linear).await;

        join(&a, &c, calls).await;

        rounds(&[if calls { &c } else { &a }], 2).await;

        assert!(!accounts::get(a.shared(), a_id).unwrap().reconnect);
        assert_eq!(stamp(&a, &organization()), stamp(&c, &organization()));
        assert_eq!(stamp(&a, &organization()).unwrap().revision, 1);
        assert_eq!(token(&a, a_id, true).await, token(&c, c_id, true).await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn connecting_on_a_machine_that_never_got_a_refused_account_repairs_the_fleet() {
    for calls in [true, false] {
        let linear = fake().await;
        let (a, c) = (node(&linear, false).await, node(&linear, false).await);
        let a_id = connect(&a, &linear).await;
        a.client.fleet_join().await.unwrap();
        share_all(a.shared(), a.key()).await;
        expire(&a, a_id);
        tokens::access(a.shared(), a_id).await.unwrap();
        accounts::require_reconnect(a.shared(), a_id);
        join(&a, &c, calls).await;
        let callers = [if calls { &c } else { &a }];
        rounds(&callers, 1).await;
        assert_eq!(accounts::all(c.shared()), []);

        let c_id = connect(&c, &linear).await;
        rounds(&callers, 2).await;

        assert!(!accounts::get(a.shared(), a_id).unwrap().reconnect);
        assert_eq!(stamp(&a, &organization()), stamp(&c, &organization()));
        assert_eq!(stamp(&a, &organization()).unwrap().revision, 1);
        assert_eq!(token(&a, a_id, true).await, token(&c, c_id, true).await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn members_holding_one_refused_pair_dont_raise_each_others_revision() {
    let (_linear, a, b, a_id, b_id) = world().await;
    let before = stamp(&a, &organization());

    accounts::require_reconnect(a.shared(), a_id);
    rounds(&[&a, &b], 2).await;
    accounts::require_reconnect(b.shared(), b_id);
    rounds(&[&a, &b], 2).await;

    for (node, id) in [(&a, a_id), (&b, b_id)] {
        assert_eq!(stamp(node, &organization()), before);
        assert!(accounts::get(node.shared(), id).unwrap().reconnect);
        assert_eq!(node.shared().fleet.gossip.pending_len(), 0);
    }
}

/// A repair isn't an act of the user, so it never outranks the disconnect of
/// the refused account that it hadn't heard yet.
#[tokio::test(flavor = "multi_thread")]
async fn a_repair_never_undoes_a_disconnect_it_has_not_heard() {
    let linear = fake().await;
    let mut nodes = Vec::new();
    for _ in 0..3 {
        let node = node(&linear, false).await;
        node.client.fleet_join().await.unwrap();
        stop(&node);
        nodes.push(node);
    }
    let [a, b, c] = &nodes[..] else {
        unreachable!("three nodes were started")
    };
    let a_id = connect(a, &linear).await;
    share_all(a.shared(), a.key()).await;
    let first = stamp(a, &organization()).unwrap();
    restamp(
        a,
        a_id,
        Stamp {
            revision: 2,
            ..first
        },
    );
    connect(b, &linear).await;
    share_all(b.shared(), b.key()).await;
    apply(c.shared(), c.key(), everything(a).await).await;
    let c_id = accounts::all(c.shared())[0].id;
    c.client.linear_sign_out(c_id).await.unwrap();
    accounts::require_reconnect(a.shared(), a_id);

    apply(a.shared(), a.key(), everything(b).await).await;
    assert!(!accounts::get(a.shared(), a_id).unwrap().reconnect);
    apply(c.shared(), c.key(), everything(a).await).await;
    apply(a.shared(), a.key(), everything(c).await).await;

    for node in [a, c] {
        assert_eq!(accounts::all(node.shared()), []);
    }
}

/// What a case of [`meeting_a_received_account_in_every_state`] holds or
/// receives.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    /// A working account with the pair held here.
    Same,
    /// A working account with another pair.
    Other,
    /// A Reconnect required account.
    Refused,
    /// A tombstone.
    Gone,
}

/// Stores `stamp` as `node`'s stamp of its Linear account `id`.
fn restamp(node: &Node, id: LinearAccountId, stamp: Stamp) {
    super::super::commit(node.shared(), |sql| {
        super::super::put(sql, &organization(), &stamp, Some(&id.to_string()))
    })
    .unwrap();
}

/// The account held at revision 2 meets one received below, at and above it.
#[tokio::test]
async fn meeting_a_received_account_in_every_state() {
    let linear = fake().await;
    let a = node(&linear, false).await;
    let id = connect(&a, &linear).await;
    a.client.fleet_join().await.unwrap();
    share_all(a.shared(), a.key()).await;
    stop(&a);
    let item = everything(&a).await.remove(0);
    let at = |revision, deleted| Stamp {
        revision,
        deleted,
        ..item.stamp
    };
    let mut other = item.value.clone();
    if let Some(ItemValue::Linear { refresh_token, .. }) = &mut other {
        *refresh_token = SecretValue::new("another-refresh-token".into());
    }

    for ours in [Side::Same, Side::Refused, Side::Gone] {
        if ours == Side::Refused {
            accounts::require_reconnect(a.shared(), id);
        }
        for theirs in [Side::Same, Side::Other, Side::Gone] {
            for revision in u64::from(theirs == Side::Gone)..=3 {
                restamp(&a, id, at(2, ours == Side::Gone));
                let received = FleetItem {
                    stamp: at(revision, theirs == Side::Gone),
                    value: match theirs {
                        Side::Other => other.clone(),
                        Side::Gone => None,
                        _ => item.value.clone(),
                    },
                    ..item.clone()
                };
                let met = super::super::take::meet(a.shared(), a.key(), &received).await;
                let taken = match met.unwrap() {
                    super::super::take::Met::Taken(stamp) => Some(stamp.revision),
                    super::super::take::Met::Kept(changed) => {
                        assert!(!changed);
                        None
                    }
                };
                let expected = match (ours, theirs, revision) {
                    (_, _, 3) => Some(3),
                    (Side::Refused, Side::Other, _) | (Side::Gone, Side::Same | Side::Other, 2) => {
                        Some(2)
                    }
                    _ => None,
                };
                assert_eq!(taken, expected, "{ours:?} meets {theirs:?} at {revision}");
            }
        }
    }

    let tombstone = FleetItem {
        stamp: at(1, true),
        value: None,
        ..item.clone()
    };
    let same = FleetItem {
        stamp: at(1, false),
        ..item.clone()
    };
    restamp(&a, id, at(0, false));
    let met = super::super::take::meet(a.shared(), a.key(), &same).await;
    assert!(matches!(
        met.unwrap(),
        super::super::take::Met::Taken(stamp) if stamp == same.stamp
    ));
    restamp(&a, id, at(0, false));
    let met = super::super::take::meet(a.shared(), a.key(), &tombstone).await;
    assert!(matches!(met.unwrap(), super::super::take::Met::Kept(true)));
    assert_eq!(stamp(&a, &organization()), Some(at(2, false)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_account_whose_sync_is_running_holds_nothing_else_up() {
    let (linear, kaneo) = (fake().await, kaneo().await);
    let (a, b) = (node(&linear, false).await, node(&linear, false).await);
    connect(&a, &linear).await;
    pair(&a, &b).await;
    quiet(&[&a, &b]).await;
    stop(&a);
    stop(&b);
    let web = &kaneo.endpoints.web;
    let key = || SecretValue::new(KANEO_KEY.into());
    a.client
        .kaneo_connect(web.clone(), None, key())
        .await
        .unwrap();
    gossip::ask_members(a.shared()).await;
    let b_id = crate::integrations::kaneo::accounts::all(b.shared())[0].id;
    let account = held(a.shared(), a.key())
        .unwrap()
        .into_keys()
        .find(|item| matches!(item, ItemKey::Kaneo { .. }))
        .unwrap();
    let syncing = crate::integrations::kaneo::sync::lane(b.shared(), b_id)
        .lock_owned()
        .await;
    a.client
        .kaneo_connect(web.clone(), None, key())
        .await
        .unwrap();
    a.set(SecretScope::App, "BESIDE", "it").await;
    connect(&a, &linear).await;

    let asked = gossip::ask_members(b.shared());
    let heard = tokio::time::timeout(PATIENCE, asked).await.unwrap();

    assert_eq!(heard.about(&account).completed, 0);
    assert_eq!(heard.about(&app_row("BESIDE")).completed, 1);
    assert_eq!(heard.about(&organization()).completed, 1);
    assert_eq!(b.value(None, "BESIDE").await.as_deref(), Some("it"));
    assert_eq!(stamp(&b, &organization()), stamp(&a, &organization()));
    assert_ne!(stamp(&b, &account), stamp(&a, &account));
    drop(syncing);
    until("the deferred Kaneo account is applied", || async {
        stamp(&b, &account) == stamp(&a, &account)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_without_a_value_gets_it_back_from_another() {
    let (a, b, _infisical) = sharing().await;
    stop(&a);
    stop(&b);
    lose_row(&a, "SHARED").await;
    let identity = a.client.infisical_accounts().await.unwrap()[0].id;
    let keyring = &a.shared().integrations.keyring;
    let secret = keys::infisical_client_secret(identity);
    keyring.delete(&secret).await.unwrap();

    gossip::ask_members(a.shared()).await;

    assert_eq!(a.value(None, "SHARED").await.as_deref(), Some(ROW_VALUE));
    assert_eq!(a.client_secret().await.as_deref(), Some(CLIENT_SECRET));
}

/// The Fleet's value may still be on a member that is away, so a joining
/// Machine keeps its own row to itself until it hears it.
#[tokio::test(flavor = "multi_thread")]
async fn a_joining_machines_row_isnt_shared_over_one_whose_value_is_missing() {
    for calls in [true, false] {
        let (a, c) = (Node::start().await, Node::start().await);
        a.set(SecretScope::App, "LOST", "the Fleet's").await;
        a.client.fleet_join().await.unwrap();
        share_all(a.shared(), a.key()).await;
        lose_row(&a, "LOST").await;
        c.set(SecretScope::App, "LOST", "typed here").await;
        join(&a, &c, calls).await;
        let callers = [if calls { &c } else { &a }];

        rounds(&callers, 2).await;
        assert_eq!(stamp(&c, &app_row("LOST")), None);
        assert_eq!(a.value(None, "LOST").await, None);

        a.set(SecretScope::App, "LOST", "set again").await;
        rounds(&callers, 2).await;
        assert_eq!(a.value(None, "LOST").await.as_deref(), Some("set again"));
        assert_eq!(c.value(None, "LOST").await.as_deref(), Some("typed here"));
        assert_eq!(
            c.rows(SecretScope::App).await["LOST"].reach,
            SecretRowReach::OnlyHere {
                covers_shared: true
            }
        );
    }
}

/// B holds a newer Linear pair it can't read, and a Kaneo account it can't
/// either: only the first says anything about A's Linear account.
#[tokio::test(flavor = "multi_thread")]
async fn a_member_that_cant_read_its_newer_pair_keeps_only_that_account_waiting() {
    let (linear, a, b, a_id, b_id) = world().await;
    expire(&b, b_id);
    let unreachable = a.shared().fleet.list();
    lock(&b.shared().fleet.list).members.remove(&a.key());
    tokens::access(b.shared(), b_id).await.unwrap();
    *lock(&b.shared().fleet.list) = unreachable;
    batch(&b, "UPDATE linear_accounts SET client_id = NULL");
    refuse(&b, "UPDATE", "linear_accounts");
    linear.fail("org", ensemblr_linear::fake::Failure::Auth);
    b.set(SecretScope::App, "BESIDE", "it").await;
    expire(&a, a_id);

    assert_eq!(
        tokens::access(a.shared(), a_id).await,
        Err(Problem::WaitingForFleet)
    );
    let heard = gossip::ask_members(a.shared()).await;
    assert_eq!(heard.about(&organization()).completed, 0);
    assert_eq!(heard.about(&app_row("BESIDE")).completed, 1);
    assert_eq!(a.value(None, "BESIDE").await.as_deref(), Some("it"));
    tokens::settle_waiting(a.shared(), &heard).await;
    assert!(accounts::get(a.shared(), a_id).unwrap().waiting);

    allow(&b);
    gossip::ask_members(a.shared()).await;
    assert!(!accounts::get(a.shared(), a_id).unwrap().waiting);
    assert_eq!(token(&a, a_id, true).await, token(&b, b_id, true).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_left_out_stays_unshared_until_it_was_heard() {
    let (a, b) = (Node::start().await, Node::start().await);
    a.set(SecretScope::App, "HELD", "typed here").await;
    a.set(SecretScope::App, "FREE", "typed here").await;
    stop(&a);
    stop(&b);
    pair(&a, &b).await;
    let theirs = Offer {
        left_out: vec![app_row("HELD")],
        ..Offer::default()
    };
    let answer = super::super::answer(a.shared(), a.key(), Some(b.key()), theirs, false)
        .await
        .unwrap();
    assert_eq!(answer.items.len(), 1);
    assert_eq!(stamp(&a, &app_row("HELD")), None);
    assert_eq!(stamp(&a, &app_row("FREE")).unwrap().revision, 1);

    let theirs = row_item("HELD", "the Fleet's", 5, b.key());
    apply(a.shared(), a.key(), vec![theirs]).await;
    assert_eq!(a.value(None, "HELD").await.as_deref(), Some("typed here"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_beside_one_that_failed_is_still_passed_on() {
    let (a, b) = paired().await;
    stop(&a);
    stop(&b);
    let unusable = FleetItem {
        value: None,
        ..row_item("BAD", "", 1, b.key())
    };
    let good = row_item("GOOD", "good", 1, b.key());
    let taken = super::super::take_in(a.shared(), a.key(), Some(b.key()), vec![unusable, good])
        .await
        .unwrap();
    assert_eq!(taken.left_out, [app_row("BAD")]);
    assert_eq!(a.value(None, "GOOD").await.as_deref(), Some("good"));
    assert_eq!(a.shared().fleet.gossip.pending_len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_member_removed_during_an_exchange_gets_no_value() {
    let (a, b) = paired().await;
    stop(&a);
    stop(&b);
    a.set(SecretScope::App, "SECRET", ROW_VALUE).await;
    lock(&a.shared().fleet.list).members.remove(&b.key());
    let wanted = [app_row("SECRET")];
    let given = super::super::give(a.shared(), a.key(), Some(b.key()), &wanted, false).await;
    assert!(given.is_err());
    let answered =
        super::super::answer(a.shared(), a.key(), Some(b.key()), Offer::default(), false).await;
    assert!(answered.is_err());
}

/// A move left its old value behind, and then another member's row won.
#[tokio::test(flavor = "multi_thread")]
async fn a_losing_row_keeps_the_record_of_the_old_value_still_to_delete() {
    let (a, b) = paired().await;
    stop(&a);
    stop(&b);
    let (project, _) = a.project(Some(ORIGIN)).await;
    let scope = SecretScope::Repository(project);
    a.set(scope, "MOVED", "typed here").await;
    let shared_place = rows::Place::of_scope(a.shared(), scope).unwrap();
    let key = shared_place.item("MOVED").unwrap();
    let source = keys::secret_row(scope, "MOVED");
    a.shared()
        .state
        .store()
        .local(|sql| super::super::record_source(sql, &key, &source))
        .unwrap();
    let keyring = &a.shared().integrations.keyring;
    let value = ensemblr_secrets::Secret::from("typed here".to_owned());
    keyring.set(&source, "Secret", &value).await.unwrap();
    a.client.remove_project(project).await.unwrap();

    let winner = FleetItem {
        key: key.clone(),
        stamp: Stamp {
            fresh: 1,
            ..row_item("MOVED", "", 1, b.key()).stamp
        },
        ..row_item("MOVED", "theirs", 1, b.key())
    };
    apply(a.shared(), a.key(), vec![winner]).await;
    let taken = keyring.get(&shared_place.key("MOVED")).await.unwrap();
    assert_eq!(taken.unwrap().as_str(), Some("theirs"));
    leftovers(a.shared()).await;

    assert!(keyring.get(&source).await.unwrap().is_none());
}

/// A Kaneo account that is Reconnect required isn't offered either.
#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_account_that_no_longer_works_is_not_offered() {
    let fake = kaneo().await;
    let (a, b) = paired().await;
    let connect = |node: &Node| {
        let key = SecretValue::new(KANEO_KEY.into());
        let client = node.client.clone();
        let web = fake.endpoints.web.clone();
        async move { client.kaneo_connect(web, None, key).await.unwrap() }
    };
    stop(&a);
    stop(&b);
    let account = connect(&a).await;
    let info = ensemblr_protocol::KaneoAccountInfo {
        state: KaneoAccountState::ReconnectRequired,
        ..account
    };
    let text = serde_json::to_string(&info).unwrap();
    a.shared()
        .state
        .store()
        .local(|sql| {
            sql.execute("UPDATE kaneo_accounts SET info = ?1", [&text])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(everything(&a).await, []);
}
