//! Each Workspace's sync as its events say ([`ensemblr_core::sync::fold`]),
//! kept between reads. A read first asks the log which Workspace Subjects
//! got events since the last (`position` only grows), and folds those
//! again from their first event, in log order, so another Machine's event
//! that sorts before this Machine's newer ones still counts. Nothing new:
//! one indexed `max`.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use ensemblr_core::events::{self, WorkspaceEvent};
use ensemblr_core::sync::{SyncEvent, WorkspaceSync, fold};
use ensemblr_core::{MachineId, WorkspaceId};
use ensemblr_event::{Recorded, Subject};
use ensemblr_log::{Subjects, Table};
use rusqlite::{Connection, OptionalExtension as _, params};

use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

/// How many events a page of a Subject's fold reads.
const PAGE: usize = 512;

/// A Workspace's sync, with what the lease reads beside it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Folded {
    /// Whether any event names the Workspace.
    pub(crate) known: bool,
    /// The fold.
    pub(crate) sync: WorkspaceSync,
    /// The Machine whose events made the Workspace: its owner's.
    pub(crate) created_by: Option<MachineId>,
    /// The Machine that took the lease after the newest part, if one did.
    pub(crate) taken_after_latest: Option<MachineId>,
    /// When each of `sync.orphans` was kept, in milliseconds since the
    /// Unix epoch.
    pub(crate) orphaned_at: Vec<i64>,
    /// Machines' names, as their Hand-overs gave them.
    pub(crate) names: BTreeMap<MachineId, String>,
}

impl Folded {
    /// `self` after `event`, which `recorded` holds.
    fn add(&mut self, recorded: &Recorded<String>, event: &WorkspaceEvent) {
        self.known = true;
        let sync = match event {
            WorkspaceEvent::Created { .. } => {
                self.created_by.get_or_insert(recorded.id.machine);
                return;
            }
            WorkspaceEvent::Sync(sync) => sync,
            _ => return,
        };
        match sync {
            SyncEvent::BundleStored { .. } | SyncEvent::WorkspaceReleased { .. } => {
                self.taken_after_latest = None;
            }
            SyncEvent::LeaseTaken { machine, .. } => self.taken_after_latest = Some(*machine),
            SyncEvent::HandOverAsked { machine, name, .. } => {
                self.names.insert(*machine, name.clone());
            }
            SyncEvent::OrphanKept { .. } => self
                .orphaned_at
                .push(i64::try_from(recorded.at.wall_millis()).unwrap_or(i64::MAX)),
            _ => {}
        }
        self.sync = fold(std::mem::take(&mut self.sync), recorded.id, sync);
    }
}

/// Every Workspace's [`Folded`], and how far the log was read.
#[derive(Debug)]
pub(crate) struct Folds {
    table: Table,
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// The last `position` read.
    through: i64,
    /// This Machine's stream, once read.
    stream: Option<MachineId>,
    workspaces: HashMap<WorkspaceId, Folded>,
}

impl Default for Folds {
    fn default() -> Self {
        Self {
            table: Table::new(Subjects::Tagged {
                known: &events::KINDS,
            }),
            inner: Mutex::default(),
        }
    }
}

impl Folds {
    /// `workspace`'s sync as its events say now.
    pub(crate) fn of(&self, shared: &Shared, workspace: WorkspaceId) -> Folded {
        self.refresh(shared);
        lock(&self.inner)
            .workspaces
            .get(&workspace)
            .cloned()
            .unwrap_or_default()
    }

    /// Every Workspace any event names, with its sync.
    pub(crate) fn all(&self, shared: &Shared) -> Vec<(WorkspaceId, Folded)> {
        self.refresh(shared);
        let inner = lock(&self.inner);
        let mut all: Vec<_> = inner
            .workspaces
            .iter()
            .map(|(id, folded)| (*id, folded.clone()))
            .collect();
        all.sort_unstable_by_key(|(id, _)| *id);
        all
    }

    /// The Machine id this Machine's own events carry.
    pub(crate) fn stream(&self, shared: &Shared) -> Option<MachineId> {
        if let Some(stream) = lock(&self.inner).stream {
            return Some(stream);
        }
        let read = shared
            .state
            .store()
            .read(|connection| Ok(ensemblr_log::machine_id(connection)?));
        match read {
            Ok(stream) => {
                lock(&self.inner).stream = Some(stream);
                Some(stream)
            }
            Err(error) => {
                tracing::error!(%error, "couldn't read this Machine's id");
                None
            }
        }
    }

    /// Folds again each Workspace that got an event since the last read.
    fn refresh(&self, shared: &Shared) {
        let store = shared.state.store();
        let mut inner = lock(&self.inner);
        let read = store.read(|connection| {
            let Some((through, touched)) = touched(connection, inner.through)? else {
                return Ok(());
            };
            for workspace in touched {
                let folded = self.fold_one(connection, workspace)?;
                inner.workspaces.insert(workspace, folded);
            }
            inner.through = through;
            Ok(())
        });
        if let Err(error) = read {
            tracing::error!(%error, "couldn't fold the Workspaces' sync");
        }
    }

    /// `workspace`'s events, folded from the first.
    fn fold_one(
        &self,
        connection: &Connection,
        workspace: WorkspaceId,
    ) -> Result<Folded, StoreError> {
        let subject = Subject {
            kind: events::WORKSPACE,
            id: workspace.uuid(),
        };
        let mut folded = Folded::default();
        let mut after = None;
        loop {
            let page = self
                .table
                .subject_events(connection, subject, after, PAGE)?;
            for recorded in &page {
                match ensemblr_event::from_json::<WorkspaceEvent>(&recorded.payload) {
                    Ok(event) => folded.add(recorded, &event),
                    Err(error) => {
                        tracing::warn!(%error, %workspace, "skipping an unreadable Workspace event");
                    }
                }
            }
            match page.last() {
                Some(last) if page.len() == PAGE => after = Some((last.at, last.id)),
                _ => return Ok(folded),
            }
        }
    }
}

/// The newest `position`, and the Workspaces with an event after
/// `through`; `None` when nothing came since.
fn touched(
    connection: &Connection,
    through: i64,
) -> Result<Option<(i64, Vec<WorkspaceId>)>, StoreError> {
    let newest: Option<i64> = connection
        .query_row("SELECT max(position) FROM events", [], |row| row.get(0))
        .optional()?
        .flatten();
    let Some(newest) = newest.filter(|newest| *newest > through) else {
        return Ok(None);
    };
    let mut statement = connection.prepare_cached(
        "SELECT DISTINCT subject FROM events
         WHERE position > ?1 AND position <= ?2 AND subject_kind = ?3",
    )?;
    let subjects = statement.query_map(
        params![through, newest, events::WORKSPACE.as_str()],
        |row| row.get::<_, Vec<u8>>(0),
    )?;
    let mut touched = Vec::new();
    for subject in subjects {
        if let Ok(id) = uuid::Uuid::from_slice(&subject?) {
            touched.push(WorkspaceId::from_uuid(id));
        }
    }
    Ok(Some((newest, touched)))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ensemblr_core::paths::Places;
    use ensemblr_core::sync::{BundleRecord, GitOid, SyncEvent};
    use ensemblr_core::{BranchName, MachineId, WorkspaceId};

    use crate::config::Config;
    use crate::lease::host::{Daemon, Host as _};
    use crate::shared::Shared;

    fn machine(n: u128) -> MachineId {
        MachineId::from_uuid(uuid::Uuid::from_u128(n))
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

    #[tokio::test]
    async fn a_workspaces_sync_is_folded_again_once_it_gets_an_event() {
        let top = tempfile::tempdir().unwrap();
        let shared = Shared::open(Config {
            harnesses: false,
            ..Config::new(Places::under(&top.path().join("dirs")))
        })
        .unwrap();
        let host = Daemon(Arc::clone(&shared));
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
        assert!(!host.folded(workspace).known);

        host.record(
            workspace,
            SyncEvent::HandOverAsked {
                machine: machine(2),
                name: "brahms (Ensemblr)".to_owned(),
                stop: false,
            },
        );
        let asked = host.folded(workspace);
        assert!(asked.known);
        assert_eq!(
            asked.sync.wanted_by.map(|ask| ask.machine),
            Some(machine(2))
        );
        assert_eq!(asked.names[&machine(2)], "brahms (Ensemblr)");

        host.record(
            workspace,
            SyncEvent::OrphanKept {
                machine: machine(2),
                name: "refs/ensemblr/orphaned/x/y/z".to_owned(),
                bundle: part(),
            },
        );
        host.record(
            workspace,
            SyncEvent::WorkspaceReleased {
                to: Some(machine(2)),
                bundle: part(),
            },
        );
        let released = host.folded(workspace);
        assert_eq!(released.sync.wanted_by, None);
        assert_eq!(released.orphaned_at.len(), 1);
        assert_eq!(released.taken_after_latest, None);
        assert_eq!(
            released.sync.latest.map(|latest| latest.event.machine),
            host.stream()
        );

        host.record(
            workspace,
            SyncEvent::LeaseTaken {
                machine: machine(2),
                cut_off: None,
            },
        );
        assert_eq!(host.folded(workspace).taken_after_latest, Some(machine(2)));
        shared.close();
    }
}
