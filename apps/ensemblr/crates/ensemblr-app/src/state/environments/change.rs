//! Changing the saved list: the pure edits of [`Environments`], and
//! [`AppState::change_environments`], which brings dials, pumps, the merged
//! Store, `environments.json` and the keyring in step with each.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ensemblr_client::FleetMember;
use ensemblr_core::EnvironmentId;
use gpui::Context;

use super::add::Failure;
use super::{EnvironmentConn, Environments, Slot, askpass, saved as file};
use crate::model::Connection;
use crate::model::environment::{Reach, SavedEnvironment};
use crate::model::fleet::{Plan, member_entry};
use crate::state::app::AppState;
use crate::strings::fleet as words;

/// The edits of the saved list. No I/O and no GPUI: each returns the places,
/// after the edit, of the entries whose route or standing changed. An entry
/// that must be dialed again has lost its pump.
impl Environments {
    /// Gives the entry of `saved`'s Environment, not a twin of it where there
    /// is another, its route, or appends one. Keeps the Fleet member it had
    /// when `saved` names none (ADR 0225).
    pub(super) fn put(&mut self, saved: &SavedEnvironment) -> Vec<usize> {
        let held = self
            .others
            .iter()
            .enumerate()
            .filter(|(_, conn)| conn.id == Some(saved.id))
            .min_by_key(|(_, conn)| conn.duplicate_of.is_some());
        let Some((at, member)) = held.map(|(at, conn)| (at, conn.reach.member().cloned())) else {
            let fresh = self.fresh(saved, self.others.len());
            self.others.push(fresh);
            return vec![self.others.len() - 1];
        };
        let fleet = saved.fleet.clone().or(member);
        self.replace(
            at,
            &SavedEnvironment {
                fleet,
                ..saved.clone()
            },
        )
    }

    /// Points the entry at `index` where `saved` says. Nothing for an index
    /// out of range.
    ///
    /// An entry that still leads to its own Environment keeps its Store,
    /// client and standing until the new connection answers. One pointed at
    /// another starts afresh, and the Environment it left passes to a twin.
    pub(super) fn replace(&mut self, index: usize, saved: &SavedEnvironment) -> Vec<usize> {
        let Some(entry) = self.others.get_mut(index) else {
            return Vec::new();
        };
        if entry.id == Some(saved.id) && entry.duplicate_of.is_none() {
            reroute(entry, saved);
            return vec![index];
        }
        let fresh = self.fresh(saved, index);
        let Some(entry) = self.others.get_mut(index) else {
            return Vec::new();
        };
        let old = std::mem::replace(entry, fresh);
        std::iter::once(index).chain(self.hand_over(old)).collect()
    }

    /// Removes the entry at `index`; a twin's Fleet member moves to the entry
    /// it repeats (ADR 0225). Nothing for an index out of range.
    pub(super) fn remove(&mut self, index: usize) -> Vec<usize> {
        if index >= self.others.len() {
            return Vec::new();
        }
        let removed = self.others.remove(index);
        let changed = if removed.duplicate_of.is_none() {
            self.hand_over(removed)
        } else {
            self.pass_member(&removed)
        };
        changed.into_iter().collect()
    }

    /// A not yet dialed entry for `saved`, to stand at place `at`. It starts as
    /// a twin when another entry that is none, the own one included, already
    /// holds its id: its empty Store would otherwise shadow that one's.
    fn fresh(&self, saved: &SavedEnvironment, at: usize) -> EnvironmentConn {
        let listed = self.all().any(|(slot, conn)| {
            slot != Slot::Other(at) && conn.duplicate_of.is_none() && conn.id == Some(saved.id)
        });
        EnvironmentConn {
            duplicate_of: listed.then_some(saved.id),
            ..EnvironmentConn::saved(saved.id, saved.name.clone(), saved.reach())
        }
    }

    /// Gives the Environment of `from`, an entry that left the list, to the
    /// first twin of it, with its Store, client and standing, and returns that
    /// twin's place. Nothing when `from` was a twin or has none.
    fn hand_over(&mut self, from: EnvironmentConn) -> Option<usize> {
        let id = from.id.filter(|_| from.duplicate_of.is_none())?;
        let (at, heir) = self
            .others
            .iter_mut()
            .enumerate()
            .find(|(_, conn)| conn.duplicate_of == Some(id))?;
        heir.duplicate_of = None;
        heir.pump = None;
        heir.failure = None;
        heir.older = None;
        heir.store = from.store;
        heir.client = from.client;
        heir.status = from.status;
        heir.connection = from.connection;
        Some(at)
    }

    /// Gives a removed twin's Fleet member to the saved entry it repeated, when
    /// that one has none (ADR 0225), and returns that entry's place.
    fn pass_member(&mut self, twin: &EnvironmentConn) -> Option<usize> {
        let id = twin.duplicate_of.filter(|id| self.own.id != Some(*id))?;
        let member = twin.reach.member()?;
        let (at, primary) = self
            .others
            .iter_mut()
            .enumerate()
            .find(|(_, conn)| conn.id == Some(id) && conn.duplicate_of.is_none())?;
        if primary.reach.member().is_some() {
            return None;
        }
        primary.reach = with_member(&primary.reach, member.clone());
        redial(primary);
        Some(at)
    }

    /// Applies what the Fleet's list changed; `newly_joined` also returns
    /// every entry with a member.
    pub(in crate::state) fn apply_plan(&mut self, plan: Plan, newly_joined: bool) -> Vec<usize> {
        let mut touched = BTreeSet::new();
        for member in plan.set {
            let routes = self
                .others
                .iter()
                .map(|conn| (conn.id, conn.reach.member().map(|have| have.key)));
            let at = member_entry(&member, routes);
            if let Some((at, conn)) = at.and_then(|at| Some((at, self.others.get_mut(at)?))) {
                conn.reach = with_member(&conn.reach, member);
                touched.insert(at);
            } else {
                touched.insert(self.others.len());
                self.others.push(EnvironmentConn::saved(
                    member.environment,
                    member.name.clone(),
                    with_member(&Reach::Removed, member),
                ));
            }
        }
        for (at, conn) in self.others.iter_mut().enumerate() {
            match conn.reach.member().map(|member| member.key) {
                Some(key) if plan.drop.contains(&key) => {
                    conn.reach = without_member(&conn.reach);
                    touched.insert(at);
                }
                Some(_) if newly_joined => {
                    touched.insert(at);
                }
                _ => {}
            }
        }
        for &at in &touched {
            if let Some(conn) = self.others.get_mut(at) {
                redial(conn);
            }
        }
        touched.into_iter().collect()
    }
}

/// Returns `reach` with `member` as its Fleet route, keeping its SSH fallback.
pub(in crate::state) fn with_member(reach: &Reach, member: FleetMember) -> Reach {
    let ssh = match reach {
        Reach::Ssh(target, command) => Some((target.clone(), command.clone())),
        Reach::Fleet { ssh, .. } => ssh.clone(),
        Reach::Own | Reach::Removed => None,
    };
    Reach::Fleet {
        member: Box::new(member),
        ssh,
    }
}

/// `reach` once its member left the Fleet.
fn without_member(reach: &Reach) -> Reach {
    match reach {
        Reach::Fleet {
            ssh: Some((target, command)),
            ..
        } => Reach::Ssh(target.clone(), command.clone()),
        Reach::Fleet { ssh: None, .. } => Reach::Removed,
        other => other.clone(),
    }
}

/// Gives `entry`, which is and stays `saved`'s Environment, the route `saved`
/// says. Its Store, client and standing stay until the new connection answers.
fn reroute(entry: &mut EnvironmentConn, saved: &SavedEnvironment) {
    let reach = saved.reach();
    if entry.reach.ssh_target() != reach.ssh_target() {
        entry.web_host = None;
        entry.web_host_lookup = None;
    }
    entry.reach = reach;
    entry.name = Some(saved.name.clone());
    entry.dial = None;
    entry.pump = None;
    entry.failure = None;
}

/// Drops `conn`'s dial, which its route outdated, and its pump too unless it
/// is Ready: that connection stands until it drops.
fn redial(conn: &mut EnvironmentConn) {
    conn.dial = None;
    if !conn.is_ready() {
        conn.pump = None;
    }
}

/// The entry `conn` is in `environments.json`; the own Environment has none.
pub(super) fn saved_of(conn: &EnvironmentConn) -> Option<SavedEnvironment> {
    let (ssh, command, fleet) = match &conn.reach {
        Reach::Own => return None,
        Reach::Ssh(ssh, command) => (Some(ssh.clone()), command.clone(), None),
        Reach::Fleet { member, ssh } => (
            ssh.as_ref().map(|(target, _)| target.clone()),
            ssh.as_ref().and_then(|(_, command)| command.clone()),
            Some((**member).clone()),
        ),
        Reach::Removed => (None, None, None),
    };
    Some(SavedEnvironment {
        id: conn.id?,
        name: conn.name.clone().unwrap_or_default(),
        ssh,
        command,
        fleet,
    })
}

impl AppState {
    /// Runs `edit` on the Environments, then brings everything that follows
    /// from the list in step with it: dials, pumps, the merged Store, the
    /// selection, Backlogs, `environments.json`, orphaned ssh secrets and the
    /// views, through `cx`. The only way the app changes the saved list.
    pub(in crate::state) fn change_environments(
        &mut self,
        edit: impl FnOnce(&mut Environments) -> Vec<usize>,
        cx: &mut Context<'_, Self>,
    ) {
        let before: Vec<EnvironmentId> = self
            .environments
            .others
            .iter()
            .filter_map(|conn| conn.id)
            .collect();
        let places = edit(&mut self.environments);
        self.dial_entries(&places, cx);
        self.environments_changed();
        self.watch_away(cx);
        self.persist_environments();
        for id in before {
            self.forget_orphaned_secrets(id, cx);
        }
        cx.notify();
    }

    /// Gives each saved entry at `places` that has no dial one, and follows
    /// through `cx` each that has a dial and no pump. An entry that leads
    /// nowhere is Unreachable.
    pub(in crate::state) fn dial_entries(&mut self, places: &[usize], cx: &mut Context<'_, Self>) {
        for &at in places {
            let Some(conn) = self.environments.others.get(at) else {
                continue;
            };
            let dial = conn.dial.clone().or_else(|| self.dial_of(&saved_of(conn)?));
            let Some(conn) = self.environments.others.get_mut(at) else {
                continue;
            };
            conn.dial = dial;
            if conn.dial.is_none() && conn.reach.ssh_target().is_none() {
                conn.connection = Connection::Unreachable;
                conn.client = None;
                conn.pump = None;
                conn.failure = matches!(conn.reach, Reach::Removed).then(|| Failure {
                    headline: words::REMOVED_FROM_FLEET.get().to_owned(),
                    detail: String::new(),
                    older: None,
                });
            } else if conn.pump.is_none() {
                if !conn.is_ready() {
                    conn.connection = Connection::Connecting;
                    conn.older = None;
                }
                self.follow_slot(Slot::Other(at), cx);
            }
        }
    }

    /// Where the list is kept.
    fn saved_file(&self) -> Option<PathBuf> {
        self.places.as_ref().map(file::file)
    }

    /// Writes the saved list to `environments.json`, logging a failure.
    pub(in crate::state) fn persist_environments(&self) {
        let (Some(path), list) = (self.saved_file(), self.saved_environments()) else {
            return;
        };
        if let Err(error) = file::save(&path, &list) {
            tracing::warn!(%error, "couldn't write the Environments list");
        }
    }

    /// Deletes through `cx` every ssh secret the keyring holds for `env`,
    /// once no saved entry is `env`.
    fn forget_orphaned_secrets(&self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        let held = self
            .environments
            .others
            .iter()
            .any(|other| other.id == Some(env));
        let Some(ssh) = self.ssh_places().filter(|_| !held) else {
            return;
        };
        let running = ssh.io.run(async move {
            if let Some(store) = askpass::keyring().await
                && let Err(error) = store.delete_prefix(&askpass::keys_of(env)).await
            {
                tracing::warn!(%error, "couldn't delete a removed Environment's ssh secrets");
            }
        });
        cx.spawn(async move |_, _| {
            let _done = running.await;
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SshTarget, WebHost, WorkspacesEvent};
    use gpui::{AppContext as _, Task, TestAppContext};

    use super::*;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::state::app::Feed;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn saved(n: u128, host: &str) -> SavedEnvironment {
        SavedEnvironment::over_ssh(
            env(n),
            format!("box {n}"),
            SshTarget {
                host: host.to_owned(),
                user: None,
                port: None,
                identity: None,
            },
            None,
        )
    }

    /// A saved entry of `n` that follows nothing.
    fn entry(n: u128) -> EnvironmentConn {
        let saved = saved(n, "old.example.com");
        EnvironmentConn::saved(saved.id, saved.name.clone(), saved.reach())
    }

    /// A Ready entry of `n` that lists one Workspace and runs pump `pump`.
    fn ready(n: u128, pump: u64) -> EnvironmentConn {
        let mut conn = EnvironmentConn {
            connection: Connection::Ready,
            pump: Some((pump, Task::ready(()))),
            web_host: Some(WebHost::Host("192.0.2.1".to_owned())),
            ..entry(n)
        };
        conn.store
            .apply(WorkspacesEvent::ProjectChanged(project(1, "p")));
        conn.store
            .apply(WorkspacesEvent::WorkspaceChanged(workspace(n, 1, "one")));
        conn
    }

    /// A twin of `n`.
    fn twin(n: u128) -> EnvironmentConn {
        EnvironmentConn {
            duplicate_of: Some(env(n)),
            ..entry(n)
        }
    }

    fn list(others: Vec<EnvironmentConn>) -> Environments {
        Environments {
            others,
            ..Environments::default()
        }
    }

    #[test]
    fn a_new_route_to_the_same_environment_keeps_its_store_and_stays_ready() {
        let mut all = list(vec![ready(2, 1)]);
        assert_eq!(all.replace(0, &saved(2, "new.example.com")), [0]);
        let conn = &all.others[0];
        assert!(conn.is_ready());
        assert!(conn.store.workspace(workspace_id(2)).is_some());
        assert_eq!(
            conn.reach.ssh_target().map(|target| target.host.as_str()),
            Some("new.example.com")
        );
        assert!(conn.pump.is_none(), "the new route is dialed");
        assert_eq!(conn.web_host, None, "the old host's answer");
    }

    #[test]
    fn an_entry_pointed_at_another_machine_drops_the_old_ones_workspaces() {
        let mut all = list(vec![ready(2, 1)]);
        assert_eq!(all.replace(0, &saved(7, "seven.example.com")), [0]);
        assert_eq!(all.others[0].id, Some(env(7)));
        assert!(!all.others[0].is_ready());
        assert!(all.get(env(2)).is_none());
        assert_eq!(all.holding(workspace_id(2)), None);
    }

    #[test]
    fn a_twin_takes_over_the_store_when_its_primary_is_edited_away_or_removed() {
        let mut all = list(vec![ready(9, 1), twin(9), twin(9)]);
        assert_eq!(all.replace(0, &saved(7, "seven.example.com")), [0, 1]);
        assert!(all.others[1].is_ready());
        assert!(all.others[1].pump.is_none(), "it is followed afresh");
        assert_eq!(all.holding(workspace_id(9)), Some(env(9)));
        assert_eq!(all.others[2].duplicate_of, Some(env(9)));

        let mut all = list(vec![ready(9, 1), twin(9)]);
        assert_eq!(all.remove(0), [0]);
        assert!(all.others[0].is_ready());
        assert_eq!(all.holding(workspace_id(9)), Some(env(9)));
    }

    #[test]
    fn an_entry_edited_to_an_environment_already_listed_starts_as_its_twin() {
        let mut all = list(vec![ready(2, 1), entry(3)]);
        all.own.id = Some(env(1));
        all.replace(1, &saved(2, "again.example.com"));
        assert_eq!(all.others[1].duplicate_of, Some(env(2)));
        assert!(all.get(env(2)).is_some_and(EnvironmentConn::is_ready));
        all.replace(1, &saved(1, "here.example.com"));
        assert_eq!(all.others[1].duplicate_of, Some(env(1)));
        all.remove(1);
        all.put(&saved(1, "here.example.com"));
        assert_eq!(all.others[1].duplicate_of, Some(env(1)));
    }

    #[test]
    fn removing_an_entry_leaves_the_pumps_of_the_others_running() {
        let mut all = list(vec![ready(2, 1), ready(3, 2), ready(4, 3)]);
        assert_eq!(all.remove(0), Vec::<usize>::new());
        assert_eq!(all.slot_of_pump(1), None);
        assert_eq!(all.slot_of_pump(2), Some(Slot::Other(0)));
        assert_eq!(all.slot_of_pump(3), Some(Slot::Other(1)));
    }

    #[gpui::test]
    fn an_edit_updates_the_shown_store_and_keeps_the_open_workspace(cx: &mut TestAppContext) {
        let app = cx.new(|_| {
            AppState::offline()
                .with_environments(None, vec![ready(2, 1)])
                .selecting(workspace_id(2))
        });
        app.update(cx, |app, cx| {
            app.environments_changed();
            app.edit_environment(0, &saved(2, "new.example.com"), cx);
        });
        app.read_with(cx, |app, _| {
            assert!(app.environments.others[0].is_ready());
            assert!(app.store().workspace(workspace_id(2)).is_some());
            assert_eq!(app.selected(), Some(workspace_id(2)));
        });
    }

    #[gpui::test]
    fn a_feed_of_a_replaced_pump_is_dropped(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline().with_environments(None, vec![ready(2, 2)]));
        app.update(cx, |app, cx| {
            app.receive_pumped(1, Feed::Event(WorkspacesEvent::Disconnected), cx);
            assert_eq!(app.environments.others[0].connection, Connection::Ready);
            app.receive_pumped(2, Feed::Event(WorkspacesEvent::Disconnected), cx);
            assert_eq!(
                app.environments.others[0].connection,
                Connection::Connecting
            );
        });
    }
}
