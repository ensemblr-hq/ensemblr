//! Bounded, keyring-independent exchange of memories between current members.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::fleet::{FleetMember, MachineKey};
use ensemblr_core::memory::{MemoryId, MemoryRow};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::{
    ClientFrame, Failure, FleetRequest, FleetResponse, Outcome, Request, RequestId, Response,
    ServerFrame,
};
use tokio::time::timeout;

use super::{gossip, requests};
use crate::memory as store;
use crate::shared::Shared;

/// The maximum number of marks in a page.
const PAGE: usize = 5_000;
/// The maximum number of ids or rows in a batch.
const ROWS: usize = 500;
/// The maximum combined name, description and body bytes per batch.
const TEXT: usize = 1 << 20;
/// The maximum number of network batches per pass.
const BATCHES: u64 = 64;
/// The time allowed to send and receive one batch.
const WAIT: Duration = Duration::from_secs(30);

/// Checks that `peer` and this Machine are current members of `shared`.
/// # Errors
/// Returns `NotJoined` if either membership is gone.
fn members(shared: &Shared, peer: MachineKey) -> Result<(), Failure> {
    let secret = shared.fleet.secret().ok_or_else(requests::not_joined)?;
    let list = shared.fleet.list();
    if peer == secret.public()
        || !list.members.contains_key(&secret.public())
        || !list.members.contains_key(&peer)
    {
        return Err(requests::not_joined());
    }
    Ok(())
}

/// Counts the text in `rows`, including their names and descriptions.
fn bytes(rows: &[MemoryRow]) -> usize {
    rows.iter()
        .filter_map(|row| row.memory.as_ref())
        .map(|memory| {
            memory.draft.name.len() + memory.draft.description.len() + memory.draft.text.len()
        })
        .sum()
}

/// Logs a store failure without any memory content and returns an internal refusal.
fn failed(error: impl std::fmt::Display) -> Failure {
    tracing::warn!(%error, "couldn't exchange memories");
    Failure::Internal
}

/// Answers an authenticated `peer`'s memory `request` on `shared`.
/// # Errors
/// Refuses removed members, oversized batches, unsupported requests and store failures.
pub(super) async fn answer(
    shared: &Arc<Shared>,
    peer: MachineKey,
    request: FleetRequest,
) -> Result<FleetResponse, Failure> {
    let _turn = shared.fleet.change.lock().await;
    members(shared, peer)?;
    match request {
        FleetRequest::MemoryMarks { after } => {
            let (marks, more) = store::marks(shared, after).map_err(failed)?;
            Ok(FleetResponse::MemoryMarks { marks, more })
        }
        FleetRequest::MemoryRows { want, give } => {
            if want.len() > ROWS || give.len() > ROWS || bytes(&give) > TEXT {
                return Err(Failure::Unsupported);
            }
            store::take_in(shared, give).map_err(failed)?;
            let rows = store::rows(shared, &want).map_err(failed)?;
            Ok(FleetResponse::MemoryRows { rows })
        }
        _ => Err(Failure::Unsupported),
    }
}

/// A sorted page and its stable cursor, retaining at most one page of marks.
#[derive(Default)]
struct Page {
    marks: VecDeque<(MemoryId, bool)>,
    after: Option<MemoryId>,
    ended: bool,
}

impl Page {
    /// Installs the next `marks` page and whether `more` follow it.
    /// # Errors
    /// Rejects oversized, unordered or nonadvancing pages.
    fn set(&mut self, marks: Vec<(MemoryId, bool)>, more: bool) -> Result<(), String> {
        let mut previous = self.after;
        if marks.len() > PAGE || (more && marks.is_empty()) {
            return Err("invalid memory marks page".to_owned());
        }
        for (id, _) in &marks {
            if previous.is_some_and(|previous| *id <= previous) {
                return Err("unordered memory marks page".to_owned());
            }
            previous = Some(*id);
        }
        self.after = previous;
        self.ended = !more;
        self.marks = marks.into();
        Ok(())
    }
}

/// Dials `member` from `shared`, returning a connection only while both lists admit it.
/// # Errors
/// Returns transport failures or an unexpected list response.
async fn open(shared: &Arc<Shared>, member: &FleetMember) -> Result<Option<gossip::Met>, String> {
    if members(shared, member.key).is_err() {
        return Ok(None);
    }
    let Some(secret) = shared.fleet.secret() else {
        return Ok(None);
    };
    let (_, met) = gossip::meet(shared, &secret, member, shared.fleet.list()).await;
    let met = met.map_err(String::from)?;
    let FleetResponse::View(view) = &met.2 else {
        return Err("it answered the list with something else".to_owned());
    };
    if !view.list.members.contains_key(&secret.public())
        || !view.list.members.contains_key(&member.key)
    {
        return Ok(None);
    }
    Ok(Some(met))
}

/// Exchanges `shared`'s memories with `member`, committing each batch before continuing.
/// # Errors
/// Returns transport, membership, validation, store or batch-budget failures.
pub(super) async fn exchange(shared: &Arc<Shared>, member: &FleetMember) -> Result<(), String> {
    let Some(mut met) = open(shared, member).await? else {
        return Ok(());
    };
    let after = crate::state::lock(&shared.fleet.memory_progress)
        .get(&member.key)
        .copied();
    let mut ours = Page {
        after,
        ..Page::default()
    };
    let mut theirs = Page {
        after,
        ..Page::default()
    };
    let mut compared = after;
    let mut batches = 0;
    let mut want = Vec::new();
    let mut give = Vec::new();
    loop {
        if ours.marks.is_empty() && !ours.ended {
            let (marks, more) = store::marks(shared, ours.after).map_err(|e| e.to_string())?;
            ours.set(marks, more)?;
        }
        if theirs.marks.is_empty() && !theirs.ended {
            if !transfer(
                shared,
                member.key,
                &mut met,
                &mut batches,
                &mut want,
                &mut give,
            )
            .await?
            {
                return Ok(());
            }
            next_page(shared, member.key, &mut met, &mut batches, &mut theirs).await?;
        }
        let next = ours
            .marks
            .front()
            .map(|(id, _)| *id)
            .into_iter()
            .chain(theirs.marks.front().map(|(id, _)| *id))
            .min();
        if next.is_none() {
            break;
        }
        if let Some(dead) = compare(&mut ours, &mut theirs, &mut want, &mut give) {
            let _turn = shared.fleet.change.lock().await;
            members(shared, member.key).map_err(|e| e.to_string())?;
            store::take_in(shared, vec![dead]).map_err(|e| e.to_string())?;
        }
        compared = next.or(compared);
        if (want.len() == ROWS || give.len() == ROWS)
            && !transfer(
                shared,
                member.key,
                &mut met,
                &mut batches,
                &mut want,
                &mut give,
            )
            .await?
        {
            return Ok(());
        }
        if want.is_empty()
            && give.is_empty()
            && let Some(id) = compared
        {
            crate::state::lock(&shared.fleet.memory_progress).insert(member.key, id);
        }
    }
    transfer(
        shared,
        member.key,
        &mut met,
        &mut batches,
        &mut want,
        &mut give,
    )
    .await?;
    crate::state::lock(&shared.fleet.memory_progress).remove(&member.key);
    Ok(())
}

/// Loads the next remote `page` over `met` within `peer`'s remaining `batches` budget.
/// # Errors
/// Returns invalid-page, membership, transport or budget failures.
async fn next_page(
    shared: &Shared,
    peer: MachineKey,
    met: &mut gossip::Met,
    batches: &mut u64,
    page: &mut Page,
) -> Result<(), String> {
    let response = batch(
        shared,
        peer,
        met,
        batches,
        FleetRequest::MemoryMarks { after: page.after },
    )
    .await?;
    let FleetResponse::MemoryMarks { marks, more } = response else {
        return Err("it answered memory marks with something else".to_owned());
    };
    page.set(marks, more)
}

/// Consumes the smallest mark of `ours` and `theirs`, collecting wanted and offered ids.
/// Returns a remote tombstone that must be committed locally before advancing the cursor.
fn compare(
    ours: &mut Page,
    theirs: &mut Page,
    want: &mut Vec<MemoryId>,
    give: &mut Vec<MemoryId>,
) -> Option<MemoryRow> {
    let mut dead = None;
    match (ours.marks.front().copied(), theirs.marks.front().copied()) {
        (Some((id, _)), other) if other.is_none_or(|(other, _)| id < other) => {
            give.push(id);
            ours.marks.pop_front();
        }
        (our, Some((id, live))) if our.is_none_or(|(our, _)| id < our) => {
            if live {
                want.push(id);
            } else {
                dead = Some(MemoryRow { id, memory: None });
            }
            theirs.marks.pop_front();
        }
        (Some((id, alive)), Some((_, live))) => {
            if alive && !live {
                dead = Some(MemoryRow { id, memory: None });
            } else if !alive && live {
                give.push(id);
            }
            ours.marks.pop_front();
            theirs.marks.pop_front();
        }
        _ => {}
    }
    dead
}

/// Sends `request` on `met`, checking current `peer` membership and the pass's `batches` budget.
/// # Errors
/// Returns membership, transport, timeout, budget or peer failures.
async fn batch(
    shared: &Shared,
    peer: MachineKey,
    met: &mut gossip::Met,
    batches: &mut u64,
    request: FleetRequest,
) -> Result<FleetResponse, String> {
    members(shared, peer).map_err(|e| e.to_string())?;
    if *batches == BATCHES {
        return Err("memory pass reached its batch limit".to_owned());
    }
    *batches += 1;
    let id = RequestId(*batches + 1);
    let exchange = async {
        write_message(
            &mut met.1,
            &ClientFrame {
                id,
                request: Request::Fleet(request),
            },
        )
        .await
        .map_err(|e| e.to_string())?;
        loop {
            match read_message::<ServerFrame, _>(&mut met.0)
                .await
                .map_err(|e| e.to_string())?
            {
                Some(ServerFrame::Response {
                    id: answered,
                    outcome,
                }) if answered == id => {
                    members(shared, peer).map_err(|e| e.to_string())?;
                    return match outcome {
                        Outcome::Ok(Response::Fleet(response)) => Ok(response),
                        Outcome::Err(failure) => Err(failure.to_string()),
                        Outcome::Ok(_) => {
                            Err("it answered memories with something else".to_owned())
                        }
                    };
                }
                Some(_) => {}
                None => return Err("memory connection ended".to_owned()),
            }
        }
    };
    timeout(WAIT, exchange)
        .await
        .map_err(|_| "memory batch timed out".to_owned())?
}

/// Commits pending `want` and `give` rows on `met` before another page is read.
/// Returns false when `peer` returns none of the wanted ids or makes no progress.
/// # Errors
/// Returns membership, validation, transport or store failures.
async fn transfer(
    shared: &Arc<Shared>,
    peer: MachineKey,
    met: &mut gossip::Met,
    batches: &mut u64,
    want: &mut Vec<MemoryId>,
    give: &mut Vec<MemoryId>,
) -> Result<bool, String> {
    while !want.is_empty() || !give.is_empty() {
        let outgoing = store::rows(shared, give).map_err(|e| e.to_string())?;
        let sent: BTreeSet<_> = outgoing.iter().map(|row| row.id).collect();
        let response = batch(
            shared,
            peer,
            met,
            batches,
            FleetRequest::MemoryRows {
                want: want.clone(),
                give: outgoing,
            },
        )
        .await?;
        let FleetResponse::MemoryRows { rows } = response else {
            return Err("it answered memory rows with something else".to_owned());
        };
        if rows.len() > ROWS
            || bytes(&rows) > TEXT
            || rows.iter().any(|row| !want.contains(&row.id))
        {
            return Err("invalid memory rows batch".to_owned());
        }
        let received: BTreeSet<_> = rows.iter().map(|row| row.id).collect();
        {
            let _turn = shared.fleet.change.lock().await;
            members(shared, peer).map_err(|e| e.to_string())?;
            store::take_in(shared, rows).map_err(|e| e.to_string())?;
        }
        if !want.is_empty() && received.is_empty() {
            return Ok(false);
        }
        want.retain(|id| !received.contains(id));
        if sent.is_empty() {
            give.clear();
        } else {
            give.retain(|id| !sent.contains(id));
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fleet::tests::{Node, node_with, pair, quiet};
    use ensemblr_core::memory::{MemoryDraft, MemoryKind, MemoryPlace, SavedBy};

    /// Saves synthetic `text` on `node` in `place`, optionally replacing `old`.
    fn save(node: &Node, place: MemoryPlace, text: &str, old: Option<MemoryId>) -> MemoryId {
        store::save(
            node.shared(),
            place,
            MemoryDraft {
                name: "example".to_owned(),
                kind: MemoryKind::Reference,
                description: "Synthetic test memory".to_owned(),
                text: text.to_owned(),
            },
            &store::Replaces::User(old),
            SavedBy::Imported,
        )
        .unwrap()
        .id
    }

    /// Stops `node`'s automatic gossip so tests control the order of exchanges.
    fn hush(node: &Node) {
        crate::state::lock(&node.shared().fleet.tasks)[0].abort();
    }

    /// Exchanges with `b` using only `a`'s outbound connection.
    async fn pass(a: &Node, b: &Node) {
        let key = b.shared().fleet.secret().unwrap().public();
        let member = a.shared().fleet.list().members[&key].clone();
        exchange(a.shared(), &member).await.unwrap();
    }

    /// Every shared mark held by `node`, including permanent tombstones.
    fn marks(node: &Node) -> Vec<(MemoryId, bool)> {
        store::marks(node.shared(), None).unwrap().0
    }

    /// Three daemons converge through different meeting orders, concurrent edits and a late join.
    #[tokio::test(flavor = "multi_thread")]
    async fn convergence_edits_deletes_and_late_joiner() {
        let a = node_with(|_| {}).await;
        let b = node_with(|_| {}).await;
        let c = node_with(|_| {}).await;
        let original = save(&a, MemoryPlace::All, "first", None);
        let deleted = save(&a, MemoryPlace::All, "delete against edit", None);
        pair(&a, &b).await;
        quiet(&[&a.daemon, &b.daemon]).await;
        let left = save(&a, MemoryPlace::All, "left edit", Some(original));
        let right = save(&b, MemoryPlace::All, "right edit", Some(original));
        let edited = save(
            &a,
            MemoryPlace::All,
            "edited while deleted elsewhere",
            Some(deleted),
        );
        store::delete(b.shared(), deleted, None).unwrap();
        pair(&b, &c).await;
        for (from, to) in [(&c, &b), (&b, &a), (&a, &c), (&c, &a), (&b, &c)] {
            pass(from, to).await;
        }
        quiet(&[&a.daemon, &b.daemon, &c.daemon]).await;
        let mut expected = vec![
            (original, false),
            (deleted, false),
            (left, true),
            (right, true),
            (edited, true),
        ];
        expected.sort();
        for node in [&a, &b, &c] {
            assert_eq!(marks(node), expected);
        }
        a.daemon.shutdown().await;
        b.daemon.shutdown().await;
        c.daemon.shutdown().await;
    }

    /// Memory passes run after a failed keyring exchange, never during a Linear refresh.
    #[tokio::test(flavor = "multi_thread")]
    async fn locked_keyring_and_list_only_pass() {
        let a = node_with(|_| {}).await;
        let b = node_with(|_| {}).await;
        pair(&a, &b).await;
        quiet(&[&a.daemon, &b.daemon]).await;
        hush(&a);
        hush(&b);
        let keyring = a.shared().integrations.keyring.clone();
        let (held, _script) = keyring.lock_for_tests();
        let id = save(&a, MemoryPlace::All, "outbound", None);
        let other = save(&b, MemoryPlace::All, "inbound", None);
        gossip::ask_members(a.shared()).await;
        gossip::pass_on(a.shared(), false).await;
        assert!(!marks(&a).contains(&(other, true)));
        crate::fleet::tell_members(a.shared());
        gossip::pass_on(a.shared(), true).await;
        assert!(marks(&a).contains(&(other, true)));
        assert!(marks(&b).contains(&(id, true)));
        keyring.replace_for_tests(held);
        a.daemon.shutdown().await;
        b.daemon.shutdown().await;
    }

    /// The local socket and removed peers cannot read or write memories; Projects stay local.
    #[tokio::test(flavor = "multi_thread")]
    async fn membership_local_socket_and_project_isolation() {
        let a = node_with(|_| {}).await;
        let b = node_with(|_| {}).await;
        let project = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7());
        let id = save(&a, MemoryPlace::Project { project }, "local only", None);
        pair(&a, &b).await;
        pass(&a, &b).await;
        assert_eq!(marks(&b), Vec::new());
        assert_eq!(store::rows(b.shared(), &[id]).unwrap(), Vec::new());
        let request = FleetRequest::MemoryMarks { after: None };
        assert!(matches!(
            requests::handle(a.shared(), request.clone()).await,
            Err(Failure::Unsupported)
        ));
        let peer = b.shared().fleet.secret().unwrap().public();
        a.client.fleet_remove(peer).await.unwrap();
        assert!(answer(a.shared(), peer, request).await.is_err());
        assert!(
            answer(
                a.shared(),
                peer,
                FleetRequest::MemoryRows {
                    want: vec![id],
                    give: vec![MemoryRow { id, memory: None }],
                }
            )
            .await
            .is_err()
        );
        assert_eq!(store::read(a.shared(), None).unwrap().len(), 1);
        a.daemon.shutdown().await;
        b.daemon.shutdown().await;
    }

    /// A cut exchange keeps its first batch, resumes both ways and preserves the schema version.
    #[tokio::test(flavor = "multi_thread")]
    async fn batches_resume_and_unknown_tombstones() {
        let a = node_with(|_| {}).await;
        let b = node_with(|_| {}).await;
        pair(&a, &b).await;
        quiet(&[&a.daemon, &b.daemon]).await;
        hush(&a);
        hush(&b);
        let version: i64 = a
            .shared()
            .state
            .store()
            .read(|sql| Ok(sql.pragma_query_value(None, "user_version", |row| row.get(0))?))
            .unwrap();
        let mut ids = Vec::new();
        for _ in 0..140 {
            ids.push(save(&a, MemoryPlace::All, &"x".repeat(16_384), None));
        }
        let dead = save(&a, MemoryPlace::All, "never sent alive", None);
        store::delete(a.shared(), dead, None).unwrap();
        let peer = b.shared().fleet.secret().unwrap().public();
        let member = a.shared().fleet.list().members[&peer].clone();
        let secret = a.shared().fleet.secret().unwrap();
        let (_, met) = gossip::meet(a.shared(), &secret, &member, a.shared().fleet.list()).await;
        let mut met = met.unwrap_or_else(|_| panic!("dial failed"));
        let first = store::rows(a.shared(), &ids).unwrap();
        assert!(first.len() < ids.len());
        let mut batches = 0;
        batch(
            a.shared(),
            peer,
            &mut met,
            &mut batches,
            FleetRequest::MemoryRows {
                want: Vec::new(),
                give: first,
            },
        )
        .await
        .unwrap();
        drop(met);
        assert_ne!(marks(&b), Vec::new());
        let from_b = save(&b, MemoryPlace::All, "return direction", None);
        super::super::listen::stop(&b.shared().fleet, true).await;
        let address = std::net::SocketAddr::new(member.addresses[0], member.port);
        assert!(tokio::net::TcpStream::connect(address).await.is_err());
        pass(&b, &a).await;
        assert_eq!(marks(&a), marks(&b));
        assert!(marks(&b).contains(&(dead, false)));
        assert!(marks(&a).contains(&(from_b, true)));
        let after: i64 = a
            .shared()
            .state
            .store()
            .read(|sql| Ok(sql.pragma_query_value(None, "user_version", |row| row.get(0))?))
            .unwrap();
        assert_eq!(after, version);
        a.daemon.shutdown().await;
        b.daemon.shutdown().await;
    }

    /// Marks cross page boundaries; invalid batches, exhausted passes and empty answers stop.
    #[tokio::test(flavor = "multi_thread")]
    async fn pages_bounds_and_no_progress() {
        let a = node_with(|_| {}).await;
        let b = node_with(|_| {}).await;
        pair(&a, &b).await;
        quiet(&[&a.daemon, &b.daemon]).await;
        hush(&a);
        hush(&b);
        let rows: Vec<_> = (0..5_005)
            .map(|_| MemoryRow {
                id: MemoryId::from_uuid(uuid::Uuid::now_v7()),
                memory: None,
            })
            .collect();
        store::take_in(a.shared(), rows).unwrap();
        pass(&a, &b).await;
        let (first, more) = store::marks(b.shared(), None).unwrap();
        assert_eq!(first.len(), 5_000);
        assert!(more);
        let (last, more) = store::marks(b.shared(), Some(first.last().unwrap().0)).unwrap();
        assert_eq!(last.len(), 5);
        assert!(!more);
        let peer = b.shared().fleet.secret().unwrap().public();
        assert!(
            answer(
                a.shared(),
                peer,
                FleetRequest::MemoryRows {
                    want: vec![MemoryId::from_uuid(uuid::Uuid::now_v7()); 501],
                    give: Vec::new(),
                }
            )
            .await
            .is_err()
        );
        let secret = a.shared().fleet.secret().unwrap();
        let member = a.shared().fleet.list().members[&peer].clone();
        let (_, met) = gossip::meet(a.shared(), &secret, &member, a.shared().fleet.list()).await;
        let mut met = met.unwrap_or_else(|_| panic!("dial failed"));
        let mut batches = 0;
        assert!(
            !transfer(
                a.shared(),
                peer,
                &mut met,
                &mut batches,
                &mut vec![MemoryId::from_uuid(uuid::Uuid::now_v7())],
                &mut Vec::new()
            )
            .await
            .unwrap()
        );
        assert_eq!(batches, 1);
        batches = 64;
        assert!(
            batch(
                a.shared(),
                peer,
                &mut met,
                &mut batches,
                FleetRequest::MemoryMarks { after: None }
            )
            .await
            .is_err()
        );
        assert_eq!(batches, 64);
        a.daemon.shutdown().await;
        b.daemon.shutdown().await;
    }

    /// A pass that exhausts 64 batches resumes beyond its committed prefix on retry.
    #[tokio::test(flavor = "multi_thread")]
    async fn batch_limit_resumes_on_the_next_pass() {
        let a = node_with(|_| {}).await;
        let b = node_with(|_| {}).await;
        pair(&a, &b).await;
        quiet(&[&a.daemon, &b.daemon]).await;
        hush(&a);
        hush(&b);
        store::take_in(
            a.shared(),
            (0..32_005)
                .map(|_| MemoryRow {
                    id: MemoryId::from_uuid(uuid::Uuid::now_v7()),
                    memory: None,
                })
                .collect(),
        )
        .unwrap();
        let peer = b.shared().fleet.secret().unwrap().public();
        let member = a.shared().fleet.list().members[&peer].clone();
        assert_eq!(
            exchange(a.shared(), &member).await.unwrap_err(),
            "memory pass reached its batch limit"
        );
        pass(&a, &b).await;
        let mut after = None;
        let mut count = 0;
        loop {
            let (page, more) = store::marks(b.shared(), after).unwrap();
            count += page.len();
            after = page.last().map(|(id, _)| *id);
            if !more {
                break;
            }
        }
        assert_eq!(count, 32_005);
        a.daemon.shutdown().await;
        b.daemon.shutdown().await;
    }
}
