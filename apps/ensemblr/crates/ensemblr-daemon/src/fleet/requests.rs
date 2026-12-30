//! One function for each `FleetRequest`: view, join, merge, remove, set
//! listen, set hostnames (ADR 0195), and what each leaves behind.
//!
//! Every change goes through [`commit`], under the Fleet's change lock: the
//! list is stored first and installed second, the connections it no longer
//! admits end, and the members are told. A Machine whose own key the list
//! has removed leaves the Fleet instead (ADR 0195): it deletes its key,
//! clears its list and stops listening.

use std::sync::Arc;

use ensemblr_core::fleet::automations;
use ensemblr_core::fleet::{FleetList, FleetMember, ListenSetting, MachineKey, check_hostname};
use ensemblr_protocol::{
    Failure, FleetFailure, FleetItem, FleetRequest, FleetResponse, FleetView, Response,
};

use super::{accept, gossip, items, key, listen, runner, store};
use crate::shared::Shared;
use crate::state::lock;

/// The refusal of what only a member of a Fleet can do.
pub(super) fn not_joined() -> Failure {
    Failure::Fleet(FleetFailure::NotJoined)
}

fn store_failed(error: &impl std::fmt::Display) -> Failure {
    tracing::error!(%error, "couldn't write the Fleet's list");
    Failure::Internal
}

/// The answer to one `request` about the Fleet, made on a task of `shared`'s
/// so that shutdown ends it.
///
/// # Errors
///
/// The request's refusal, or `internal` when its task stopped.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: FleetRequest,
) -> Result<Response, Failure> {
    let shared = Arc::clone(shared);
    shared
        .tasks
        .clone()
        .spawn(async move { answer(&shared, request).await })
        .await
        .map_err(|error| {
            tracing::error!(%error, "a Fleet request stopped");
            Failure::Internal
        })?
        .unwrap_or(Err(Failure::Internal))
}

/// Returns the response to `request` against `shared`.
/// # Errors
/// Returns membership, keyring, incomplete-exchange or storage failures.
async fn answer(shared: &Arc<Shared>, request: FleetRequest) -> Result<Response, Failure> {
    let answer = match request {
        FleetRequest::View => FleetResponse::View(view(shared).await),
        FleetRequest::Join => FleetResponse::Joined(join(shared).await?),
        FleetRequest::Merge { list } => FleetResponse::View(merge(shared, &list).await?),
        FleetRequest::Remove { key } => FleetResponse::View(remove(shared, key).await?),
        FleetRequest::SetListen { setting } => {
            FleetResponse::View(set_listen(shared, setting).await?)
        }
        FleetRequest::SetHostnames { hostnames } => {
            FleetResponse::View(set_hostnames(shared, hostnames).await?)
        }
        FleetRequest::Exchange { .. }
        | FleetRequest::Give { .. }
        | FleetRequest::MemoryMarks { .. }
        | FleetRequest::MemoryRows { .. } => {
            return Err(Failure::Unsupported);
        }
    };
    Ok(Response::Fleet(answer))
}

/// This Machine's key, for an exchange.
///
/// # Errors
///
/// `NotJoined` outside a Fleet, and `Keyring` when the keyring doesn't answer:
/// an exchange never opens or unlocks it.
async fn exchanging(shared: &Shared) -> Result<MachineKey, Failure> {
    let me = items::me(shared).ok_or_else(not_joined)?;
    if !shared.integrations.keyring.unlocked().await {
        return Err(Failure::Fleet(FleetFailure::Keyring {
            reason: "it doesn't answer".to_owned(),
        }));
    }
    Ok(me)
}

/// Takes `sender`'s `items` into `shared`, which ends the exchange.
///
/// # Errors
///
/// As [`exchanging`], and `NotJoined` once either was removed.
async fn give(
    shared: &Arc<Shared>,
    sender: MachineKey,
    items: Vec<FleetItem>,
) -> Result<(), Failure> {
    let me = exchanging(shared).await?;
    items::take_in(shared, me, Some(sender), items)
        .await
        .map_err(|_| not_joined())?;
    items::completed(shared);
    Ok(())
}

/// What this Environment knows of its Fleet now.
fn snapshot(shared: &Shared) -> FleetView {
    let fleet = &shared.fleet;
    let list = fleet.list();
    let me = fleet
        .secret()
        .and_then(|secret| list.members.get(&secret.public()).cloned());
    let (listening, listen_problem) = {
        let held = lock(&fleet.listeners);
        (held.bound.clone(), held.problem.clone())
    };
    FleetView {
        me,
        list,
        listening,
        setting: fleet.setting(),
        listen_problem,
    }
}

/// `View`: its own entry is read again first, so the addresses are current.
async fn view(shared: &Arc<Shared>) -> FleetView {
    refresh(shared).await;
    snapshot(shared)
}

/// Reads this Machine's own addresses again and passes a change on.
pub(super) async fn refresh(shared: &Arc<Shared>) {
    let fleet = &shared.fleet;
    let _turn = fleet.change.lock().await;
    if fleet.secret().is_some()
        && let Err(failure) = commit(shared, fleet.list()).await
    {
        tracing::warn!(%failure, "couldn't update this Machine's entry in the Fleet");
    }
}

/// `Join`: makes the key if there is none, adds this Machine's entry and
/// starts listening → its entry. One that hasn't finished leaving another
/// Fleet finishes first.
async fn join(shared: &Arc<Shared>) -> Result<FleetMember, Failure> {
    let fleet = &shared.fleet;
    let _turn = fleet.change.lock().await;
    if is_leaving(shared) {
        leave(shared).await;
        if is_leaving(shared) {
            return Err(Failure::Internal);
        }
    }
    if fleet.secret().is_none() {
        fleet.runner.membership_changed();
        let secret = if fleet.list().members.is_empty() {
            key::make(shared).await?
        } else {
            match key::load(shared).await? {
                Some(secret) => secret,
                None => key::make(shared).await?,
            }
        };
        *lock(&fleet.secret) = Some(Arc::new(secret));
        listen::rebind(shared).await;
    }
    commit(shared, fleet.list()).await?;
    let me = own_key(shared).ok_or_else(not_joined)?;
    crate::automation::pickup::takes::changed(shared);
    crate::integrations::feed::changed(shared);
    fleet.list().members.remove(&me).ok_or_else(not_joined)
}

/// Whether this Machine forgot its Fleet and hasn't cleared its list. A store
/// that can't say is logged and counts as no: nothing is deleted on a guess,
/// and its list still names this Machine among the removed.
fn is_leaving(shared: &Shared) -> bool {
    store::is_leaving(&shared.state).unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't tell whether this Machine was leaving its Fleet");
        false
    })
}

/// Loads the key of a Machine that joined before and listens again. One that
/// was removed while the daemon was down, or stopped while leaving, finishes
/// leaving. Call it holding the change lock. The port is refreshed and every
/// member hears the stored list, and so does a removed Machine that wasn't told
/// yet. With
/// its key it can settle a stop it owes, which an unchanged list wouldn't say.
async fn resume_held(shared: &Arc<Shared>) {
    let fleet = &shared.fleet;
    if is_leaving(shared) {
        leave(shared).await;
        return;
    }
    match key::load(shared).await {
        Ok(Some(secret)) if fleet.list().removed.contains_key(&secret.public()) => {
            match items::forget(shared, &fleet.list()).await {
                Ok(turn) => {
                    drop(turn);
                    leave(shared).await;
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't forget what the Fleet shared; trying again");
                }
            }
        }
        Ok(Some(secret)) => {
            let me = secret.public();
            *lock(&fleet.secret) = Some(Arc::new(secret));
            match store::repository_key_matches(&shared.state, me) {
                Ok(false) => {
                    let mut list = lock(&fleet.list);
                    list.repositories.clear();
                    list.takes.clear();
                }
                Ok(true) => {}
                Err(error) => {
                    tracing::warn!(%error, "could not validate the repository Fleet key");
                    return;
                }
            }
            listen::rebind(shared).await;
            if let Err(failure) = commit(shared, fleet.list()).await {
                tracing::warn!(%failure, "couldn't update this Machine's entry in the Fleet");
            }
            runner::changed(shared);
            let members = fleet.list().members.into_values();
            let removed = store::untold(&shared.state, now()).unwrap_or_else(|error| {
                tracing::warn!(%error, "couldn't read which removed Machines still have to be told");
                Vec::new()
            });
            fleet
                .gossip
                .changed(members.filter(|member| member.key != me).chain(removed));
        }
        Ok(None) => tracing::warn!(
            "this Machine's Fleet list has members but the keyring holds no key for it; join the Fleet again"
        ),
        Err(failure) => {
            tracing::warn!(%failure, "couldn't read this Machine's Fleet key; not listening");
        }
    }
}

/// At start: a Machine that joined listens again.
pub(super) async fn resume(shared: &Arc<Shared>) {
    let _turn = shared.fleet.change.lock().await;
    resume_held(shared).await;
}

/// Upkeep every 30 s: a key that didn't load is read again, a port that was
/// taken is bound again, and what leaving couldn't delete from the keyring is
/// tried again.
pub(super) async fn retry(shared: &Arc<Shared>) {
    let fleet = &shared.fleet;
    let _turn = fleet.change.lock().await;
    items::leftovers(shared).await;
    if fleet.secret().is_none() {
        let list = fleet.list();
        if !list.members.is_empty() || !list.removed.is_empty() {
            resume_held(shared).await;
        }
        return;
    }
    let problem = lock(&fleet.listeners).problem.is_some();
    if problem {
        listen::rebind(shared).await;
        if let Err(failure) = commit(shared, fleet.list()).await {
            tracing::warn!(%failure, "couldn't update this Machine's entry in the Fleet");
        }
    }
}

/// `Merge`: the two lists merged, stored if that changed this one, passed on
/// if it did → the result. This Machine's own entry is never taken from
/// another's list: it alone writes it.
pub(super) async fn merge(shared: &Arc<Shared>, theirs: &FleetList) -> Result<FleetView, Failure> {
    let _turn = shared.fleet.change.lock().await;
    merge_held(shared, theirs).await?;
    Ok(snapshot(shared))
}

/// [`merge`] for a caller that holds the change lock.
///
/// # Errors
///
/// `NotJoined` without a key, and the store's.
pub(super) async fn merge_held(shared: &Arc<Shared>, theirs: &FleetList) -> Result<(), Failure> {
    let me = own_key(shared).ok_or_else(not_joined)?;
    let ours = shared.fleet.list();
    let mut next = ensemblr_fleet::merge(&ours, theirs);
    if !next.removed.contains_key(&me)
        && let Some(mine) = ours.members.get(&me)
    {
        next.members.insert(me, mine.clone());
    }
    commit(shared, next).await
}

/// `Remove`: a tombstone for `key`; its live connections end and the list is
/// passed on, to the removed Machine too, so it leaves. Removing this Machine
/// is leaving, after the others were told.
async fn remove(shared: &Arc<Shared>, key: MachineKey) -> Result<FleetView, Failure> {
    let fleet = &shared.fleet;
    let _turn = fleet.change.lock().await;
    let me = own_key(shared).ok_or_else(not_joined)?;
    let ours = fleet.list();
    if !ours.members.contains_key(&key) && !ours.removed.contains_key(&key) {
        return Err(Failure::Fleet(FleetFailure::UnknownMember { key }));
    }
    let next = ensemblr_fleet::remove(&ours, key, me);
    if key == me {
        {
            let _items = items::forget(shared, &next)
                .await
                .map_err(|error| store_failed(&error))?;
            install(shared, &next, me)?;
        }
        gossip::pass_on(shared, false).await;
        leave(shared).await;
    } else {
        commit(shared, next).await?;
    }
    Ok(snapshot(shared))
}

/// `SetListen`: kept, and, for a Machine that joined, bound again.
async fn set_listen(shared: &Arc<Shared>, setting: ListenSetting) -> Result<FleetView, Failure> {
    let fleet = &shared.fleet;
    let _turn = fleet.change.lock().await;
    store::write_setting(&shared.state, &setting).map_err(|error| store_failed(&error))?;
    *lock(&fleet.setting) = setting;
    if fleet.secret().is_some() {
        listen::rebind(shared).await;
        commit(shared, fleet.list()).await?;
    }
    Ok(snapshot(shared))
}

/// `SetHostnames`: this Machine's own, checked, in its own entry.
async fn set_hostnames(shared: &Arc<Shared>, hostnames: Vec<String>) -> Result<FleetView, Failure> {
    let fleet = &shared.fleet;
    let _turn = fleet.change.lock().await;
    let me = own_key(shared).ok_or_else(not_joined)?;
    let mut chosen: Vec<String> = Vec::new();
    for host in hostnames {
        check_hostname(&host).map_err(|reason| {
            Failure::Fleet(FleetFailure::BadHostname {
                host: host.clone(),
                reason,
            })
        })?;
        if !chosen.contains(&host) {
            chosen.push(host);
        }
    }
    let mut next = fleet.list();
    reconcile(shared, &mut next, me);
    if let Some(entry) = next.members.get_mut(&me)
        && entry.hostnames != chosen
    {
        entry.hostnames = chosen;
        entry.revision += 1;
    }
    commit(shared, next).await?;
    Ok(snapshot(shared))
}

/// This Machine's key, when it has joined.
fn own_key(shared: &Shared) -> Option<MachineKey> {
    shared.fleet.secret().map(|secret| secret.public())
}

/// Makes `list`'s entry for this Machine say what is true of it now: its
/// addresses and port, and its Environment and name when it has none yet. A
/// change raises its `revision`. An entry made here joins, with what this
/// Machine ran by itself still to stop (ADR 0276).
fn reconcile(shared: &Shared, list: &mut FleetList, me: MachineKey) {
    let (addresses, port) = listen::reach(shared);
    match list.members.get_mut(&me) {
        Some(entry) if entry.addresses == addresses && entry.port == port => {}
        Some(entry) => {
            entry.addresses = addresses;
            entry.port = port;
            entry.revision += 1;
        }
        None => {
            let facts = crate::environment::facts(shared);
            list.members.insert(
                me,
                FleetMember {
                    key: me,
                    environment: facts.environment,
                    name: facts.machine,
                    added_by: me,
                    revision: 1,
                    addresses,
                    hostnames: Vec::new(),
                    port,
                },
            );
            *list = automations::joined(list, me);
        }
    }
}

/// The step every change ends in. Call it holding the change lock and with a
/// key. A list that removes this Machine makes it leave: first that list is
/// stored and everything shared forgotten in one transaction, so a daemon that
/// dies while leaving wakes up with no shared account and finishes. Any other is made
/// true of this Machine's entry, and when it differs from the list now it is
/// installed and passed on.
pub(crate) async fn commit(shared: &Arc<Shared>, next: FleetList) -> Result<(), Failure> {
    commit_if(shared, next, || true).await.map(drop)
}

/// [`commit`], unless `still` no longer holds once nothing is left to wait for.
/// Returns whether the list was taken on.
///
/// # Errors
///
/// As [`commit`].
pub(crate) async fn commit_if(
    shared: &Arc<Shared>,
    mut next: FleetList,
    still: impl FnOnce() -> bool + Send,
) -> Result<bool, Failure> {
    let me = own_key(shared).ok_or_else(not_joined)?;
    if next.removed.contains_key(&me) {
        {
            let _items = items::forget(shared, &next)
                .await
                .map_err(|error| store_failed(&error))?;
            *lock(&shared.fleet.list) = next;
        }
        leave(shared).await;
        return Ok(true);
    }
    crate::automation::pickup::takes::augment(shared, &mut next)
        .map_err(|error| store_failed(&error))?;
    reconcile(shared, &mut next, me);
    let _items = shared.fleet.items.lock().await;
    if !still() {
        return Ok(false);
    }
    install(shared, &next, me).map(|()| true)
}

/// Now, in seconds since the epoch.
fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Stores `next` and, when it differs from the list now, installs it, ends the
/// connections it no longer admits and notes whom to tell. A Machine `next`
/// removes is stored with it until it has been told, unless it left by itself
/// (ADR 0279).
fn install(shared: &Shared, next: &FleetList, me: MachineKey) -> Result<(), Failure> {
    let fleet = &shared.fleet;
    let before = fleet.list();
    if *next == before {
        return Ok(());
    }
    let gone: Vec<FleetMember> = next
        .removed
        .iter()
        .filter(|(key, removal)| {
            **key != me && removal.removed_by != **key && !before.removed.contains_key(key)
        })
        .filter_map(|(key, _)| before.members.get(key).cloned())
        .collect();
    store::write_list(&shared.state, next, &gone, now(), me)
        .map_err(|error| store_failed(&error))?;
    let acquired = std::iter::once(None)
        .chain(next.repositories.keys().map(|key| Some(key.as_str())))
        .filter(|repository| {
            let scope = automations::for_repository(next, *repository);
            let was = automations::for_repository(&before, *repository);
            automations::selected(&scope) == Some(me)
                && scope.automations.get(me).map(|duty| duty.picked)
                    != was.automations.get(me).map(|duty| duty.picked)
        })
        .collect::<Vec<_>>();
    let grew = next.takes.get(&me).is_some_and(|(_, sources)| {
        sources.iter().any(|(repository, found)| {
            before
                .takes
                .get(&me)
                .and_then(|(_, sources)| sources.get(repository))
                .is_none_or(|old| !found.is_subset(old))
        })
    });
    *lock(&fleet.list) = next.clone();
    if grew || !acquired.is_empty() {
        runner::sources_grew(shared);
    }
    shared.live.hub.fleet_changed();
    runner::changed(shared);
    accept::kick(fleet, |peer| !ensemblr_fleet::admits(next, peer));
    fleet.gossip.changed(
        before
            .members
            .values()
            .chain(next.members.values())
            .filter(|member| member.key != me)
            .cloned(),
    );
    Ok(())
}

/// Leaves the Fleet, once [`items::forget`] has run: stops listening, ends
/// every connection, deletes the shared values from the keyring, then the key,
/// and clears the list (ADR 0259's order). The key goes before the list, so a
/// keyring that refuses leaves the list as it was for another try. While the
/// store can't clear the list, this Machine stays one that is leaving, which
/// starts no automation, and the upkeep tries again (ADR 0276).
pub(super) async fn leave(shared: &Arc<Shared>) {
    let fleet = &shared.fleet;
    listen::stop(fleet, false).await;
    accept::kick_all(fleet);
    fleet.gossip.clear();
    *lock(&fleet.secret) = None;
    fleet.runner.membership_changed();
    fleet.runner.forget_turned_away();
    items::leftovers(shared).await;
    let cleared = key::delete_and_commit(shared, || {
        store::clear(&shared.state).map_err(|error| store_failed(&error))
    })
    .await;
    if let Err(failure) = cleared {
        tracing::error!(%failure, "couldn't delete the Fleet key; clearing the list anyway");
        if let Err(error) = store::clear(&shared.state) {
            tracing::error!(%error, "couldn't clear the Fleet's list; trying again");
            return;
        }
    }
    *lock(&fleet.list) = FleetList::default();
    shared.live.hub.fleet_changed();
    runner::changed(shared);
    crate::automation::view::push_all(shared);
    items::publish(shared);
    tracing::info!("left the Fleet");
}

/// Answers an authenticated `sender`'s item `request` against `shared` without detaching it.
/// # Errors
/// Returns a removed-member, keyring or storage failure.
pub(crate) async fn from_member(
    shared: &Arc<Shared>,
    sender: MachineKey,
    request: FleetRequest,
) -> Result<Response, Failure> {
    let response = match request {
        FleetRequest::Give { items } => {
            give(shared, sender, items).await?;
            #[cfg(test)]
            if shared
                .fleet
                .lose_given
                .swap(false, std::sync::atomic::Ordering::Relaxed)
            {
                return Err(Failure::Internal);
            }
            FleetResponse::Given
        }
        FleetRequest::Exchange { stamps, left_out } => {
            let me = exchanging(shared).await?;
            let answer = items::answer(shared, me, Some(sender), items::Offer { stamps, left_out })
                .await
                .map_err(|reason| {
                    tracing::warn!(%reason, "couldn't answer a member's exchange");
                    Failure::Internal
                })?;
            #[cfg(test)]
            shared.fleet.count_values(&answer.items);
            FleetResponse::Exchanged {
                items: answer.items,
                want: answer.want,
                left_out: answer.left_out,
            }
        }
        request @ (FleetRequest::MemoryMarks { .. } | FleetRequest::MemoryRows { .. }) => {
            super::memory::answer(shared, sender, request).await?
        }
        _ => return handle(shared, request).await,
    };
    Ok(Response::Fleet(response))
}
