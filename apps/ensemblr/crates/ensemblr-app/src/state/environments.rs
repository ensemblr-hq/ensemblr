//! The app's connections, one per Environment (phase 19, ADR 0189): the
//! own Environment's, on this Machine, and one for each saved one the app
//! reaches over SSH. Each has its own client, its own [`Store`] and its own
//! pump; nothing about an Environment that can't be reached is kept.

use std::sync::Arc;

use ensemblr_client::{Client, DaemonStatus, Dial, Older, WebHost};
use ensemblr_core::EnvironmentId;
use gpui::Task;

pub(crate) mod add;
pub(crate) mod askpass;
pub(crate) mod copy;
pub(crate) mod list;
#[cfg(test)]
mod manage_tests;
pub(crate) mod saved;

use crate::model::Connection;
use crate::model::daemon_down::DaemonDown;
use crate::model::environment::{Reach, UNKNOWN};
use crate::model::workspaces::Store;

/// Which of the app's connections a feed came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Slot {
    /// The own Environment's.
    Own,
    /// The saved Environment at this place in the list.
    Other(usize),
}

/// One Environment's connection.
#[derive(Default)]
pub(crate) struct EnvironmentConn {
    /// `None` until its daemon first answers (the own one's, for a start;
    /// a saved one's id is the saved entry's).
    pub id: Option<EnvironmentId>,
    /// How the app reaches it.
    pub reach: Reach,
    /// Its Machine's name, when it last answered.
    pub name: Option<String>,
    /// The client, once connected.
    pub client: Option<Client>,
    /// What its daemon said about itself on the last connect.
    pub status: Option<DaemonStatus>,
    /// Where the connection stands.
    pub connection: Connection,
    /// Why it isn't Ready.
    pub down: DaemonDown,
    /// The last lines of the log, while `down` points at one.
    pub down_log: Vec<String>,
    /// Which side is older, when the versions don't match.
    pub older: Option<Older>,
    /// What the last failed dial said, in words and verbatim: the greyed
    /// row's details.
    pub failure: Option<add::Failure>,
    /// The Environment this one turned out to be the same as: its entry
    /// folds nothing.
    pub duplicate_of: Option<EnvironmentId>,
    /// Every summary it holds.
    pub store: Store,
    /// The latest browser lookup outcome for this connection, if conclusive.
    pub web_host: Option<WebHost>,
    /// This connection's browser lookup, cancelled when the entry is removed or replaced.
    pub web_host_lookup: Option<Task<()>>,
    /// The pump that follows it.
    pub pump: Option<Task<()>>,
    /// How a saved Environment is dialed; the own one starts its daemon
    /// instead.
    pub dial: Option<Arc<dyn Dial>>,
}

impl EnvironmentConn {
    /// A connection to a saved Environment, not yet dialed.
    pub(crate) fn saved(id: EnvironmentId, name: String, reach: Reach) -> Self {
        Self {
            id: Some(id),
            reach,
            name: Some(name),
            ..Self::default()
        }
    }

    /// Whether it follows its daemon and may be asked things.
    pub(crate) fn is_ready(&self) -> bool {
        self.connection == Connection::Ready && self.duplicate_of.is_none()
    }
}

/// Every Environment the app is connected to, or tries to be.
#[derive(Default)]
pub(crate) struct Environments {
    /// This Machine's.
    pub own: EnvironmentConn,
    /// The saved ones, in `environments.json`'s order.
    pub others: Vec<EnvironmentConn>,
}

impl Environments {
    /// The connection `slot` names.
    pub(crate) fn slot(&self, slot: Slot) -> Option<&EnvironmentConn> {
        match slot {
            Slot::Own => Some(&self.own),
            Slot::Other(at) => self.others.get(at),
        }
    }

    /// The slot of the connection that is `env`.
    pub(crate) fn slot_of(&self, env: EnvironmentId) -> Option<Slot> {
        self.all()
            .find(|(_, conn)| conn.id.unwrap_or(UNKNOWN) == env && conn.duplicate_of.is_none())
            .map(|(slot, _)| slot)
    }

    /// The connection `slot` names, to change.
    pub(crate) fn slot_mut(&mut self, slot: Slot) -> Option<&mut EnvironmentConn> {
        match slot {
            Slot::Own => Some(&mut self.own),
            Slot::Other(at) => self.others.get_mut(at),
        }
    }

    /// Every connection with its slot, the own one first.
    pub(crate) fn all(&self) -> impl Iterator<Item = (Slot, &EnvironmentConn)> {
        std::iter::once((Slot::Own, &self.own)).chain(
            self.others
                .iter()
                .enumerate()
                .map(|(at, conn)| (Slot::Other(at), conn)),
        )
    }

    /// The own Environment's id, once its daemon has said it.
    #[cfg(test)]
    pub(crate) const fn own_id(&self) -> Option<EnvironmentId> {
        self.own.id
    }

    /// The own Environment's id for keying: [`UNKNOWN`] before it is.
    pub(crate) fn own_key(&self) -> EnvironmentId {
        self.own.id.unwrap_or(UNKNOWN)
    }

    /// The connection of `env`.
    pub(crate) fn get(&self, env: EnvironmentId) -> Option<&EnvironmentConn> {
        self.all()
            .map(|(_, conn)| conn)
            .find(|conn| conn.id.unwrap_or(UNKNOWN) == env && conn.duplicate_of.is_none())
    }

    /// `env`'s client, while it is connected.
    pub(crate) fn client(&self, env: EnvironmentId) -> Option<&Client> {
        self.get(env).and_then(|conn| conn.client.as_ref())
    }

    /// The Environments that follow their daemons.
    pub(crate) fn ready(&self) -> impl Iterator<Item = &EnvironmentConn> {
        self.all()
            .map(|(_, conn)| conn)
            .filter(|conn| conn.is_ready())
    }

    /// Every Ready Environment's client, for what follows each Machine's own
    /// feed, as the compute queue's panel does.
    pub(crate) fn ready_clients(&self) -> impl Iterator<Item = (EnvironmentId, &Client)> {
        self.ready()
            .filter_map(|conn| Some((conn.id.unwrap_or(UNKNOWN), conn.client.as_ref()?)))
    }

    /// Every Ready Environment's Store, for the sidebar, the Board, the tray
    /// and notifications.
    pub(crate) fn stores(&self) -> impl Iterator<Item = (EnvironmentId, &Store)> {
        self.ready()
            .map(|conn| (conn.id.unwrap_or(UNKNOWN), &conn.store))
    }

    /// Takes what `slot`'s daemon said about itself. The own Environment
    /// wins a clash of ids, and among saved ones the earlier does: the
    /// other entry is the same Environment seen twice (two routes to one
    /// Machine), and folds nothing. A saved entry whose daemon answers
    /// another id otherwise adopts it: the Machine was reinstalled.
    pub(crate) fn identify(&mut self, slot: Slot, status: DaemonStatus) {
        let id = status.environment;
        let seen_before = self.all().find_map(|(other, conn)| {
            let first = other == Slot::Own || other < slot;
            (other != slot && first && conn.duplicate_of.is_none() && conn.id == Some(id))
                .then_some(id)
        });
        let Some(conn) = self.slot_mut(slot) else {
            return;
        };
        conn.duplicate_of = seen_before;
        conn.name = Some(status.machine.clone());
        conn.id = Some(id);
        conn.status = Some(status);
        if seen_before.is_some() {
            if let Some(conn) = self.slot_mut(slot) {
                conn.client = None;
                conn.store = Store::default();
            }
            return;
        }
        // This slot keeps `id`: every later saved entry holding it is the same
        // Environment seen twice, whatever order the answers came in.
        for (at, conn) in self.others.iter_mut().enumerate() {
            if Slot::Other(at) > slot && conn.id == Some(id) && conn.duplicate_of.is_none() {
                conn.duplicate_of = Some(id);
                conn.client = None;
                conn.store = Store::default();
            }
        }
    }

    /// The saved entries after `index` demoted as twins of `id`.
    pub(crate) fn twins_after(&self, index: usize, id: EnvironmentId) -> Vec<Slot> {
        (self.others.iter().enumerate())
            .filter(|(at, conn)| *at > index && conn.duplicate_of == Some(id))
            .map(|(at, _)| Slot::Other(at))
            .collect()
    }

    /// The Environment whose Store holds `workspace`: ids are UUID v7, so
    /// one does, except after a Move, when the Environment it left holds
    /// an archived copy: the live one is the Workspace's.
    pub(crate) fn holding(&self, workspace: ensemblr_core::WorkspaceId) -> Option<EnvironmentId> {
        let holders = || {
            self.all()
                .filter(|(_, conn)| conn.duplicate_of.is_none())
                .filter(|(_, conn)| conn.store.workspace(workspace).is_some())
        };
        holders()
            .find(|(_, conn)| {
                conn.store
                    .workspace(workspace)
                    .is_some_and(|summary| summary.lifecycle == ensemblr_core::Lifecycle::Live)
            })
            .or_else(|| holders().next())
            .map(|(_, conn)| conn.id.unwrap_or(UNKNOWN))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::paths::Places;
    use ensemblr_core::product::Product;

    use super::*;
    use crate::model::Connection;
    use crate::model::environment::Reach;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn status(id: EnvironmentId, machine: &str) -> DaemonStatus {
        DaemonStatus {
            product: Product::built(),
            version: "0".to_owned(),
            pid: 1,
            places: Places::under(std::path::Path::new("/tmp/none")),
            environment: id,
            machine: machine.to_owned(),
            home: "/home/x".into(),
            addresses: Vec::new(),
        }
    }

    fn saved(n: u128) -> EnvironmentConn {
        EnvironmentConn::saved(env(n), format!("saved {n}"), Reach::default())
    }

    fn two() -> Environments {
        Environments {
            own: EnvironmentConn::default(),
            others: vec![saved(2), saved(3)],
        }
    }

    #[test]
    fn the_own_environment_is_keyed_by_a_placeholder_until_it_answers() {
        let mut all = two();
        assert_eq!(all.own_id(), None);
        assert_eq!(all.own_key(), UNKNOWN);
        all.identify(Slot::Own, status(env(1), "this mac"));
        assert_eq!(all.own_id(), Some(env(1)));
        assert_eq!(all.own_key(), env(1));
        assert_eq!(all.own.name.as_deref(), Some("this mac"));
    }

    #[test]
    fn a_saved_entry_that_is_the_own_environment_folds_nothing() {
        let mut all = two();
        all.identify(Slot::Own, status(env(1), "here"));
        all.identify(Slot::Other(0), status(env(1), "here, over ssh"));
        assert_eq!(all.others[0].duplicate_of, Some(env(1)));
        assert!(all.others[1].duplicate_of.is_none());
        assert!(
            all.get(env(1))
                .is_some_and(|conn| conn.duplicate_of.is_none())
        );
    }

    #[test]
    fn the_own_answer_after_a_saved_one_still_wins_the_clash() {
        let mut all = two();
        all.identify(Slot::Other(1), status(env(1), "twice"));
        all.identify(Slot::Own, status(env(1), "here"));
        assert_eq!(all.others[1].duplicate_of, Some(env(1)));
    }

    #[test]
    fn of_two_saved_entries_for_one_environment_the_first_is_kept() {
        let mut all = two();
        all.identify(Slot::Other(0), status(env(9), "box"));
        all.identify(Slot::Other(1), status(env(9), "box again"));
        assert!(all.others[0].duplicate_of.is_none());
        assert_eq!(all.others[1].duplicate_of, Some(env(9)));
    }

    #[test]
    fn the_earlier_saved_entry_answering_second_still_keeps_the_environment() {
        let mut all = two();
        all.identify(Slot::Other(1), status(env(9), "box again"));
        all.identify(Slot::Other(0), status(env(9), "box"));
        assert!(all.others[0].duplicate_of.is_none());
        assert_eq!(all.others[1].duplicate_of, Some(env(9)));
    }

    #[test]
    fn a_twin_demoted_for_an_entry_edited_away_is_found_and_keeps_the_id_when_it_answers_again() {
        let mut all = two();
        all.identify(Slot::Other(0), status(env(9), "box"));
        all.identify(Slot::Other(1), status(env(9), "box again"));
        // The first entry is edited into a route to another Machine.
        all.others[0] = saved(4);
        assert_eq!(all.twins_after(0, env(9)), [Slot::Other(1)]);
        assert_eq!(all.twins_after(1, env(9)), []);
        // Its fresh pump answers: it is no one's twin now.
        all.identify(Slot::Other(1), status(env(9), "box again"));
        assert!(all.others[1].duplicate_of.is_none());
        assert_eq!(all.slot_of(env(9)), Some(Slot::Other(1)));
    }

    #[test]
    fn a_reinstalled_machine_adopts_its_new_id_and_name() {
        let mut all = two();
        all.identify(Slot::Other(0), status(env(7), "renamed"));
        assert_eq!(all.others[0].id, Some(env(7)));
        assert_eq!(all.others[0].name.as_deref(), Some("renamed"));
        assert!(all.others[0].duplicate_of.is_none());
    }

    #[test]
    fn only_ready_environments_have_their_stores_listed_and_each_holds_its_own_workspaces() {
        let mut all = two();
        all.identify(Slot::Own, status(env(1), "here"));
        for conn in all.others.iter_mut().chain([&mut all.own]) {
            conn.connection = Connection::Ready;
        }
        all.others[1].connection = Connection::Unreachable;
        all.own
            .store
            .apply(ensemblr_client::WorkspacesEvent::ProjectChanged(project(
                1, "a",
            )));
        all.own
            .store
            .apply(ensemblr_client::WorkspacesEvent::WorkspaceChanged(
                workspace(1, 1, "one"),
            ));
        all.others[0]
            .store
            .apply(ensemblr_client::WorkspacesEvent::WorkspaceChanged(
                workspace(2, 2, "two"),
            ));
        let listed: Vec<EnvironmentId> = all.stores().map(|(env, _)| env).collect();
        assert_eq!(listed, [env(1), env(2)]);
        assert_eq!(all.holding(workspace_id(1)), Some(env(1)));
        assert_eq!(all.holding(workspace_id(2)), Some(env(2)));
        assert_eq!(all.holding(workspace_id(3)), None);
    }
}
