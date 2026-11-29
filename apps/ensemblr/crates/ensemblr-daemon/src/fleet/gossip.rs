//! Passing the list on (ADR 0195): after a change, coalesced, one `Merge` to
//! every other member this daemon reaches.
//!
//! A member that changes its list tells the rest, which is how a third Machine
//! that joined through one member reaches both, and how a headless Machine
//! learns it was removed. A merge that changes nothing passes nothing on, so
//! it stops. Each target is dialed as the tunnel dials, then runs ADR 0105's
//! `Hello` as client `ensemblr-daemon-fleet`, sends one `Merge`, reads its
//! answer and closes. It writes frames with the protocol's codec: the daemon
//! doesn't depend on `ensemblr-client` (ADR 0195, D9).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ensemblr_core::fleet::{FleetList, FleetMember, MachineKey};
use ensemblr_core::product::Channel;
use ensemblr_fleet::MachineSecret;
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    ClientFrame, FleetRequest, Outcome, PROTOCOL_VERSION, Request, RequestId, ServerFrame,
};
use tokio::sync::Notify;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use super::tunnel;
use crate::shared::Shared;
use crate::state::lock;

/// How long after the last change the list goes out.
const QUIET: Duration = Duration::from_millis(500);

/// How long each member gets, from dialing to its answer.
const EACH: Duration = Duration::from_secs(5);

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
    sent: AtomicU64,
}

impl Gossip {
    /// Notes that the list changed and `targets` are to be told.
    pub(super) fn changed(&self, targets: impl IntoIterator<Item = FleetMember>) {
        lock(&self.pending).extend(targets.into_iter().map(|member| (member.key, member)));
        self.wake.notify_one();
    }

    /// Forgets who was waiting to be told: this Machine left.
    pub(super) fn clear(&self) {
        lock(&self.pending).clear();
    }

    #[cfg(test)]
    pub(super) fn pending_len(&self) -> usize {
        lock(&self.pending).len()
    }

    #[cfg(test)]
    pub(super) fn sent(&self) -> u64 {
        self.sent.load(Ordering::Relaxed)
    }
}

/// Passes the list on after each quiet spell, until aborted.
pub(super) async fn run(shared: Arc<Shared>) {
    let gossip = &shared.fleet.gossip;
    loop {
        if lock(&gossip.pending).is_empty() {
            gossip.wake.notified().await;
        } else {
            // Members that couldn't be told are tried again after a while.
            tokio::select! {
                () = gossip.wake.notified() => {}
                () = sleep(RETRY) => {}
            }
        }
        loop {
            tokio::select! {
                () = gossip.wake.notified() => {}
                () = sleep(QUIET) => break,
            }
        }
        pass_on(&shared).await;
    }
}

/// Tells each waiting member the list as it is now.
pub(super) async fn pass_on(shared: &Arc<Shared>) {
    let fleet = &shared.fleet;
    let Some(secret) = fleet.secret() else {
        return;
    };
    let waiting = std::mem::take(&mut *lock(&fleet.gossip.pending));
    let list = fleet.list();
    let me = secret.public();
    let channel = shared.config.product.channel;
    let mut tellings = JoinSet::new();
    for (key, held) in waiting {
        if key == me {
            continue;
        }
        // The entry the list holds now is the freshest way to reach it.
        let member = list.members.get(&key).cloned().unwrap_or(held);
        let (secret, list, shared) = (Arc::clone(&secret), list.clone(), Arc::clone(shared));
        tellings.spawn(async move {
            let told = timeout(EACH, tell(&secret, channel, &member, list, &shared)).await;
            match told {
                Ok(Ok(())) => return None,
                Ok(Err(reason)) => tracing::debug!(
                    member = %member.name,
                    %reason,
                    "couldn't pass the Fleet's list on"
                ),
                Err(_) => tracing::debug!(member = %member.name, "passing the Fleet's list on took too long"),
            }
            Some(member)
        });
    }
    let mut failed = Vec::new();
    while let Some(done) = tellings.join_next().await {
        if let Ok(Some(member)) = done {
            failed.push(member);
        }
    }
    // A member that was asleep is tried again; a newer entry added meanwhile
    // wins, and a Machine that left meanwhile retries nothing.
    if fleet.secret().is_some() {
        let mut pending = lock(&fleet.gossip.pending);
        for member in failed {
            pending.entry(member.key).or_insert(member);
        }
    }
}

/// Dials `member`, says hello and sends it one `Merge` of `list`.
async fn tell(
    secret: &Arc<MachineSecret>,
    channel: Channel,
    member: &FleetMember,
    list: FleetList,
    shared: &Shared,
) -> Result<(), String> {
    let request = tunnel::request_for(member);
    let (stream, _via) = tunnel::dial(secret, channel, &request)
        .await
        .map_err(|failure| failure.to_string())?;
    let (mut reader, mut writer) = stream.into_split();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: CLIENT.to_owned(),
        offer_cutover_review: false,
    };
    write_message(&mut writer, &hello)
        .await
        .map_err(|error| error.to_string())?;
    match read_message::<HelloReply, _>(&mut reader)
        .await
        .map_err(|error| error.to_string())?
    {
        Some(HelloReply::Welcome { .. }) => {}
        Some(HelloReply::Rejected { reason, .. }) => {
            return Err(format!("it turned us away: {reason}"));
        }
        None => return Err("it hung up before welcoming us".to_owned()),
    }
    let id = RequestId(1);
    let frame = ClientFrame {
        id,
        request: Request::Fleet(FleetRequest::Merge { list }),
    };
    write_message(&mut writer, &frame)
        .await
        .map_err(|error| error.to_string())?;
    shared.fleet.gossip.sent.fetch_add(1, Ordering::Relaxed);
    loop {
        match read_message::<ServerFrame, _>(&mut reader)
            .await
            .map_err(|error| error.to_string())?
        {
            Some(ServerFrame::Response {
                id: answered,
                outcome,
            }) if answered == id => {
                return match outcome {
                    Outcome::Ok(_) => Ok(()),
                    Outcome::Err(failure) => Err(failure.to_string()),
                };
            }
            Some(_) => {}
            None => return Err("it hung up before answering".to_owned()),
        }
    }
}
