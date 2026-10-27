//! The lease machine on a fake port and a fake daemon, with a paused clock
//! (the plan's §4.3): claim, renewal, a Hand-over waiting on a busy
//! holder and its release order, "Stop it and move here", a lost lease, a
//! server out of reach, a restart, two askers, a stale Hand-over, a
//! message parked until the lease comes, Keep it there, a failed restore.

use std::collections::VecDeque;
use std::future::ready;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::message::Message;
use ensemblr_core::sync::{
    BundleRecord, GitOid, HandOver, StoredBundle, SyncEvent, WorkspaceSync, fold,
};
use ensemblr_core::{BranchName, MachineId, SessionId, WorkspaceId};
use ensemblr_event::{BlobRef, EventId};
use ensemblr_protocol::{Busy, Failure, Response, SyncFailure, SyncStatus};

use super::{Phase, Table, ask, guard, keep_it_there, started};
use crate::handover::{Applied, HandoverError, PartReason};
use crate::lease::Folded;
use crate::lease::guard::{Change, Kind};
use crate::lease::host::Host;
use crate::sync::port::{Claim, Holder, SyncPort, SyncProblem};

/// Something the machine asked of the fakes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::large_enum_variant, reason = "a test's record of calls")]
enum Call {
    Claim,
    Renew(u64),
    Release(u64),
    Round,
    StorePart(PartReason),
    Apply,
    KeepOrphan,
    StopWork,
    Record(SyncEvent),
    SetHeld(Option<u64>),
    Park,
    DropParked,
    Replay,
}

/// What the fakes answer, and what they were asked.
#[derive(Debug, Default)]
struct World {
    calls: Vec<Call>,
    claims: VecDeque<Result<Claim, SyncProblem>>,
    renewals: VecDeque<Result<Claim, SyncProblem>>,
    folded: Folded,
    busy: Vec<Busy>,
    held: Vec<(WorkspaceId, u64)>,
    part: Option<BundleRecord>,
    apply_fails: bool,
}

#[derive(Debug, Clone)]
struct Fake {
    world: Arc<Mutex<World>>,
    port: Arc<Port>,
    table: Arc<Table>,
}

#[derive(Debug)]
struct Port {
    world: Arc<Mutex<World>>,
}

impl Fake {
    fn new() -> Self {
        let world = Arc::new(Mutex::new(World::default()));
        Self {
            port: Arc::new(Port {
                world: Arc::clone(&world),
            }),
            world,
            table: Arc::new(Table::default()),
        }
    }

    fn world(&self) -> std::sync::MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    fn call(&self, call: Call) {
        self.world().calls.push(call);
    }

    fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut self.world().calls)
    }
}

impl SyncPort for Port {
    fn round(&self, _within: Duration) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        self.world.lock().unwrap().calls.push(Call::Round);
        ready(Ok(()))
    }

    fn claim(
        &self,
        _workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        let mut world = self.world.lock().unwrap();
        world.calls.push(Call::Claim);
        ready(world.claims.pop_front().unwrap_or(Ok(Claim::Taken {
            holder: holder(ELSEWHERE),
        })))
    }

    fn renew(
        &self,
        _workspace: WorkspaceId,
        lease: u64,
    ) -> impl Future<Output = Result<Claim, SyncProblem>> + Send {
        let mut world = self.world.lock().unwrap();
        world.calls.push(Call::Renew(lease));
        ready(world.renewals.pop_front().unwrap_or(Ok(Claim::Granted {
            lease,
            cut_off: None,
        })))
    }

    fn release(
        &self,
        _workspace: WorkspaceId,
        lease: u64,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        self.world.lock().unwrap().calls.push(Call::Release(lease));
        ready(Ok(()))
    }

    fn upload(
        &self,
        _files: &[&Path],
    ) -> impl Future<Output = Result<Vec<BlobRef>, SyncProblem>> + Send {
        ready(Ok(Vec::new()))
    }

    fn download(
        &self,
        _blob: &BlobRef,
        _to: &Path,
    ) -> impl Future<Output = Result<(), SyncProblem>> + Send {
        ready(Ok(()))
    }

    fn max_file(&self) -> u64 {
        1 << 20
    }

    fn status(&self) -> SyncStatus {
        SyncStatus::Synced { at: 0 }
    }

    fn this_machine(&self) -> Option<MachineId> {
        Some(machine(ME))
    }

    fn others(&self) -> bool {
        true
    }
}

impl Host for Fake {
    fn port(&self) -> &impl SyncPort {
        &*self.port
    }

    fn table(&self) -> &Table {
        &self.table
    }

    fn stream(&self) -> Option<MachineId> {
        Some(machine(MY_STREAM))
    }

    fn name(&self) -> String {
        "bach (Ensemblr)".to_owned()
    }

    fn folded(&self, _workspace: WorkspaceId) -> Folded {
        self.world().folded.clone()
    }

    fn record(&self, _workspace: WorkspaceId, event: SyncEvent) {
        self.call(Call::Record(event));
    }

    fn busy(&self, _workspace: WorkspaceId) -> impl Future<Output = Vec<Busy>> + Send {
        ready(self.world().busy.clone())
    }

    fn stop_work(&self, _workspace: WorkspaceId) -> impl Future<Output = ()> + Send {
        let mut world = self.world();
        world.calls.push(Call::StopWork);
        world.busy.clear();
        ready(())
    }

    fn store_part(
        &self,
        _workspace: WorkspaceId,
        reason: PartReason,
    ) -> impl Future<Output = Result<Option<BundleRecord>, HandoverError>> + Send {
        let mut world = self.world();
        world.calls.push(Call::StorePart(reason));
        ready(Ok(world.part.clone()))
    }

    fn apply_latest(
        &self,
        _workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Applied, HandoverError>> + Send {
        let mut world = self.world();
        world.calls.push(Call::Apply);
        ready(if world.apply_fails {
            Err(HandoverError::BaseMissing("a".repeat(40)))
        } else {
            Ok(Applied {
                bundle: None,
                orphaned: None,
            })
        })
    }

    fn keep_orphan(
        &self,
        _workspace: WorkspaceId,
    ) -> impl Future<Output = Result<Option<String>, HandoverError>> + Send {
        self.call(Call::KeepOrphan);
        ready(Ok(None))
    }

    fn held(&self) -> Vec<(WorkspaceId, u64)> {
        self.world().held.clone()
    }

    fn set_held(&self, _workspace: WorkspaceId, lease: Option<u64>) {
        self.call(Call::SetHeld(lease));
    }

    fn park(
        &self,
        _workspace: WorkspaceId,
        _session: SessionId,
        _message: &Message,
    ) -> Result<(), Failure> {
        self.call(Call::Park);
        Ok(())
    }

    fn drop_parked(&self, _workspace: WorkspaceId) -> usize {
        self.call(Call::DropParked);
        1
    }

    fn replay(&self, _workspace: WorkspaceId) -> impl Future<Output = ()> + Send {
        self.call(Call::Replay);
        ready(())
    }

    fn changed(&self) {}

    fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        tokio::spawn(task);
    }
}

const ME: u128 = 1;
const MY_STREAM: u128 = 11;
const ELSEWHERE: u128 = 2;
const THIRD: u128 = 3;

fn machine(n: u128) -> MachineId {
    MachineId::from_uuid(uuid::Uuid::from_u128(n))
}

fn holder(n: u128) -> Holder {
    Holder {
        machine: machine(n),
        name: format!("machine {n}"),
        email: None,
    }
}

fn workspace() -> WorkspaceId {
    WorkspaceId::from_uuid(uuid::Uuid::from_u128(100))
}

fn other() -> Change {
    Change {
        workspace: workspace(),
        kind: Kind::Other,
    }
}

fn message() -> Change {
    Change {
        workspace: workspace(),
        kind: Kind::Message {
            session: SessionId::from_uuid(uuid::Uuid::from_u128(200)),
            message: Message {
                text: "carry on".to_owned(),
                tokens: Vec::new(),
                tray: Vec::new(),
            },
        },
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a scripted answer of the port's")]
fn granted(lease: u64) -> Result<Claim, SyncProblem> {
    Ok(Claim::Granted {
        lease,
        cut_off: None,
    })
}

fn part() -> BundleRecord {
    BundleRecord {
        part: 0,
        head: GitOid::parse(&"a".repeat(40)).unwrap(),
        branch: BranchName::new("octocat/poulenc").unwrap(),
        base: None,
        wip: GitOid::parse(&"b".repeat(40)).unwrap(),
        prerequisites: Vec::new(),
        refs: Vec::new(),
        chunks: Vec::new(),
        size: 0,
    }
}

fn asked_by(n: u128, stop: bool) -> HandOver {
    HandOver {
        event: EventId {
            machine: machine(n + 10),
            sequence: 4,
        },
        machine: machine(n),
        name: format!("machine {n}"),
        stop,
    }
}

/// Lets every task that can run, run.
async fn settle() {
    for _ in 0..64 {
        tokio::task::yield_now().await;
    }
}

/// `fake` holding the Workspace under lease 7.
async fn holding(fake: &Fake) {
    fake.world().claims.push_back(granted(7));
    assert_eq!(guard(fake, other()).await, None);
    settle().await;
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Held { lease: 7 })
    );
    fake.calls();
}

fn position(calls: &[Call], call: &Call) -> usize {
    calls
        .iter()
        .position(|made| made == call)
        .unwrap_or_else(|| panic!("{call:?} wasn't made: {calls:?}"))
}

#[tokio::test(start_paused = true)]
async fn a_first_change_claims_the_lease_and_it_is_renewed_every_thirty_seconds() {
    let fake = Fake::new();
    fake.world().claims.push_back(granted(7));

    assert_eq!(guard(&fake, other()).await, None);
    settle().await;
    let calls = fake.calls();
    assert_eq!(
        calls,
        [
            Call::Claim,
            Call::Record(SyncEvent::LeaseTaken {
                machine: machine(ME),
                cut_off: None
            }),
            Call::SetHeld(Some(7)),
        ]
    );

    tokio::time::sleep(Duration::from_secs(31)).await;
    settle().await;
    assert_eq!(fake.calls(), [Call::Renew(7)]);
    tokio::time::sleep(Duration::from_secs(30)).await;
    settle().await;
    assert_eq!(fake.calls(), [Call::Renew(7)]);
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Held { lease: 7 })
    );
}

#[tokio::test(start_paused = true)]
async fn a_hand_over_waits_while_the_holder_is_busy_then_releases_after_its_events_went_up() {
    let fake = Fake::new();
    holding(&fake).await;
    {
        let mut world = fake.world();
        world.folded.sync.wanted_by = Some(asked_by(ELSEWHERE, false));
        world.folded.sync.latest = Some(StoredBundle {
            event: asked_by(ME, false).event,
            record: part(),
            released: false,
        });
        world.busy = vec![Busy::Turn {
            session: SessionId::from_uuid(uuid::Uuid::from_u128(200)),
        }];
    }
    fake.table.wake(workspace());
    settle().await;
    assert!(
        !fake
            .calls()
            .iter()
            .any(|call| matches!(call, Call::StorePart(_))),
        "a busy holder doesn't release"
    );

    fake.world().busy.clear();
    tokio::time::sleep(Duration::from_secs(3)).await;
    settle().await;

    let calls = fake.calls();
    let stored = position(&calls, &Call::StorePart(PartReason::Release));
    let released = position(
        &calls,
        &Call::Record(SyncEvent::WorkspaceReleased {
            to: Some(machine(ELSEWHERE)),
            bundle: part(),
        }),
    );
    let pushed = position(&calls, &Call::Round);
    let deleted = position(&calls, &Call::Release(7));
    assert!(
        stored < released && released < pushed && pushed < deleted,
        "{calls:?}"
    );
    assert!(calls.contains(&Call::SetHeld(None)));
    assert!(matches!(
        fake.table.phase(workspace()),
        Some(Phase::Elsewhere { holder }) if holder.machine == machine(ELSEWHERE)
    ));
}

#[tokio::test(start_paused = true)]
async fn stop_it_and_move_here_stops_the_holders_work_before_the_release() {
    let fake = Fake::new();
    holding(&fake).await;
    {
        let mut world = fake.world();
        world.folded.sync.wanted_by = Some(asked_by(ELSEWHERE, true));
        world.part = Some(part());
        world.busy = vec![Busy::RunScript {
            name: "dev".to_owned(),
        }];
    }
    fake.table.wake(workspace());
    settle().await;

    let calls = fake.calls();
    let stopped = position(&calls, &Call::StopWork);
    let stored = position(&calls, &Call::StorePart(PartReason::Release));
    assert!(stopped < stored, "{calls:?}");
    assert!(calls.contains(&Call::Release(7)));
}

#[tokio::test(start_paused = true)]
async fn a_lost_lease_stops_the_work_and_keeps_its_changes_as_an_orphaned_ref() {
    let fake = Fake::new();
    holding(&fake).await;
    fake.world().renewals.push_back(Ok(Claim::Lost));

    tokio::time::sleep(Duration::from_secs(31)).await;
    settle().await;

    let calls = fake.calls();
    assert_eq!(
        calls,
        [
            Call::Renew(7),
            Call::SetHeld(None),
            Call::StopWork,
            Call::KeepOrphan
        ]
    );
    assert_eq!(fake.table.phase(workspace()), None);
}

#[tokio::test(start_paused = true)]
async fn a_server_out_of_reach_for_twenty_seconds_shows_unsynced_until_it_answers_again() {
    let fake = Fake::new();
    holding(&fake).await;
    fake.world().renewals.extend([
        Err(SyncProblem::Offline),
        Err(SyncProblem::Offline),
        Err(SyncProblem::Offline),
    ]);
    let unreachable = || fake.table.snapshots()[&workspace()].unreachable;

    tokio::time::sleep(Duration::from_secs(41)).await;
    settle().await;
    assert!(!unreachable(), "ten seconds out of reach isn't twenty");
    tokio::time::sleep(Duration::from_secs(10)).await;
    settle().await;
    assert!(unreachable());

    tokio::time::sleep(Duration::from_secs(10)).await;
    settle().await;
    assert!(!unreachable());
    assert_eq!(
        fake.calls(),
        [
            Call::Renew(7),
            Call::Renew(7),
            Call::Renew(7),
            Call::Renew(7)
        ]
    );
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Held { lease: 7 })
    );
}

#[tokio::test(start_paused = true)]
async fn a_restart_claims_a_held_lease_again_and_one_taken_meanwhile_is_lost() {
    let fake = Fake::new();
    fake.world().held = vec![(workspace(), 7)];
    fake.world().claims.push_back(granted(7));
    started(&fake);
    settle().await;
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Held { lease: 7 })
    );
    assert_eq!(fake.calls(), [Call::Claim, Call::SetHeld(Some(7))]);

    let fake = Fake::new();
    fake.world().held = vec![(workspace(), 7)];
    fake.world().claims.push_back(Ok(Claim::Taken {
        holder: holder(ELSEWHERE),
    }));
    started(&fake);
    settle().await;
    assert_eq!(
        fake.calls(),
        [
            Call::Claim,
            Call::SetHeld(None),
            Call::StopWork,
            Call::KeepOrphan
        ]
    );
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Elsewhere {
            holder: holder(ELSEWHERE)
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_elsewhere_is_refused_and_a_message_parks_and_asks() {
    let fake = Fake::new();
    let refused = guard(&fake, other()).await;
    assert!(
        matches!(
            refused,
            Some(Err(Failure::Sync(SyncFailure::WorkspaceElsewhere { machine: ref view })))
                if view.id == machine(ELSEWHERE)
        ),
        "{refused:?}"
    );
    fake.calls();

    let parked = guard(&fake, message()).await;
    assert_eq!(
        parked,
        Some(Ok(Response::Sent {
            disposition: ensemblr_core::followup::Disposition::Queue
        }))
    );
    let calls = fake.calls();
    assert_eq!(calls[0], Call::Park);
    assert!(matches!(
        calls[1],
        Call::Record(SyncEvent::HandOverAsked { stop: false, .. })
    ));
    assert!(matches!(
        fake.table.phase(workspace()),
        Some(Phase::Asking { .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn the_asker_restores_the_workspace_once_granted_then_sends_what_was_parked() {
    let fake = Fake::new();
    fake.world().folded.sync.holder = Some(machine(ELSEWHERE));
    fake.world().claims.extend([
        Ok(Claim::Taken {
            holder: holder(ELSEWHERE),
        }),
        Ok(Claim::Taken {
            holder: holder(ELSEWHERE),
        }),
        granted(9),
    ]);
    guard(&fake, message()).await;
    settle().await;
    assert!(matches!(
        fake.table.phase(workspace()),
        Some(Phase::Asking { .. })
    ));

    // The holder's release arrives; the asker claims at its next retry.
    fake.world().folded.sync.holder = None;
    tokio::time::sleep(Duration::from_secs(31)).await;
    settle().await;

    let calls = fake.calls();
    let applied = position(&calls, &Call::Apply);
    let held = position(&calls, &Call::SetHeld(Some(9)));
    let replayed = position(&calls, &Call::Replay);
    assert!(applied < held && held < replayed, "{calls:?}");
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Held { lease: 9 })
    );
}

#[tokio::test(start_paused = true)]
async fn of_two_askers_the_one_that_lost_asks_the_new_holder() {
    let fake = Fake::new();
    fake.world().claims.extend([
        Ok(Claim::Taken {
            holder: holder(ELSEWHERE),
        }),
        Ok(Claim::Taken {
            holder: holder(THIRD),
        }),
    ]);
    guard(&fake, other()).await;
    ask(&fake, workspace(), false).unwrap();
    settle().await;

    let asks = fake
        .calls()
        .into_iter()
        .filter(|call| matches!(call, Call::Record(SyncEvent::HandOverAsked { .. })))
        .count();
    assert_eq!(asks, 2, "one ask of the first holder, one of the second");
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Asking {
            holder: Some(holder(THIRD)),
            stop: false
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_hand_over_asked_before_the_last_release_is_ignored() {
    let fake = Fake::new();
    holding(&fake).await;
    let ask = asked_by(ELSEWHERE, false);
    let sync = [
        SyncEvent::HandOverAsked {
            machine: ask.machine,
            name: ask.name.clone(),
            stop: false,
        },
        SyncEvent::WorkspaceReleased {
            to: Some(ask.machine),
            bundle: part(),
        },
    ]
    .iter()
    .fold(WorkspaceSync::default(), |state, event| {
        fold(state, ask.event, event)
    });
    fake.world().folded.sync = sync;

    fake.table.wake(workspace());
    tokio::time::sleep(Duration::from_secs(5)).await;
    settle().await;
    assert!(
        !fake
            .calls()
            .iter()
            .any(|call| matches!(call, Call::StorePart(_))),
        "a Hand-over the last release answered asks nothing"
    );
}

#[tokio::test(start_paused = true)]
async fn keep_it_there_stops_asking_and_drops_the_parked_messages() {
    let fake = Fake::new();
    guard(&fake, message()).await;
    settle().await;
    fake.calls();

    keep_it_there(&fake, workspace());
    assert_eq!(fake.calls(), [Call::DropParked]);
    assert_eq!(
        fake.table.phase(workspace()),
        Some(Phase::Elsewhere {
            holder: holder(ELSEWHERE)
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_restore_that_fails_gives_the_lease_back() {
    let fake = Fake::new();
    {
        let mut world = fake.world();
        world.apply_fails = true;
        world.claims.push_back(granted(5));
        world.folded.sync.latest = Some(StoredBundle {
            event: asked_by(ELSEWHERE, false).event,
            record: part(),
            released: true,
        });
    }
    let answer = guard(&fake, other()).await;
    assert_eq!(
        answer,
        Some(Err(Failure::WorkspaceBusy {
            workspace: workspace()
        })),
        "another Machine's newer part comes here first"
    );
    settle().await;

    let calls = fake.calls();
    assert!(calls.contains(&Call::Apply), "{calls:?}");
    assert!(calls.contains(&Call::Release(5)), "{calls:?}");
    assert_eq!(fake.table.phase(workspace()), None);
}
