//! The app's side of the automations Machine (ADR 0276): each Environment's
//! word of it, read on each connection and pushed after into its Store, what
//! the views read of every Machine, and the requests they make. It decides
//! nothing: the daemons own the selection, the limit and every refusal.

use std::future::Future;

use ensemblr_client::{AutomationHost, Client, ClientError, ProjectInfo, WorkspacesEvent};
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Pick;
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{Context, Task};
use gpui_component::button::Button;
use gpui_component::notification::Notification;

use super::app::{AppState, Feed};
use super::environments::{EnvironmentConn, Slot, list};
use crate::model::automation_machines::{Checkout, Machine, Runner, runner};
use crate::model::environment::UNKNOWN;
use crate::strings::automation_machines as words;
use crate::strings::failures;

#[cfg(test)]
mod tests;

/// The file that records that the upgrade notice was shown.
const NOTICED: &str = "automations-machine-noticed";

/// What one request about automations came to: a refusal in words.
pub(crate) type Asked = Task<Result<(), String>>;

/// `project` as a checkout of the repository.
fn checkout(project: &ProjectInfo) -> Checkout {
    Checkout {
        project: project.id,
        forge_host: project.forge.as_ref().map(|forge| forge.host.clone()),
    }
}

/// The upgrade notice: it stays until dismissed, with the way to choose a
/// Machine.
pub(crate) fn stopped_notice() -> Notification {
    Notification::info(words::NOTICE.get()).action(|_, _, cx| {
        Button::new("automations-notice-choose")
            .label(words::NOTICE_BUTTON.get())
            .on_click(cx.listener(|note, _, window, cx| {
                window.dispatch_action(Box::new(crate::command::environments::FleetSettings), cx);
                note.dismiss(window, cx);
            }))
    })
}

impl AppState {
    /// Every Environment the app knows, duplicates left out, as a pane of
    /// `project` sees it; with no `project`, without checkouts.
    pub(crate) fn automation_machines(&self, project: Option<ProjectId>) -> Vec<Machine> {
        let pane = project.map(|project| (project, self.project_key(project).env));
        let origin =
            pane.and_then(|(project, env)| self.store_for(env)?.project(project)?.origin.clone());
        self.environments
            .all()
            .filter(|(_, conn)| conn.duplicate_of.is_none())
            .map(|(slot, conn)| {
                let env = conn.id.unwrap_or(UNKNOWN);
                let held = match pane {
                    Some((project, pane)) if pane == env => conn.store.project(project),
                    _ => origin.as_ref().and_then(|origin| {
                        conn.store
                            .projects()
                            .find(|held| held.origin.as_ref() == Some(origin))
                    }),
                };
                let key = self.member_key(slot, conn);
                let in_fleet = key.and_then(|key| self.fleet().list()?.members.get(&key));
                Machine {
                    env,
                    name: in_fleet
                        .map_or_else(|| list::name_of(conn), |member| member.name.clone()),
                    own: slot == Slot::Own,
                    key,
                    contact: conn.connection,
                    host: conn.store.automation_host.clone(),
                    list: held
                        .and_then(|held| conn.store.automations(held.id))
                        .cloned(),
                    checkout: held.map(checkout),
                }
            })
            .collect()
    }

    /// The Environment that would run `project`'s automations.
    pub(crate) fn automation_runner(&self, project: ProjectId) -> Runner {
        runner(
            self.project_key(project).env,
            &self.automation_machines(Some(project)),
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

    /// Reads `project`'s automations on `env` into that Environment's Store,
    /// for a row that shows their state. An answer that arrives once `env`
    /// left its slot is dropped. The task ends once the answer was taken.
    pub(crate) fn read_automation_list(
        &mut self,
        env: EnvironmentId,
        project: ProjectId,
        cx: &mut Context<'_, Self>,
    ) -> Task<()> {
        let (Some(io), Some(client), Some(slot)) = (
            self.io.clone(),
            self.client_for(env).cloned(),
            self.environments.slot_of(env),
        ) else {
            return Task::ready(());
        };
        let running = io.run(async move { client.list_automations(project).await });
        cx.spawn(async move |this, cx| {
            if let Some(Ok(list)) = running.await {
                let _gone = this.update(cx, |app, cx| {
                    if app.environments.slot_of(env) == Some(slot) {
                        let event = WorkspacesEvent::AutomationsChanged(list);
                        app.receive_from(slot, Feed::Event(event), cx);
                    }
                });
            }
        })
    }

    /// "Add to My Fleet" for the Environment `env`.
    pub(crate) fn add_environment_to_fleet(
        &mut self,
        env: EnvironmentId,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(slot) = self.environments.slot_of(env) {
            self.add_to_fleet(slot, cx);
        }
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
        pick: Pick,
        cx: &mut Context<'_, Self>,
    ) -> Asked {
        let chooser = self.automation_chooser();
        self.ask_host(
            chooser,
            move |client| async move { client.give_up_automation_machine(key, pick).await },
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

    /// Whether a member that answers says its automations stopped because no
    /// Machine is selected.
    fn automations_stopped(&self) -> bool {
        self.environments.all().any(|(slot, conn)| {
            conn.is_ready()
                && self.member_key(slot, conn).is_some()
                && conn
                    .store
                    .automation_host
                    .as_ref()
                    .is_some_and(|host| host.needs_selection)
        })
    }

    /// Says once, ever, that a Fleet's automations now run on one Machine,
    /// with the way to choose it. Tried at each word of who runs them and at
    /// each view of the Fleet, since either may come last. With no window
    /// open it waits for the next one.
    pub(super) fn announce_stopped_automations(&mut self, cx: &mut Context<'_, Self>) {
        let window = cx.active_window().or_else(|| cx.windows().first().copied());
        let (true, Some(window), Some(places)) = (self.automations_stopped(), window, &self.places)
        else {
            return;
        };
        if !super::issues::claim_notice(&places.app_layout().with_file_name(NOTICED)) {
            return;
        }
        super::toast::push(window, stopped_notice(), cx);
    }
}
