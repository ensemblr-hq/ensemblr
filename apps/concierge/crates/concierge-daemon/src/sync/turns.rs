//! The lease on a Task's turn (ADR 0077): which Machine runs a turn in
//! which Task, claiming the turn here, renewing it while it runs and
//! releasing it when it ends.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use concierge_core::{EmailAddress, MachineId, TaskId};
use ensemblr_sync::client::SyncClient;
use ensemblr_sync::wire::{MachineToken, TurnClaim, TurnInfo};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

use crate::registry::Shared;

/// How long a claim waits for the server before this Machine runs the turn
/// without a lease.
const CLAIM_PATIENCE: Duration = Duration::from_secs(5);

/// How long a renewal waits for the server. A renewal that fails is tried
/// again at the next beat, well before the lease runs out.
const RENEW_PATIENCE: Duration = Duration::from_secs(10);

/// How long releasing a lease waits for the server on the way out.
const RELEASE_PATIENCE: Duration = Duration::from_secs(3);

/// The Machine that runs a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holder {
    /// Its id.
    pub(crate) machine: MachineId,
    /// What the Account calls it.
    pub(crate) name: String,
    /// The Account it is signed in to, when the server says: in a Task
    /// shared between Accounts, whose turn it is (ADR 0066).
    pub(crate) email: Option<EmailAddress>,
}

impl From<&TurnInfo> for Holder {
    fn from(turn: &TurnInfo) -> Self {
        Self {
            machine: turn.machine,
            name: turn.machine_name.clone(),
            email: turn.email.clone(),
        }
    }
}

/// The turns other Machines run, by Task.
#[derive(Debug, Default)]
pub(crate) struct RemoteTurns {
    turns: HashMap<TaskId, Holder>,
}

impl RemoteTurns {
    /// Who runs a turn in `task`, if another Machine does.
    pub(crate) fn holder(&self, task: TaskId) -> Option<&Holder> {
        self.turns.get(&task)
    }

    /// `holder` started a turn in `task`. Returns whether that changes what
    /// is known.
    pub(crate) fn started(&mut self, task: TaskId, holder: Holder) -> bool {
        self.turns.insert(task, holder.clone()) != Some(holder)
    }

    /// The server granted this Machine the turn in `task`, so no other
    /// Machine runs one there. Returns whether that changes what is known.
    pub(super) fn forget(&mut self, task: TaskId) -> bool {
        self.turns.remove(&task).is_some()
    }

    /// `machine` ended its turn in `task`. A turn another Machine has taken
    /// since stays. Returns whether that changes what is known.
    pub(super) fn ended(&mut self, task: TaskId, machine: MachineId) -> bool {
        if self
            .turns
            .get(&task)
            .is_some_and(|holder| holder.machine == machine)
        {
            self.turns.remove(&task);
            true
        } else {
            false
        }
    }

    /// Replaces what is known with `turns`, the ones the server says run
    /// now. Returns the Tasks that differ from before.
    pub(super) fn replace(&mut self, turns: HashMap<TaskId, Holder>) -> Vec<TaskId> {
        let mut changed: Vec<TaskId> = self
            .turns
            .iter()
            .filter(|(task, holder)| turns.get(task) != Some(holder))
            .map(|(task, _)| *task)
            .collect();
        changed.extend(
            turns
                .iter()
                .filter(|(task, holder)| self.turns.get(task) != Some(holder))
                .map(|(task, _)| *task),
        );
        changed.sort_unstable();
        changed.dedup();
        self.turns = turns;
        changed
    }

    /// Forgets every turn, as when this Machine signs out. Returns the
    /// Tasks that had one.
    pub(super) fn clear(&mut self) -> Vec<TaskId> {
        self.turns.drain().map(|(task, _)| task).collect()
    }
}

/// What claiming the turn of a Task came to.
#[derive(Debug)]
pub(crate) enum Claim {
    /// This Machine runs the turn with no lease: it isn't signed in, or the
    /// server didn't answer in time (ADR 0077).
    Unleased,
    /// This Machine holds the turn.
    Granted {
        /// The lease, renewed until it is released or dropped.
        lease: Lease,
        /// The Machine whose lease had run out and whose turn this one
        /// took over, if there was one.
        cut_off: Option<String>,
    },
    /// Another Machine holds it.
    Taken {
        /// The Machine that runs the turn.
        holder: Holder,
    },
}

/// Tells the Task's actor that another Machine took the turn, with that
/// Machine.
pub(crate) type Lost = Box<dyn Fn(Holder) + Send + Sync>;

/// Claims the turn of `task` for this Machine. `epoch` tells this lease from
/// the others the Task's actor held before it, and `lost` is called, from a
/// task of its own, if a renewal finds the turn taken.
pub(crate) async fn claim(shared: &Arc<Shared>, task: TaskId, epoch: u64, lost: Lost) -> Claim {
    let Some(session) = super::session_for(shared, &concierge_store::Thing::Task(task)) else {
        return Claim::Unleased;
    };
    let answer = timeout(
        CLAIM_PATIENCE,
        session.client.claim_turn(&session.token, task.uuid()),
    )
    .await;
    match answer {
        Ok(Ok(TurnClaim::Granted {
            lease: number,
            cut_off,
            ..
        })) => {
            // The server says nobody else runs a turn in the Task now.
            shared.sync.forget_turn(task);
            let number = Arc::new(AtomicU64::new(number));
            let renewer = tokio::spawn(renew(
                session.client.clone(),
                session.token.clone(),
                (task, Arc::clone(&number)),
                shared.sync.renew_every(),
                lost,
            ));
            Claim::Granted {
                lease: Lease {
                    task,
                    epoch,
                    number,
                    client: session.client,
                    token: session.token,
                    renewer,
                },
                cut_off: cut_off.map(|machine| machine.name),
            }
        }
        Ok(Ok(TurnClaim::Taken { holder })) => {
            let holder = Holder::from(&holder);
            if let Some(lane) = shared.sync.lane(session.account) {
                lane.with_turns(|turns| turns.started(task, holder.clone()));
            }
            Claim::Taken { holder }
        }
        // Only a renewal gets this; a server that answers it to a claim is
        // out of step, and the turn runs without a lease.
        Ok(Ok(TurnClaim::Lost)) => {
            tracing::warn!(%task, "the Sync server answered a claim with a lost lease; running the turn without a lease");
            Claim::Unleased
        }
        Ok(Err(error)) => {
            tracing::warn!(%task, %error, "couldn't claim the turn; running it without a lease");
            Claim::Unleased
        }
        Err(_) => {
            tracing::warn!(%task, "the Sync server didn't answer a claim in time; running the turn without a lease");
            Claim::Unleased
        }
    }
}

/// Renews the lease every `every` until it is aborted or the turn is taken.
/// `number` is the lease it holds, which it replaces when it claims the turn
/// again, so the [`Lease`] that shares it always lets go of the current one.
async fn renew(
    client: SyncClient,
    token: MachineToken,
    (task, number): (TaskId, Arc<AtomicU64>),
    every: Duration,
    lost: Lost,
) {
    loop {
        sleep(every).await;
        match timeout(
            RENEW_PATIENCE,
            client.renew_turn(&token, task.uuid(), number.load(Ordering::SeqCst)),
        )
        .await
        {
            Ok(Ok(TurnClaim::Granted { .. })) => {}
            // The lease ended, perhaps while this Machine slept. If nobody
            // took the turn meanwhile, it is claimed again and the turn
            // goes on under the new lease; if somebody did, it stops.
            Ok(Ok(TurnClaim::Lost)) => {
                match timeout(CLAIM_PATIENCE, client.claim_turn(&token, task.uuid())).await {
                    Ok(Ok(TurnClaim::Granted { lease, .. })) => {
                        tracing::info!(%task, "the lease on a turn had ended; claimed it again");
                        number.store(lease, Ordering::SeqCst);
                    }
                    Ok(Ok(TurnClaim::Taken { holder })) => {
                        lost(Holder::from(&holder));
                        return;
                    }
                    // Unreachable, or out of step: the turn goes on
                    // without a lease, and the next beat tries again.
                    Ok(Ok(TurnClaim::Lost) | Err(_)) | Err(_) => {
                        tracing::warn!(%task, "the lease on a turn ended and couldn't be claimed again; trying at the next beat");
                    }
                }
            }
            // A renewal is answered with a grant or a loss; a server that
            // says another Machine holds the turn is out of step, and the
            // next beat tries again.
            Ok(Ok(TurnClaim::Taken { .. })) => {
                tracing::warn!(%task, "the Sync server answered a renewal with a taken turn; trying again");
            }
            // Signed out: nothing is leased to anyone any more.
            Ok(Err(error)) if error.is_signed_out() => return,
            Ok(Err(error)) => {
                tracing::warn!(%task, %error, "couldn't renew the lease on a turn; trying again");
            }
            Err(_) => {
                tracing::warn!(%task, "the Sync server didn't answer a lease renewal in time; trying again");
            }
        }
    }
}

/// This Machine's lease on a Task's turn. Dropping it stops renewing it, so
/// the server lets it go after its timeout; [`Lease::release`] lets it go
/// at once.
#[derive(Debug)]
pub(crate) struct Lease {
    task: TaskId,
    /// Tells it from the leases the Task's actor held before and will hold
    /// after: a renewal that finds the turn taken names it.
    epoch: u64,
    /// The server's number for the grant, which a release names: one for a
    /// lease replaced since lets nothing go.
    number: Arc<AtomicU64>,
    client: SyncClient,
    token: MachineToken,
    renewer: JoinHandle<()>,
}

impl Lease {
    /// Which of the Task's leases this is.
    pub(crate) const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Lets the turn go, so a message waiting elsewhere can start. Waits for
    /// the server for a few seconds at most.
    pub(crate) async fn release(self) {
        self.renewer.abort();
        match timeout(
            RELEASE_PATIENCE,
            self.client.release_turn(
                &self.token,
                self.task.uuid(),
                self.number.load(Ordering::SeqCst),
            ),
        )
        .await
        {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                tracing::warn!(task = %self.task, %error, "couldn't release the lease on a turn; the server lets it go in time");
            }
            Err(_) => {
                tracing::warn!(task = %self.task, "the Sync server didn't answer a release in time; it lets the lease go in time");
            }
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.renewer.abort();
    }
}

#[cfg(test)]
impl Lease {
    /// A lease on a server that isn't there, which nothing renews: letting
    /// it go fails, as for a server that stopped.
    pub(crate) fn unreachable(task: TaskId, epoch: u64) -> Self {
        let address = ensemblr_sync::client::ServerAddress::parse("http://127.0.0.1:1")
            .expect("a loopback address parses");
        Self {
            task,
            epoch,
            number: Arc::new(AtomicU64::new(0)),
            client: SyncClient::new(address),
            token: MachineToken::new("token".to_owned()),
            renewer: tokio::spawn(std::future::pending()),
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{MachineId, TaskId};
    use uuid::Uuid;

    use super::{Holder, RemoteTurns};

    fn task(n: u128) -> TaskId {
        TaskId::from_uuid(Uuid::from_u128(n))
    }

    fn holder(n: u128, name: &str) -> Holder {
        Holder {
            machine: MachineId::from_uuid(Uuid::from_u128(n)),
            name: name.to_owned(),
            email: None,
        }
    }

    #[test]
    fn a_turn_that_starts_is_known_until_its_machine_ends_it() {
        let mut turns = RemoteTurns::default();

        assert!(turns.started(task(1), holder(10, "laptop")));
        assert_eq!(
            turns.holder(task(1)).map(|h| h.name.as_str()),
            Some("laptop")
        );
        assert!(turns.ended(task(1), holder(10, "laptop").machine));

        assert!(turns.holder(task(1)).is_none());
    }

    #[test]
    fn hearing_of_a_turn_twice_changes_nothing_the_second_time() {
        let mut turns = RemoteTurns::default();
        turns.started(task(1), holder(10, "laptop"));

        assert!(!turns.started(task(1), holder(10, "laptop")));
    }

    #[test]
    fn the_end_of_a_turn_another_machine_lost_leaves_the_one_that_took_over() {
        let mut turns = RemoteTurns::default();
        turns.started(task(1), holder(20, "desktop"));

        let changed = turns.ended(task(1), holder(10, "laptop").machine);

        assert!(!changed);
        assert_eq!(
            turns.holder(task(1)).map(|h| h.name.as_str()),
            Some("desktop")
        );
    }

    #[test]
    fn a_grant_to_this_machine_means_no_other_machine_runs_a_turn_there() {
        let mut turns = RemoteTurns::default();
        turns.started(task(1), holder(10, "laptop"));

        assert!(turns.forget(task(1)));
        assert!(turns.holder(task(1)).is_none());
        assert!(!turns.forget(task(1)));
    }

    #[test]
    fn replacing_the_turns_names_the_tasks_that_started_changed_or_ended() {
        let mut turns = RemoteTurns::default();
        turns.started(task(1), holder(10, "laptop"));
        turns.started(task(2), holder(10, "laptop"));
        turns.started(task(3), holder(10, "laptop"));

        let changed = turns.replace(
            [
                (task(2), holder(10, "laptop")),
                (task(3), holder(20, "desktop")),
                (task(4), holder(20, "desktop")),
            ]
            .into_iter()
            .collect(),
        );

        assert_eq!(changed, [task(1), task(3), task(4)]);
    }

    #[test]
    fn clearing_names_every_task_that_had_a_turn() {
        let mut turns = RemoteTurns::default();
        turns.started(task(1), holder(10, "laptop"));
        turns.started(task(2), holder(10, "laptop"));

        let mut cleared = turns.clear();
        cleared.sort_unstable();

        assert_eq!(cleared, [task(1), task(2)]);
        assert!(turns.holder(task(1)).is_none());
    }
}

#[cfg(test)]
mod renewal_tests {
    use std::sync::Arc;
    use std::time::Duration;

    use concierge_core::{EmailAddress, MachineId, SignInCode, TaskId};
    use ensemblr_server::{
        AccountsConfig, Config, Mailer, ManualClock, RecordingMailer, RunningServer,
        start_with_clock,
    };
    use ensemblr_sync::client::{ServerAddress, SyncClient};
    use ensemblr_sync::wire::{MachineToken, SignInRequest, TurnClaim};
    use tokio::sync::mpsc;
    use tokio::time::{sleep, timeout};
    use uuid::Uuid;

    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{Holder, Lost, renew};

    const EVERY: Duration = Duration::from_millis(20);

    struct Rig {
        server: RunningServer,
        clock: Arc<ManualClock>,
        mailer: Arc<RecordingMailer>,
        _directory: tempfile::TempDir,
    }

    impl Rig {
        async fn start() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let config = Config {
                listen: "127.0.0.1:0".parse().unwrap(),
                database: directory.path().join("server.db"),
                accounts: AccountsConfig::default(),
                ..Config::default()
            };
            let clock = Arc::new(ManualClock::new());
            let mailer = Arc::new(RecordingMailer::new());
            let server = start_with_clock(
                config,
                Arc::clone(&mailer) as Arc<dyn Mailer>,
                Arc::clone(&clock) as Arc<dyn ensemblr_server::Clock>,
            )
            .await
            .unwrap();
            Self {
                server,
                clock,
                mailer,
                _directory: directory,
            }
        }

        /// A Machine of the Account `ada@example.com`.
        async fn machine(&self, n: u128) -> (SyncClient, MachineToken, MachineId) {
            let address = format!("http://{}", self.server.local_addr());
            let client = SyncClient::new(ServerAddress::parse(&address).unwrap());
            let email = EmailAddress::parse("ada@example.com").unwrap();
            client.request_code(&email).await.unwrap();
            let code = self.mailer.last_code(&email).unwrap();
            let machine = MachineId::from_uuid(Uuid::from_u128(n));
            let signed = client
                .sign_in(&SignInRequest {
                    email,
                    code: SignInCode::parse(code.as_str()).unwrap(),
                    machine,
                    machine_name: format!("machine {n}"),
                    new_account_keys: None,
                })
                .await
                .unwrap();
            (client, signed.token, machine)
        }

        /// The server lets every lease that ran out go.
        async fn let_leases_run_out(&self) {
            self.clock.advance(Duration::from_secs(120));
            self.server.sweep_turns().await;
        }
    }

    fn lost_into(sender: mpsc::UnboundedSender<Holder>) -> Lost {
        Box::new(move |holder| {
            sender.send(holder).unwrap();
        })
    }

    async fn claimed(client: &SyncClient, token: &MachineToken, task: TaskId) -> u64 {
        match client.claim_turn(token, task.uuid()).await.unwrap() {
            TurnClaim::Granted { lease, .. } => lease,
            other => panic!("not granted: {other:?}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_lease_that_ended_with_nobody_else_wanting_the_turn_is_claimed_again() {
        let rig = Rig::start().await;
        let (client, token, machine) = rig.machine(1).await;
        let task = TaskId::from_uuid(Uuid::from_u128(7));
        let lease = claimed(&client, &token, task).await;
        rig.let_leases_run_out().await;
        let (lost, mut heard) = mpsc::unbounded_channel();
        let number = Arc::new(AtomicU64::new(lease));

        let renewing = tokio::spawn(renew(
            client.clone(),
            token.clone(),
            (task, Arc::clone(&number)),
            EVERY,
            lost_into(lost),
        ));
        // Long enough for it to find the lease gone, claim, and renew twice.
        sleep(EVERY * 15).await;

        assert!(heard.try_recv().is_err(), "the turn was stopped");
        // The lease it lets go of now is the new one.
        assert_ne!(number.load(Ordering::SeqCst), lease);
        let turns = client.turns(&token).await.unwrap().turns;
        assert!(
            turns
                .iter()
                .any(|turn| turn.task == task.uuid() && turn.machine == machine),
            "{turns:?}"
        );
        renewing.abort();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_lease_that_ended_while_another_machine_took_the_turn_stops_the_turn() {
        let rig = Rig::start().await;
        let (client, token, _) = rig.machine(1).await;
        let (other_client, other_token, other) = rig.machine(2).await;
        let task = TaskId::from_uuid(Uuid::from_u128(7));
        let lease = claimed(&client, &token, task).await;
        rig.let_leases_run_out().await;
        claimed(&other_client, &other_token, task).await;
        let (lost, mut heard) = mpsc::unbounded_channel();

        let renewing = tokio::spawn(renew(
            client.clone(),
            token.clone(),
            (task, Arc::new(AtomicU64::new(lease))),
            EVERY,
            lost_into(lost),
        ));

        let holder = timeout(Duration::from_secs(10), heard.recv())
            .await
            .expect("the turn to be lost in time")
            .unwrap();
        assert_eq!(holder.machine, other);
        assert_eq!(holder.name, "machine 2");
        // It says so once and stops renewing.
        renewing.await.unwrap();
    }
}
