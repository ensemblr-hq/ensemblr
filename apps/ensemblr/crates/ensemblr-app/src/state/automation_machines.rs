//! The app's side of the automations Machine (ADR 0276): each Environment's
//! word of it, read on each connection and pushed after into its Store, what
//! the views read of every Machine, and the requests they make. It decides
//! nothing: the daemons own the selection, the limit and every refusal.

use std::future::Future;

use ensemblr_client::GiveUpScope;
use ensemblr_client::{AutomationHost, Client, ClientError, ProjectInfo, WorkspacesEvent};
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{Context, Task};

use super::app::{AppState, Feed};
use super::environments::{EnvironmentConn, Slot, list};
use crate::model::automation_machines::{Checkout, Machine, Runner, runner};
use crate::model::environment::UNKNOWN;
use crate::strings::failures;

#[cfg(test)]
mod tests;

/// What one request about automations came to: a refusal in words.
pub(crate) type Asked = Task<Result<(), String>>;

/// `project` as a checkout of the repository.
fn checkout(project: &ProjectInfo) -> Checkout {
    Checkout {
        project: project.id,
        forge_host: project.forge.as_ref().map(|forge| forge.host.clone()),
    }
}

impl AppState {
    /// Every Environment the app knows, duplicates left out, as a pane of
    /// `project` sees it; with no `project`, without checkouts.
    pub(crate) fn automation_machines(&self, project: Option<ProjectId>) -> Vec<Machine> {
        let machines: Vec<Machine> = self
            .environments
            .all()
            .filter(|(_, conn)| conn.duplicate_of.is_none())
            .map(|(slot, conn)| {
                let key = self.member_key(slot, conn);
                Machine {
                    env: conn.id.unwrap_or(UNKNOWN),
                    name: self.fleet_name_of(conn, key),
                    own: slot == Slot::Own,
                    key,
                    contact: conn.connection,
                    host: conn.store.automation_host.clone(),
                    checkout: None,
                }
            })
            .collect();
        match project {
            Some(project) => self.with_checkouts(&machines, project),
            None => machines,
        }
    }

    /// What `conn`, the member `key` when it is one, is called: its name in
    /// the Fleet, else what the app's lists call it.
    pub(super) fn fleet_name_of(&self, conn: &EnvironmentConn, key: Option<MachineKey>) -> String {
        key.and_then(|key| self.fleet().list()?.members.get(&key))
            .map_or_else(|| list::name_of(conn), |member| member.name.clone())
    }

    /// `machines` with each one's clone of the repository a pane of `project`
    /// shows.
    pub(crate) fn with_checkouts(&self, machines: &[Machine], project: ProjectId) -> Vec<Machine> {
        let pane = self.project_key(project).env;
        let origin = self
            .store_for(pane)
            .and_then(|store| store.project(project)?.origin.as_deref());
        machines
            .iter()
            .map(|machine| {
                let store = self.store_for(machine.env);
                let held = if machine.env == pane {
                    store.and_then(|store| store.project(project))
                } else {
                    origin.and_then(|origin| {
                        store?
                            .projects()
                            .find(|held| held.origin.as_deref() == Some(origin))
                    })
                };
                Machine {
                    checkout: held.map(checkout),
                    ..machine.clone()
                }
            })
            .collect()
    }

    /// The Environment that would run `project`'s automations, by what the Fleet
    /// says.
    pub(crate) fn automation_runner(&self, project: ProjectId) -> Runner {
        runner(
            self.project_key(project).env,
            &self.automation_machines(Some(project)),
            self.automation_repository(project).as_deref(),
        )
    }

    /// What names `project`'s repository to the Fleet, its `origin`; `None`
    /// without a git remote.
    pub(crate) fn automation_repository(&self, project: ProjectId) -> Option<String> {
        let env = self.project_key(project).env;
        self.store_for(env)?.project(project)?.origin.clone()
    }

    /// The Project called after the repository `key` on whichever Environment
    /// has it, this computer's first: its name and its id.
    pub(crate) fn repository_project(&self, key: &str) -> Option<(String, ProjectId)> {
        self.environments
            .all()
            .filter(|(_, conn)| conn.duplicate_of.is_none())
            .find_map(|(_, conn)| {
                conn.store
                    .projects()
                    .find(|project| project.origin.as_deref() == Some(key))
                    .map(|project| (project.name.to_string(), project.id))
            })
    }

    /// What the repository `key` is called: its Project's name, else the last
    /// part of its `origin`, else words for one without a git remote.
    pub(crate) fn repository_name(&self, key: &str) -> String {
        if key.is_empty() {
            return crate::strings::automation_machines::no_remote_repository().to_owned();
        }
        self.repository_project(key).map_or_else(
            || key.rsplit('/').next().unwrap_or(key).to_owned(),
            |(name, _)| name,
        )
    }

    /// The key of `conn` as a member of this Machine's Fleet, when it is
    /// one.
    pub(crate) fn member_key(&self, slot: Slot, conn: &EnvironmentConn) -> Option<MachineKey> {
        let list = self.fleet().list()?;
        if slot == Slot::Own {
            return self.fleet().own_key();
        }
        let dialed = conn.reach.member().map(|member| member.key);
        list.members
            .values()
            .filter(|member| !list.removed.contains_key(&member.key))
            .find(|member| Some(member.environment) == conn.id || Some(member.key) == dialed)
            .map(|member| member.key)
    }

    /// The client a change of the Fleet's selection goes to: this Machine's
    /// daemon when it is a member, else the first member that answers.
    pub(crate) fn automation_chooser(&self) -> Option<(EnvironmentId, Client)> {
        let members = |own: bool| {
            self.environments
                .all()
                .filter(move |(slot, _)| (*slot == Slot::Own) == own)
                .filter(|(slot, conn)| conn.is_ready() && self.member_key(*slot, conn).is_some())
                .filter_map(|(_, conn)| Some((conn.id.unwrap_or(UNKNOWN), conn.client.clone()?)))
        };
        members(true).next().or_else(|| members(false).next())
    }

    /// Keeps `host`, the answer of `env`'s daemon to a request, as its word.
    pub(crate) fn take_automation_host(
        &mut self,
        env: EnvironmentId,
        host: AutomationHost,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(slot) = self.environments.slot_of(env) {
            let event = WorkspacesEvent::AutomationHostChanged(Box::new(host));
            self.receive_from(slot, Feed::Event(event), cx);
        }
    }

    /// Asks the Environment in `slot` who runs automations. A word pushed
    /// while the answer was on its way is the newer one and stays.
    pub(super) fn read_automation_host(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        let conn = self.environments.slot(slot);
        let (Some(io), Some(client), Some(env)) = (
            self.io.clone(),
            conn.and_then(|conn| conn.client.clone()),
            conn.map(|conn| conn.id.unwrap_or(UNKNOWN)),
        ) else {
            return;
        };
        let running = io.run(async move { client.automation_host().await });
        cx.spawn(async move |this, cx| {
            let answer = running.await;
            let _gone = this.update(cx, |app, cx| match answer {
                Some(Ok(host)) => {
                    let heard = app
                        .store_for(env)
                        .is_some_and(|store| store.automation_host.is_some());
                    if !heard {
                        app.take_automation_host(env, host, cx);
                    }
                }
                Some(Err(error)) => {
                    tracing::debug!(%error, "no word of who runs automations");
                }
                None => {}
            });
        })
        .detach();
    }

    /// Puts `view` in place without the plan that dials its members.
    #[cfg(test)]
    pub(crate) fn set_fleet_for_test(
        &mut self,
        view: ensemblr_client::FleetView,
        cx: &mut Context<'_, Self>,
    ) {
        self.fleet.view = Some(view);
        cx.notify();
    }

    /// Sets `env`'s limit, through its own daemon.
    pub(crate) fn set_automation_limit(
        &mut self,
        env: EnvironmentId,
        limit: Option<PickupLimit>,
        cx: &mut Context<'_, Self>,
    ) -> Asked {
        let client = self.client_for(env).cloned();
        self.ask_host(
            client.map(|client| (env, client)),
            move |client| async move { client.set_automation_limit(limit).await },
            cx,
        )
    }

    /// Takes the Machine `key`, which owes `pick`, off the stopping list: the
    /// user says it won't come back.
    pub(crate) fn give_up_automation_machine(
        &mut self,
        key: MachineKey,
        scopes: Vec<GiveUpScope>,
        cx: &mut Context<'_, Self>,
    ) -> Asked {
        let chooser = self.automation_chooser();
        self.ask_host(
            chooser,
            move |client| async move { client.give_up_automation_machine(key, scopes).await },
            cx,
        )
    }

    /// Runs `work` on `to`'s client and keeps the word it answers with.
    fn ask_host<F>(
        &mut self,
        to: Option<(EnvironmentId, Client)>,
        work: impl FnOnce(Client) -> F + Send + 'static,
        cx: &mut Context<'_, Self>,
    ) -> Asked
    where
        F: Future<Output = Result<AutomationHost, ClientError>> + Send + 'static,
    {
        let (Some(io), Some((env, client))) = (self.io.clone(), to) else {
            return Task::ready(Err(failures::of(&ClientError::Disconnected)));
        };
        let running = io.run(work(client));
        cx.spawn(async move |this, cx| {
            let answer = running.await.unwrap_or(Err(ClientError::Disconnected));
            let host = answer.map_err(|error| failures::of(&error))?;
            let _gone = this.update(cx, |app, cx| app.take_automation_host(env, host, cx));
            Ok(())
        })
    }
}
