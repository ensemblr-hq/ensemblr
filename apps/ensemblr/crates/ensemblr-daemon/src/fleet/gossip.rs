//! Passing the list on (ADR 0195), and with it what the members share
//! (ADR 0259): after a change, coalesced, one `Merge` and one exchange with
//! every other member this daemon reaches.
//!
//! A member that changes its list tells the rest, which is how a third Machine
//! that joined through one member reaches both, and how a headless Machine
//! learns it was removed. A merge or an exchange that changes nothing passes
//! nothing on, so it stops. Each target is dialed as the tunnel dials, then
//! runs ADR 0105's `Hello` as client `ensemblr-daemon-fleet`, sends one
//! `Merge` and takes in the list it answers with. A member of both lists then
//! gets `Exchange` and `Give` on the same connection, which carries both
//! directions, so a member nobody can dial sends and receives in its own call:
//! once for the Issue links, which need no keyring, and once for everything.
//! Every member does so every [`ROUND`] too. It writes frames with the
//! protocol's codec: the daemon doesn't depend on `ensemblr-client`
//! (ADR 0195, D9).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ensemblr_core::fleet::refresh::Asked;
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey};
use ensemblr_core::product::Channel;
use ensemblr_fleet::{FleetReader, FleetWriter, MachineSecret};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, FleetRequest, FleetResponse, Outcome, PROTOCOL_VERSION, Request, RequestId,
    Response, ServerFrame, TunnelFailure,
};
use tokio::io::{AsyncRead, AsyncWrite, ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinSet;
use tokio::time::{Instant, interval_at, sleep, timeout};

use super::{items, requests, tunnel};
use crate::shared::Shared;
use crate::state::lock;

/// How long after the last change the list goes out.
const QUIET: Duration = Duration::from_millis(500);

/// How long each step with a member gets: dialing, `Hello`, each answer.
pub(super) const EACH: Duration = Duration::from_secs(5);

/// How often every member exchanges with the others, so a change reaches even
/// a Machine nobody can dial.
const ROUND: Duration = Duration::from_mins(10);

/// How long a member that couldn't be told waits before the next try.
const RETRY: Duration = Duration::from_secs(60);

/// Who `Hello` says this is.
const CLIENT: &str = "ensemblr-daemon-fleet";

/// The changes waiting to be passed on.
#[derive(Debug, Default)]
pub(super) struct Gossip {
    /// Who to tell: the members before and after the change, by key. A member
    /// removed by it is in here too, so it learns it was.
    pending: std::sync::Mutex<HashMap<MachineKey, FleetMember>>,
    wake: Notify,
    /// How many Merges were sent.
    #[cfg(test)]
    sent: AtomicU64,
    /// Held once more by each pass under way.
    #[cfg(test)]
    passing: Arc<()>,
    /// How many changes were noted.
    #[cfg(test)]
    noted: AtomicU64,
    /// `noted` when a pass last took the waiting members.
    #[cfg(test)]
    taken: AtomicU64,
}

impl Gossip {
    /// Notes that the list changed and `targets` are to be told.
    pub(super) fn changed(&self, targets: impl IntoIterator<Item = FleetMember>) {
        {
            let mut pending = lock(&self.pending);
            pending.extend(targets.into_iter().map(|member| (member.key, member)));
            #[cfg(test)]
            self.noted.fetch_add(1, Ordering::Relaxed);
        }
        self.wake.notify_one();
    }

    /// Forgets who was waiting to be told: this Machine left.
    pub(super) fn clear(&self) {
        let mut pending = lock(&self.pending);
        pending.clear();
        #[cfg(test)]
        self.taken
            .store(self.noted.load(Ordering::Relaxed), Ordering::Relaxed);
    }

    /// Notes that a pass takes everyone waiting → what it holds until it
    /// ends. Called with `pending` locked, so [`Gossip::settled`] never sees
    /// the members gone and no pass under way.
    #[cfg(test)]
    fn passes(&self) -> Arc<()> {
        self.taken
            .store(self.noted.load(Ordering::Relaxed), Ordering::Relaxed);
        Arc::clone(&self.passing)
    }

    /// How many changes were noted, once no pass is under way and, for a
    /// Machine that `has_key` to pass them on with, every one of them was
    /// taken by a pass.
    #[cfg(test)]
    pub(super) fn settled(&self, has_key: bool) -> Option<u64> {
        let _pending = lock(&self.pending);
        let noted = self.noted.load(Ordering::Relaxed);
        let caught_up = !has_key || self.taken.load(Ordering::Relaxed) == noted;
        (caught_up && Arc::strong_count(&self.passing) == 1).then_some(noted)
    }

    /// How many Merges were sent.
    #[cfg(test)]
    pub(super) fn sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }

    /// How many members wait to be told.
    #[cfg(test)]
    pub(super) fn pending_len(&self) -> usize {
        lock(&self.pending).len()
    }
}

/// Passes the list on after each quiet spell, and every [`ROUND`] and each
/// time the keyring starts to answer, until aborted.
pub(super) async fn run(shared: Arc<Shared>) {
    let gossip = &shared.fleet.gossip;
    let mut round = interval_at(Instant::now() + ROUND, ROUND);
    let mut keyring = shared.integrations.keyring.changes();
    loop {
        let waiting = !lock(&gossip.pending).is_empty();
        tokio::select! {
            () = gossip.wake.notified() => {}
            () = sleep(RETRY), if waiting => {}
            _ = round.tick() => super::share_soon(&shared),
            Ok(()) = keyring.changed() => {
                if shared.integrations.keyring.answers() {
                    items::leftovers(&shared).await;
                    super::share_soon(&shared);
                }
            }
        }
        if lock(&gossip.pending).is_empty() {
            continue;
        }
        loop {
            tokio::select! {
                () = gossip.wake.notified() => {}
                () = sleep(QUIET) => break,
            }
        }
        pass_on(&shared, true).await;
    }
}

/// Tells each waiting member the list as it is now, reached by the entry the
/// list holds, and, with `exchange`, exchanges what is shared with it. A
/// member that couldn't be told is tried again; a newer entry added meanwhile
/// wins, and a Machine that left meanwhile retries nothing. Without `exchange` it takes no lock, so a
/// caller that holds the Fleet's change lock may call it.
pub(super) async fn pass_on(shared: &Arc<Shared>, exchange: bool) {
    let fleet = &shared.fleet;
    let Some(secret) = fleet.secret() else {
        return;
    };
    #[cfg(test)]
    let _passing;
    let waiting = {
        let mut pending = lock(&fleet.gossip.pending);
        #[cfg(test)]
        {
            _passing = fleet.gossip.passes();
        }
        std::mem::take(&mut *pending)
    };
    let list = fleet.list();
    let me = secret.public();
    let channel = shared.config.product.channel;
    let mut tellings = JoinSet::new();
    for (key, held) in waiting {
        if key == me {
            continue;
        }
        let member = list.members.get(&key).cloned().unwrap_or(held);
        let (secret, list, shared) = (Arc::clone(&secret), list.clone(), Arc::clone(shared));
        tellings.spawn(async move {
            match tell(&shared, &secret, channel, &member, list, exchange).await {
                Ok(_) => None,
                Err(reason) => {
                    tracing::debug!(
                        member = %member.name,
                        %reason,
                        "couldn't pass the Fleet's list on or exchange with a member"
                    );
                    Some(member)
                }
            }
        });
    }
    let mut failed = Vec::new();
    while let Some(done) = tellings.join_next().await {
        if let Ok(Some(member)) = done {
            failed.push(member);
        }
    }
    if fleet.secret().is_some() {
        let mut pending = lock(&fleet.gossip.pending);
        for member in failed {
            pending.entry(member.key).or_insert(member);
        }
    }
    if exchange
        && crate::integrations::linear::accounts::all(shared)
            .iter()
            .any(|row| row.waiting)
    {
        let heard = ask_members(shared).await;
        crate::integrations::linear::tokens::settle_waiting(shared, &heard).await;
    }
}

/// What came of asking every other member for newer items.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// The other members of the Fleet.
    pub(super) members: usize,
    /// For each member whose exchange went through, the items it left out or
    /// this Machine couldn't take in: it may hold a newer version of those.
    pub(super) completed: Vec<BTreeSet<ItemKey>>,
}

impl Heard {
    /// How many members there are, and how many of them hold no newer version
    /// of `key` than this Machine now has.
    pub(crate) fn about(&self, key: &ItemKey) -> Asked {
        Asked {
            members: self.members,
            completed: self
                .completed
                .iter()
                .filter(|left_out| !left_out.contains(key))
                .count(),
        }
    }
}

/// Exchanges with every other member of `shared`'s Fleet at once and says
/// which completed it within [`EACH`] → what was heard of them. One that
/// takes longer isn't cut off: what it brings is still taken in.
pub(crate) async fn ask_members(shared: &Arc<Shared>) -> Heard {
    let fleet = &shared.fleet;
    let list = fleet.list();
    let Some(me) = items::me(shared) else {
        return Heard::default();
    };
    let others: Vec<FleetMember> = list
        .members
        .values()
        .filter(|member| member.key != me)
        .cloned()
        .collect();
    let members = others.len();
    let Some(secret) = fleet.secret() else {
        return Heard {
            members,
            ..Heard::default()
        };
    };
    let channel = shared.config.product.channel;
    let asked: Vec<_> = others
        .into_iter()
        .map(|member| {
            let (secret, list, shared) = (Arc::clone(&secret), list.clone(), Arc::clone(shared));
            shared
                .tasks
                .clone()
                .spawn(async move { tell(&shared, &secret, channel, &member, list, true).await })
        })
        .collect();
    let deadline = Instant::now() + EACH;
    let mut completed = Vec::new();
    for task in asked {
        if let Ok(Ok(Some(Ok(left_out)))) = tokio::time::timeout_at(deadline, task).await {
            completed.push(left_out);
        }
    }
    Heard { members, completed }
}

/// What came of asking every other member for its list.
#[derive(Debug, Default)]
pub(super) struct Lists {
    /// The list of each that sent one in time.
    pub(super) lists: Vec<FleetList>,
    /// Whether asking again would bring nothing: a member answered, if only to
    /// turn this Machine away, or there is no other one.
    pub(super) answered: bool,
}

/// Asks every other member of `list` at once for its own, and gives it this one,
/// within [`EACH`] for all of them (ADR 0276). `secret` is this Machine's.
///
/// # Returns
///
/// What they answered; the caller merges the lists.
pub(super) async fn ask_lists(
    shared: &Shared,
    secret: &Arc<MachineSecret>,
    list: &FleetList,
) -> Lists {
    let me = secret.public();
    let channel = shared.config.product.channel;
    let mut asked = JoinSet::new();
    for member in list.members.values().filter(|member| member.key != me) {
        let (secret, member, list) = (Arc::clone(secret), member.clone(), list.clone());
        asked.spawn(async move { meet(&secret, channel, &member, list).await });
    }
    let deadline = Instant::now() + EACH;
    let mut heard = Lists {
        answered: asked.is_empty(),
        ..Lists::default()
    };
    while let Ok(Some(met)) = tokio::time::timeout_at(deadline, asked.join_next()).await {
        match met {
            Ok(Ok((_, _, answer))) => {
                heard.answered = true;
                if let FleetResponse::View(view) = answer {
                    heard.lists.push(view.list);
                } else {
                    tracing::debug!("a member answered the list with something else");
                }
            }
            Ok(Err(missed)) => {
                heard.answered |= matches!(missed, Missed::Refused(_));
                tracing::debug!(reason = %String::from(missed), "couldn't ask a member for its list");
            }
            Err(error) => tracing::debug!(%error, "asking a member for its list stopped"),
        }
    }
    heard
}

/// Why a member brought nothing.
enum Missed {
    /// It couldn't be reached, or stopped answering.
    Silent(String),
    /// It answered and refused.
    Refused(String),
}

impl From<String> for Missed {
    /// What went wrong on the way, which is no answer.
    fn from(reason: String) -> Self {
        Self::Silent(reason)
    }
}

impl From<Missed> for String {
    /// Why, in words.
    fn from(missed: Missed) -> Self {
        match missed {
            Missed::Silent(reason) | Missed::Refused(reason) => reason,
        }
    }
}

/// Sends `request` over `reader` and `writer` under `id` → its answer about
/// the Fleet.
///
/// # Errors
///
/// Why none came within [`EACH`], or the member's refusal.
async fn ask(
    reader: &mut (impl AsyncRead + Unpin),
    writer: &mut (impl AsyncWrite + Unpin),
    id: u64,
    request: FleetRequest,
) -> Result<FleetResponse, Missed> {
    let id = RequestId(id);
    let frame = ClientFrame {
        id,
        request: Request::Fleet(request),
    };
    let answered = async {
        write_message(writer, &frame)
            .await
            .map_err(|error| error.to_string())?;
        loop {
            match read_message::<ServerFrame, _>(reader)
                .await
                .map_err(|error| error.to_string())?
            {
                Some(ServerFrame::Response {
                    id: answered,
                    outcome,
                }) if answered == id => {
                    return match outcome {
                        Outcome::Ok(Response::Fleet(answer)) => Ok(answer),
                        Outcome::Ok(_) => {
                            Err(Missed::Refused("it answered something else".to_owned()))
                        }
                        Outcome::Err(failure) => Err(Missed::Refused(failure.to_string())),
                    };
                }
                Some(_) => {}
                None => return Err("it hung up before answering".to_owned().into()),
            }
        }
    };
    timeout(EACH, answered)
        .await
        .map_err(|_| "it took too long to answer".to_owned())?
}

/// Says hello over `reader` and `writer` and waits for the welcome.
///
/// # Errors
///
/// Why the member didn't welcome us, and whether it said so.
async fn greet(
    reader: &mut (impl AsyncRead + Unpin),
    writer: &mut (impl AsyncWrite + Unpin),
) -> Result<(), Missed> {
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: CLIENT.to_owned(),
        offer_cutover_review: false,
    };
    let welcomed = async {
        write_message(writer, &hello)
            .await
            .map_err(|error| error.to_string())?;
        read_message::<HelloReply, _>(reader)
            .await
            .map_err(|error| error.to_string())
    };
    match timeout(EACH, welcomed)
        .await
        .map_err(|_| "it took too long to welcome us".to_owned())??
    {
        Some(HelloReply::Welcome { .. }) => Ok(()),
        Some(HelloReply::Rejected { reason, .. }) => {
            Err(Missed::Refused(format!("it turned us away: {reason}")))
        }
        None => Err("it hung up before welcoming us".to_owned().into()),
    }
}

/// A connection to a member that was sent this Machine's list, and its answer.
type Met = (
    FleetReader<ReadHalf<TcpStream>>,
    FleetWriter<WriteHalf<TcpStream>>,
    FleetResponse,
);

/// Dials `member`, says hello and sends it one `Merge` of `list`.
///
/// # Returns
///
/// The connection and what it answered, which nothing has taken in yet.
///
/// # Errors
///
/// Why the member wasn't told, and whether it turned this Machine away.
async fn meet(
    secret: &Arc<MachineSecret>,
    channel: Channel,
    member: &FleetMember,
    list: FleetList,
) -> Result<Met, Missed> {
    let request = tunnel::request_for(member);
    let (stream, _via) = timeout(EACH, tunnel::dial(secret, channel, &request))
        .await
        .map_err(|_| "dialing it took too long".to_owned())?
        .map_err(|failure| match failure {
            TunnelFailure::NotAdmitted | TunnelFailure::FleetVersion { .. } => {
                Missed::Refused(failure.to_string())
            }
            _ => Missed::Silent(failure.to_string()),
        })?;
    let (mut reader, mut writer) = stream.into_split();
    greet(&mut reader, &mut writer).await?;
    let merge = FleetRequest::Merge { list };
    let answer = ask(&mut reader, &mut writer, 1, merge).await?;
    Ok((reader, writer, answer))
}

/// [`meet`]s `member` and takes in the list it answers with; then, with
/// `exchange` and while each still has the other, exchanges what is shared: the
/// Issue links first, which go through though a keyring doesn't answer, then
/// everything. A removed Machine gets the `Merge` that tells it so, and nothing
/// else. Answers the items the member left out or this Machine couldn't take in,
/// which hold up no other.
///
/// # Errors
///
/// Why the member wasn't told, or why the exchange didn't complete.
async fn tell(
    shared: &Arc<Shared>,
    secret: &Arc<MachineSecret>,
    channel: Channel,
    member: &FleetMember,
    list: FleetList,
    exchange: bool,
) -> Result<BTreeSet<ItemKey>, String> {
    let met = meet(secret, channel, member, list).await?;
    #[cfg(test)]
    shared.fleet.gossip.sent.fetch_add(1, Ordering::Relaxed);
    if !exchange {
        return Ok(BTreeSet::new());
    }
    let Some(mut peer) = Peer::of(shared, member, met).await? else {
        return Ok(BTreeSet::new());
    };
    peer.exchange(shared, true).await?;
    if !shared.integrations.keyring.unlocked().await {
        return Err("this Machine's keyring doesn't answer".to_owned());
    }
    let left_out = peer.exchange(shared, false).await?;
    items::completed(shared);
    Ok(left_out)
}

/// A connection to a member that has this Machine in its list, as this Machine
/// has it.
struct Peer {
    /// This Machine's key.
    me: MachineKey,
    /// The member's.
    key: MachineKey,
    /// What it sends.
    reader: FleetReader<ReadHalf<TcpStream>>,
    /// What it is sent.
    writer: FleetWriter<WriteHalf<TcpStream>>,
    /// The id of the last request, which `meet`'s `Merge` was the first of.
    asked: u64,
}

impl Peer {
    /// Takes in the list `member` answered with when `shared` `met` it; `None`
    /// when either is no longer a member, so nothing is to be exchanged.
    ///
    /// # Errors
    ///
    /// Why the list couldn't be taken in, or that it answered something else.
    async fn of(
        shared: &Arc<Shared>,
        member: &FleetMember,
        (reader, writer, answer): Met,
    ) -> Result<Option<Self>, String> {
        let FleetResponse::View(view) = answer else {
            return Err("it answered the list with something else".to_owned());
        };
        if !shared.fleet.list().members.contains_key(&member.key) {
            return Ok(None);
        }
        requests::merge(shared, &view.list)
            .await
            .map_err(|failure| failure.to_string())?;
        let still_there = shared.fleet.list().members.contains_key(&member.key);
        Ok(items::me(shared)
            .filter(|me| still_there && view.list.members.contains_key(me))
            .map(|me| Self {
                me,
                key: member.key,
                reader,
                writer,
                asked: 1,
            }))
    }

    /// Sends `request` → its answer about the Fleet.
    ///
    /// # Errors
    ///
    /// As [`ask`].
    async fn ask(&mut self, request: FleetRequest) -> Result<FleetResponse, Missed> {
        self.asked += 1;
        ask(&mut self.reader, &mut self.writer, self.asked, request).await
    }

    /// Exchanges what `shared` and the member share, the Issue links alone with
    /// `links_only`. Answers the items the member left out or this Machine
    /// couldn't take in.
    ///
    /// # Errors
    ///
    /// Why it didn't complete.
    async fn exchange(
        &mut self,
        shared: &Arc<Shared>,
        links_only: bool,
    ) -> Result<BTreeSet<ItemKey>, String> {
        let offer = items::offer(shared, self.me, links_only)
            .await
            .map_err(|error| error.to_string())?;
        let exchange = FleetRequest::Exchange {
            links_only,
            stamps: offer.stamps,
            left_out: offer.left_out,
        };
        let FleetResponse::Exchanged {
            items,
            want,
            left_out,
        } = self.ask(exchange).await?
        else {
            return Err("it answered the exchange with something else".to_owned());
        };
        let given = if links_only && want.is_empty() {
            Ok(FleetResponse::Given)
        } else {
            let give = items::give(shared, self.me, Some(self.key), &want, links_only).await?;
            #[cfg(test)]
            shared.fleet.count_values(&give);
            self.ask(FleetRequest::Give {
                links_only,
                items: give,
            })
            .await
        };
        let taken = items::take_in(shared, self.me, Some(self.key), items).await?;
        let left_out = left_out.into_iter().chain(taken.left_out).collect();
        given?;
        Ok(left_out)
    }
}

/// What came of exchanging the Issue links with every other member.
#[derive(Debug, Default)]
pub(super) struct Links {
    /// A member answered, if only to turn this Machine away, or there is no
    /// other one.
    pub(super) answered: bool,
    /// A member answered the list, and its links weren't exchanged: it may have
    /// a pick this Machine doesn't know of.
    pub(super) missing: bool,
    /// The picks a member has and couldn't send, or this Machine couldn't take.
    pub(super) left_out: BTreeSet<ItemKey>,
}

/// Exchanges the Issue links, and the list before them, with every other member
/// at once, as far as each answers within [`EACH`] (ADR 0278). `secret` is this
/// Machine's. One that takes longer isn't cut off: what it brings is still
/// taken in.
pub(super) async fn ask_links(shared: &Arc<Shared>, secret: &Arc<MachineSecret>) -> Links {
    let me = secret.public();
    let list = shared.fleet.list();
    let asked: Vec<_> = list
        .members
        .values()
        .filter(|member| member.key != me)
        .map(|member| {
            let (secret, list, member) = (Arc::clone(secret), list.clone(), member.clone());
            let (met, meeting) = oneshot::channel();
            let asking = Arc::clone(shared);
            let task = shared.tasks.clone().spawn(async move {
                let went = links_of(&asking, &secret, &member, list, met).await;
                went.inspect_err(|reason| {
                    tracing::debug!(member = %member.name, %reason, "couldn't exchange Issue links");
                })
            });
            (meeting, task)
        })
        .collect();
    let deadline = Instant::now() + EACH;
    let mut heard = Links {
        answered: asked.is_empty(),
        ..Links::default()
    };
    for (mut meeting, task) in asked {
        let went = tokio::time::timeout_at(deadline, task).await;
        let answer = meeting.try_recv().ok();
        heard.answered |= answer.is_some();
        if let Ok(Ok(Some(Ok(left_out)))) = went {
            heard.left_out.extend(left_out);
        } else {
            heard.missing |= answer == Some(Answered::List);
        }
    }
    heard
}

/// How a member answered this Machine's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answered {
    /// With its own.
    List,
    /// It turned this Machine away, so it has nothing to exchange.
    Refusal,
}

/// Meets `member` with `list` and exchanges the Issue links with it, telling
/// `met` once it has answered the list. Answers as [`Peer::exchange`].
///
/// # Errors
///
/// Why it wasn't met or the exchange didn't complete.
async fn links_of(
    shared: &Arc<Shared>,
    secret: &Arc<MachineSecret>,
    member: &FleetMember,
    list: FleetList,
    met: oneshot::Sender<Answered>,
) -> Result<BTreeSet<ItemKey>, String> {
    let channel = shared.config.product.channel;
    let answer = match meet(secret, channel, member, list).await {
        Ok(answer) => answer,
        Err(missed) => {
            if matches!(missed, Missed::Refused(_)) {
                let _gone = met.send(Answered::Refusal);
            }
            return Err(missed.into());
        }
    };
    let _gone = met.send(Answered::List);
    match Peer::of(shared, member, answer).await? {
        Some(mut peer) => peer.exchange(shared, true).await,
        None => Ok(BTreeSet::new()),
    }
}
