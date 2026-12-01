//! The app's Fleet (phase 19, part D6): reading the own Environment's view,
//! "Add to My Fleet", Remove, the listening setting and hostnames, merging
//! the list into the app's entries, and comparing on each connection to a
//! member. The work runs on the I/O runtime, behind `ensemblr_client::fleet`;
//! the app only shows where it is.

use std::collections::BTreeSet;
use std::net::IpAddr;

use ensemblr_client::{Client, FleetMember, FleetView, ListenSetting, fleet};
use ensemblr_core::fleet::MachineKey;
use gpui::Context;

use super::app::AppState;
use super::environments::add::Failure;
use super::environments::{EnvironmentConn, Slot};
use crate::model::Connection;
use crate::model::environment::Reach;
use crate::model::fleet::{
    Busy, Entry, MemberReach, MemberRow, Pick, Plan, compare_due, member_entry, member_rows, plan,
};
use crate::strings::fleet as words;

/// Returns `reach` with `member` as its Fleet route, keeping its SSH fallback.
pub(super) fn with_member(reach: &Reach, member: FleetMember) -> Reach {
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

/// The entry's route once its member left the Fleet.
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

impl AppState {
    /// The Fleet as the own Environment last said it.
    pub(crate) const fn fleet(&self) -> &crate::model::fleet::FleetModel {
        &self.fleet
    }

    /// Returns Fleet rows whose status follows the primary connection for each member.
    pub(crate) fn fleet_members(&self) -> Vec<MemberRow> {
        let Some(list) = self.fleet.list() else {
            return Vec::new();
        };
        member_rows(list, self.fleet.own_key(), |member| {
            let conn = self.environments.get(member.environment).or_else(|| {
                let id = self
                    .environments
                    .others
                    .iter()
                    .filter(|conn| {
                        conn.reach
                            .member()
                            .is_some_and(|have| have.key == member.key)
                    })
                    .min_by_key(|conn| conn.duplicate_of.is_some())?
                    .id?;
                self.environments.get(id)
            });
            match conn.map(|conn| conn.connection) {
                Some(Connection::Ready) => MemberReach::Reachable,
                Some(Connection::Unreachable | Connection::Incompatible) => {
                    MemberReach::Unreachable
                }
                Some(Connection::Connecting) | None => MemberReach::Checking,
            }
        })
    }

    /// Asks the Fleet section to scroll itself into view, as `Fleet…` does.
    pub(crate) fn request_fleet_in_view(&mut self, cx: &mut Context<'_, Self>) {
        self.fleet.show_requested = true;
        cx.notify();
    }

    /// Whether the Fleet section was asked to scroll into view; asking
    /// again is needed for the next time.
    pub(crate) fn take_fleet_in_view(&mut self) -> bool {
        std::mem::take(&mut self.fleet.show_requested)
    }

    /// Picks what the Fleet commands act on; picking it again lets go.
    pub(crate) fn pick_in_fleet(&mut self, pick: Pick, cx: &mut Context<'_, Self>) {
        self.fleet.pick = (self.fleet.pick != Some(pick)).then_some(pick);
        cx.notify();
    }

    /// The Environment "Add to My Fleet" would act on: an `ssh` one the
    /// user picked, connected, and not a member.
    pub(crate) fn fleet_add_candidate(&self) -> Option<Slot> {
        let Some(Pick::Environment(env)) = self.fleet.pick else {
            return None;
        };
        let slot = self.environments.slot_of(env)?;
        let conn = self.environments.slot(slot)?;
        (conn.is_ready() && matches!(conn.reach, Reach::Ssh(..))).then_some(slot)
    }

    /// The member "Remove from Fleet" would act on: one the user picked
    /// that isn't this Machine.
    pub(crate) fn fleet_remove_candidate(&self) -> Option<MachineKey> {
        match self.fleet.pick {
            Some(Pick::Member(key)) if Some(key) != self.fleet.own_key() => Some(key),
            _ => None,
        }
    }

    /// The addresses this Machine's daemon says it has, for the listening
    /// choices.
    pub(crate) fn own_addresses(&self) -> Vec<IpAddr> {
        self.environments
            .own
            .status
            .as_ref()
            .map(|status| status.addresses.clone())
            .unwrap_or_default()
    }

    /// Asks the own Environment for its Fleet and folds the answer in.
    pub(crate) fn refresh_fleet(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(client)) = (self.io.clone(), self.environments.own.client.clone())
        else {
            return;
        };
        let running = io.run(async move { client.fleet_view().await });
        cx.spawn(async move |this, cx| {
            let answer = running.await;
            let _gone = this.update(cx, |app, cx| match answer {
                Some(Ok(view)) => app.take_fleet_view(view, cx),
                Some(Err(error)) => {
                    tracing::debug!(%error, "no Fleet view from the own Environment");
                }
                None => {}
            });
        })
        .detach();
    }

    /// Takes `view` as the Fleet, and merges its list into the app's
    /// entries (ADR 0190: its app reaches every Environment there).
    pub(crate) fn take_fleet_view(&mut self, view: FleetView, cx: &mut Context<'_, Self>) {
        let was_joined = self.fleet.joined();
        self.fleet.view = Some(view);
        let entries: Vec<Entry> = self
            .environments
            .others
            .iter()
            .filter_map(|conn| {
                Some(Entry {
                    environment: conn.id?,
                    member: conn.reach.member().cloned(),
                })
            })
            .collect();
        let changes = self.fleet.list().map(|list| {
            plan(
                list,
                self.fleet.own_key(),
                self.environments.own.id,
                &entries,
            )
        });
        self.apply_plan(
            changes.unwrap_or_default(),
            !was_joined && self.fleet.joined(),
            cx,
        );
        cx.notify();
    }

    /// Applies `plan` to the entries, rebuilds changed routes with `cx`, and
    /// saves the result. A new membership also rebuilds existing Fleet routes.
    /// The merged Store drops Workspaces whose entries lost their last route.
    fn apply_plan(&mut self, plan: Plan, newly_joined: bool, cx: &mut Context<'_, Self>) {
        let mut touched = BTreeSet::new();
        for member in plan.set {
            let routes = self
                .environments
                .others
                .iter()
                .map(|conn| (conn.id, conn.reach.member().map(|have| have.key)));
            let at = member_entry(&member, routes);
            if let Some(conn) = at.and_then(|at| self.environments.others.get_mut(at)) {
                conn.reach = with_member(&conn.reach, member);
                touched.extend(at);
            } else {
                let conn = EnvironmentConn::saved(
                    member.environment,
                    member.name.clone(),
                    with_member(&Reach::Removed, member),
                );
                self.environments.others.push(conn);
                touched.insert(self.environments.others.len() - 1);
            }
        }
        for key in plan.drop {
            for (at, conn) in self.environments.others.iter_mut().enumerate() {
                if conn.reach.member().is_some_and(|member| member.key == key) {
                    conn.reach = without_member(&conn.reach);
                    touched.insert(at);
                }
            }
        }
        if newly_joined {
            touched.extend(
                self.environments
                    .others
                    .iter()
                    .enumerate()
                    .filter(|(_, conn)| conn.reach.member().is_some())
                    .map(|(at, _)| at),
            );
        }
        if touched.is_empty() {
            return;
        }
        for at in touched {
            self.rebuild_entry(at, cx);
        }
        self.environments_changed();
        self.persist_environments();
    }

    /// Rebuilds the dial at `at` and starts its pump with `cx` if needed.
    /// An entry with no dial becomes Unreachable. A Ready entry with a
    /// dial keeps its connection.
    pub(super) fn rebuild_entry(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        let Some(saved) = self
            .environments
            .others
            .get(at)
            .and_then(super::environments::add::saved_of)
        else {
            return;
        };
        let dial = self.dial_of(&saved);
        let Some(conn) = self.environments.others.get_mut(at) else {
            return;
        };
        conn.dial = dial;
        if conn.dial.is_none() {
            conn.connection = Connection::Unreachable;
            conn.client = None;
            conn.pump = None;
            conn.failure = Some(Failure {
                headline: words::REMOVED_FROM_FLEET.get().to_owned(),
                detail: String::new(),
                older: None,
            });
            return;
        }
        if !conn.is_ready() {
            conn.connection = Connection::Connecting;
            conn.older = None;
            self.follow_slot(Slot::Other(at), cx);
        }
    }

    /// "Add to My Fleet": both Environments join and each merges the
    /// other's list.
    pub(crate) fn add_to_fleet(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(own), Some(other)) = (
            self.io.clone(),
            self.environments.own.client.clone(),
            self.client_in(slot),
        ) else {
            return;
        };
        let Some(env) = self.environments.slot(slot).and_then(|conn| conn.id) else {
            return;
        };
        if self.fleet.busy.is_some() {
            return;
        }
        // Whose keyring refused, for the notice: this Machine joins first.
        let name_of = |conn: &EnvironmentConn| {
            conn.name
                .clone()
                .unwrap_or_else(|| crate::strings::environments::THIS_MACHINE.get().to_owned())
        };
        let names = (
            name_of(&self.environments.own),
            self.environments
                .slot(slot)
                .map_or_else(String::new, name_of),
        );
        self.fleet.busy = Some(Busy::Adding(env));
        self.fleet.notice = None;
        cx.notify();
        let running = io.run(async move {
            // Joining twice changes nothing, so the own join runs alone
            // first: a refusal after it is the other Machine's.
            own.fleet_join().await.map_err(|error| (true, error))?;
            fleet::join(&own, &other)
                .await
                .map_err(|error| (false, error))
        });
        cx.spawn(async move |this, cx| {
            let answer = running.await;
            let _gone = this.update(cx, |app, cx| {
                app.fleet.busy = None;
                match answer {
                    Some(Ok(_entry)) => app.refresh_fleet(cx),
                    Some(Err((ours, error))) => {
                        let machine = if ours { &names.0 } else { &names.1 };
                        app.fleet.notice = Some(words::add_failed(machine, ours, &error));
                    }
                    None => app.fleet.notice = Some(words::ADD_FAILED.get().to_owned()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Removes `key` from the Fleet on every Environment the app reaches
    /// there: the first answer is enough, the rest hurry it along.
    pub(crate) fn remove_from_fleet(&mut self, key: MachineKey, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(own)) = (self.io.clone(), self.environments.own.client.clone()) else {
            return;
        };
        if self.fleet.busy.is_some() {
            return;
        }
        let mut clients = vec![own];
        clients.extend(
            self.environments
                .others
                .iter()
                .filter(|conn| conn.reach.member().is_some())
                .filter_map(|conn| conn.client.clone()),
        );
        self.fleet.busy = Some(Busy::Removing(key));
        self.fleet.notice = None;
        cx.notify();
        let running = io.run(async move {
            let refs: Vec<&Client> = clients.iter().collect();
            fleet::remove(&refs, key).await
        });
        cx.spawn(async move |this, cx| {
            let answer = running.await;
            let _gone = this.update(cx, |app, cx| {
                app.fleet.busy = None;
                if !matches!(answer, Some(Ok(_))) {
                    app.fleet.notice = Some(words::REMOVE_FAILED.get().to_owned());
                }
                app.refresh_fleet(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Sets where the own Environment listens.
    pub(crate) fn set_fleet_listen(&mut self, setting: ListenSetting, cx: &mut Context<'_, Self>) {
        self.change_fleet(cx, move |client| async move {
            client.fleet_set_listen(setting).await
        });
    }

    /// Sets the own Environment's hand-added hostnames.
    pub(crate) fn set_fleet_hostnames(
        &mut self,
        hostnames: Vec<String>,
        cx: &mut Context<'_, Self>,
    ) {
        self.change_fleet(cx, move |client| async move {
            client.fleet_set_hostnames(hostnames).await
        });
    }

    fn change_fleet<F, Fut>(&mut self, cx: &mut Context<'_, Self>, ask: F)
    where
        F: FnOnce(Client) -> Fut + Send + 'static,
        Fut: Future<Output = Result<FleetView, ensemblr_client::ClientError>> + Send + 'static,
    {
        let (Some(io), Some(own)) = (self.io.clone(), self.environments.own.client.clone()) else {
            return;
        };
        if self.fleet.busy.is_some() {
            return;
        }
        self.fleet.busy = Some(Busy::Saving);
        self.fleet.notice = None;
        cx.notify();
        let running = io.run(async move { ask(own).await });
        cx.spawn(async move |this, cx| {
            let answer = running.await;
            let _gone = this.update(cx, |app, cx| {
                app.fleet.busy = None;
                match answer {
                    Some(Ok(view)) => app.take_fleet_view(view, cx),
                    Some(Err(error)) => app.fleet.notice = Some(error.to_string()),
                    None => app.fleet.notice = Some(words::SAVE_FAILED.get().to_owned()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// On each connection to an Environment: when both sides are in a
    /// Fleet, merge their lists both ways.
    pub(super) fn compare_on_connect(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        let Some(conn) = self.environments.slot(slot) else {
            return;
        };
        let (member, other) = (conn.reach.member().is_some(), conn.client.clone());
        let (Some(io), Some(own), Some(other)) =
            (self.io.clone(), self.environments.own.client.clone(), other)
        else {
            return;
        };
        if !compare_due(self.fleet.joined(), member) {
            return;
        }
        let running = io.run(async move { fleet::compare(&own, &other).await });
        cx.spawn(async move |this, cx| {
            if matches!(running.await, Some(Ok(_))) {
                let _gone = this.update(cx, AppState::refresh_fleet);
            }
        })
        .detach();
    }

    /// The state with `view` as its Fleet, for fixtures: nothing is asked.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn with_fleet(mut self, view: FleetView) -> Self {
        self.fleet.view = Some(view);
        self
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ensemblr_client::{FleetList, ListenSetting};
    use ensemblr_core::EnvironmentId;
    use gpui::{AppContext as _, TestAppContext};

    use super::*;

    fn member(n: u8, name: &str) -> FleetMember {
        FleetMember {
            key: MachineKey([n; 32]),
            environment: EnvironmentId::from_uuid(uuid::Uuid::from_u128(u128::from(n))),
            name: name.to_owned(),
            added_by: MachineKey([1; 32]),
            revision: 1,
            addresses: vec!["10.0.0.2".parse().expect("an address")],
            hostnames: Vec::new(),
            port: 7733,
        }
    }

    fn view(members: &[FleetMember]) -> FleetView {
        FleetView {
            me: Some(member(1, "mac")),
            list: FleetList {
                members: members.iter().map(|m| (m.key, m.clone())).collect(),
                removed: BTreeMap::new(),
            },
            listening: Vec::new(),
            setting: ListenSetting::default(),
            listen_problem: None,
        }
    }

    #[gpui::test]
    fn a_newer_revision_updates_the_entry_that_adopted_another_id(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            let old = FleetMember {
                revision: 59,
                ..member(2, "studio")
            };
            app.take_fleet_view(view(std::slice::from_ref(&old)), cx);
            let adopted = member(3, "studio").environment;
            app.environments.others[0].id = Some(adopted);
            let new = FleetMember {
                revision: 60,
                ..old
            };
            app.take_fleet_view(view(std::slice::from_ref(&new)), cx);
            assert_eq!(app.environments.others.len(), 1);
            let entry = &app.environments.others[0];
            assert_eq!(entry.id, Some(adopted));
            assert_eq!(entry.reach.member(), Some(&new));
        });
    }

    #[gpui::test]
    fn an_id_match_gets_the_fleet_route_before_a_key_match(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            let studio = member(2, "studio");
            let adopted = member(3, "studio").environment;
            let ssh = ensemblr_client::SshTarget {
                host: "localhost".to_owned(),
                user: None,
                port: None,
                identity: None,
            };
            app.environments.others = vec![
                EnvironmentConn::saved(
                    studio.environment,
                    studio.name.clone(),
                    Reach::Ssh(ssh, None),
                ),
                EnvironmentConn::saved(
                    adopted,
                    studio.name.clone(),
                    with_member(&Reach::Removed, studio.clone()),
                ),
            ];
            app.take_fleet_view(view(std::slice::from_ref(&studio)), cx);
            assert_eq!(app.environments.others.len(), 2);
            let entry = &app.environments.others[0];
            assert!(entry.reach.ssh_target().is_some());
            assert_eq!(entry.reach.member(), Some(&studio));
        });
    }

    #[gpui::test]
    fn different_keys_with_the_same_machine_name_get_separate_entries(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            let first = member(2, "studio");
            let second = member(3, "studio");
            app.take_fleet_view(view(std::slice::from_ref(&first)), cx);
            app.environments.others[0].id = Some(member(4, "studio").environment);
            app.take_fleet_view(view(&[first.clone(), second.clone()]), cx);
            assert_eq!(app.environments.others.len(), 2);
            assert_eq!(app.environments.others[0].reach.member(), Some(&first));
            assert_eq!(app.environments.others[1].reach.member(), Some(&second));
        });
    }

    #[gpui::test]
    fn fleet_reach_uses_the_primary_connection_by_id_or_key(cx: &mut TestAppContext) {
        let studio = member(2, "studio");
        let adopted = member(3, "studio").environment;
        let app = cx.new(|_| AppState::offline().with_fleet(view(std::slice::from_ref(&studio))));
        app.update(cx, |app, _| {
            let reach = |app: &AppState| app.fleet_members().first().expect("member row").reach;
            assert_eq!(reach(app), MemberReach::Checking);
            let route = with_member(&Reach::Removed, studio.clone());
            app.environments.others.push(EnvironmentConn::saved(
                adopted,
                studio.name.clone(),
                route.clone(),
            ));
            for (connection, expected) in [
                (Connection::Connecting, MemberReach::Checking),
                (Connection::Ready, MemberReach::Reachable),
                (Connection::Unreachable, MemberReach::Unreachable),
                (Connection::Incompatible, MemberReach::Unreachable),
            ] {
                app.environments
                    .others
                    .first_mut()
                    .expect("primary")
                    .connection = connection;
                assert_eq!(reach(app), expected, "{connection:?} by key");
            }
            let primary = app.environments.others.first_mut().expect("primary");
            primary.reach = Reach::Removed;
            primary.connection = Connection::Ready;
            app.environments.others.push(EnvironmentConn {
                connection: Connection::Unreachable,
                duplicate_of: Some(adopted),
                ..EnvironmentConn::saved(adopted, studio.name.clone(), route)
            });
            assert_eq!(
                reach(app),
                MemberReach::Reachable,
                "the twin resolves to the primary"
            );
            app.environments.others.push(EnvironmentConn {
                connection: Connection::Unreachable,
                ..EnvironmentConn::saved(studio.environment, studio.name.clone(), Reach::Removed)
            });
            assert_eq!(reach(app), MemberReach::Unreachable, "the listed id wins");
        });
    }

    /// Returns an SSH-only saved entry for the adopted Environment id.
    fn ssh_entry() -> crate::model::environment::SavedEnvironment {
        crate::model::environment::SavedEnvironment::over_ssh(
            member(3, "studio").environment,
            "studio".to_owned(),
            ensemblr_client::SshTarget {
                host: "localhost".to_owned(),
                user: None,
                port: Some(0),
                identity: None,
            },
            None,
        )
    }

    #[gpui::test]
    fn removing_a_twin_keeps_both_routes_on_disk_and_after_the_next_view(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().expect("temporary directory");
        let studio = member(2, "studio");
        let ssh = ssh_entry();
        let runtime = crate::runtime::start().expect("the runtime starts");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        for index in [0, 1] {
            let places = ensemblr_core::paths::Places::under(&dir.path().join(index.to_string()));
            let file = crate::state::environments::saved::file(&places);
            let app = cx.new(|_| {
                let mut app = AppState::offline().with_fleet(view(std::slice::from_ref(&studio)));
                app.places = Some(places);
                app.io = Some(io.clone());
                let primary = EnvironmentConn {
                    connection: Connection::Ready,
                    ..EnvironmentConn::saved(ssh.id, ssh.name.clone(), ssh.reach())
                };
                let twin = EnvironmentConn {
                    duplicate_of: Some(ssh.id),
                    ..EnvironmentConn::saved(
                        ssh.id,
                        ssh.name.clone(),
                        with_member(&Reach::Removed, studio.clone()),
                    )
                };
                app.environments.others = if index == 0 {
                    vec![twin, primary]
                } else {
                    vec![primary, twin]
                };
                app
            });
            let expected = crate::model::environment::SavedEnvironment {
                fleet: Some(studio.clone()),
                ..ssh.clone()
            };
            app.update(cx, |app, cx| {
                app.remove_environment(index, cx);
                assert_eq!(app.saved_environments(), std::slice::from_ref(&expected));
                assert_eq!(
                    crate::state::environments::saved::load(&file),
                    std::slice::from_ref(&expected)
                );
                app.take_fleet_view(view(std::slice::from_ref(&studio)), cx);
                assert_eq!(app.saved_environments(), std::slice::from_ref(&expected));
                let survivor = app.environments.others.first().expect("survivor");
                assert!(survivor.dial.is_some());
                assert_eq!(survivor.connection, Connection::Ready);
            });
            assert_eq!(crate::state::environments::saved::load(&file), [expected]);
        }
    }

    #[gpui::test]
    fn adding_ssh_to_a_listed_machine_keeps_its_member(cx: &mut TestAppContext) {
        let studio = member(2, "studio");
        let ssh = ssh_entry();
        let app = cx.new(|_| AppState::offline().with_fleet(view(std::slice::from_ref(&studio))));
        app.update(cx, |app, cx| {
            app.environments.others.push(EnvironmentConn::saved(
                ssh.id,
                ssh.name.clone(),
                with_member(&Reach::Removed, studio.clone()),
            ));
            app.add_environment(&ssh, cx);
            app.take_fleet_view(view(std::slice::from_ref(&studio)), cx);
            assert_eq!(
                app.saved_environments(),
                [crate::model::environment::SavedEnvironment {
                    fleet: Some(studio),
                    ..ssh
                }]
            );
        });
    }

    #[gpui::test]
    fn members_become_entries_and_a_removed_one_loses_its_fleet_route(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.take_fleet_view(view(&[member(1, "mac"), member(2, "studio")]), cx);
        });
        app.read_with(cx, |app, _| {
            let others = &app.environments.others;
            assert_eq!(others.len(), 1);
            assert_eq!(others[0].name.as_deref(), Some("studio"));
            assert!(others[0].reach.member().is_some());
        });
        app.update(cx, |app, cx| {
            app.take_fleet_view(view(&[member(1, "mac")]), cx);
        });
        app.read_with(cx, |app, _| {
            let rows = app.environment_rows();
            assert!(matches!(app.environments.others[0].reach, Reach::Removed));
            assert!(rows[1].removed);
            assert_eq!(
                rows[1].state,
                crate::state::environments::list::RowState::Unreachable
            );
        });
    }

    #[gpui::test]
    fn a_member_removed_from_the_fleet_leaves_the_merged_store_at_once(cx: &mut TestAppContext) {
        use crate::model::workspaces::testing::{workspace, workspace_id};
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.take_fleet_view(view(&[member(1, "mac"), member(2, "studio")]), cx);
            let studio = &mut app.environments.others[0];
            studio.connection = Connection::Ready;
            studio
                .store
                .workspaces
                .insert(workspace_id(7), workspace(7, 1, "Fix"));
            app.environments_changed();
            assert!(app.store().workspace(workspace_id(7)).is_some());
            app.take_fleet_view(view(&[member(1, "mac")]), cx);
            assert!(app.store().workspace(workspace_id(7)).is_none());
        });
    }

    #[gpui::test]
    fn the_fleet_commands_act_only_on_what_was_picked(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.take_fleet_view(view(&[member(1, "mac"), member(2, "studio")]), cx);
            assert_eq!(app.fleet_remove_candidate(), None);
            app.pick_in_fleet(Pick::Member(MachineKey([2; 32])), cx);
            assert_eq!(app.fleet_remove_candidate(), Some(MachineKey([2; 32])));
            app.pick_in_fleet(Pick::Member(MachineKey([1; 32])), cx);
            assert_eq!(
                app.fleet_remove_candidate(),
                None,
                "this Machine can't be removed"
            );
        });
    }

    #[gpui::test]
    fn asking_for_the_fleet_in_view_is_answered_once(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            assert!(!app.take_fleet_in_view(), "nobody asked yet");
            app.request_fleet_in_view(cx);
            assert!(app.take_fleet_in_view());
            assert!(
                !app.take_fleet_in_view(),
                "the section scrolls once per ask"
            );
        });
    }
}
