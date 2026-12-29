//! What every Machine declares, for You → Automations and the notices (ADR
//! 0317): each Environment's cached answer, read once on each connection by the
//! notices' watcher and then kept current by the pushes into its Store. The
//! overview built from it is never stored, and a [`Stamp`] says when it can
//! differ.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use ensemblr_client::{AutomationList, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_core::fleet::MachineKey;
use gpui::{Context, Entity, Subscription, Task};

use super::app::{AppState, Feed};
use super::environments::Slot;
use crate::model::Connection;
use crate::model::automation_machines::Machine;
use crate::model::automations::overview::{Group, Listed, Overview, repositories};
use crate::model::environment::{ProjectAt, UNKNOWN};

#[cfg(test)]
mod tests;

/// The wait before a failed read is asked again, which doubles each time.
const FIRST_RETRY: Duration = Duration::from_secs(5);

/// The longest wait between two asks.
const LAST_RETRY: Duration = Duration::from_mins(5);

/// How often a page redraws with nothing changed, for the "4m ago" it shows.
const AGO: Duration = Duration::from_mins(1);

/// Where the read of what one Environment declares stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Overviewed {
    /// Asked, as the read of this number.
    Asked(u64),
    /// Answered.
    Known,
}

/// What the automation pages and notices draw of the app: while it is equal to
/// an earlier one, they show the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp {
    environments: Vec<Stamped>,
    creating: BTreeSet<ProjectAt>,
}

/// One Environment's part of a [`Stamp`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamped {
    env: EnvironmentId,
    name: String,
    member: Option<MachineKey>,
    contact: Connection,
    revision: u64,
    /// A subscription that started over may have missed a push.
    resubscriptions: u64,
    overviewed: Option<Overviewed>,
}

/// Keeps a page that shows automations current.
///
/// # Arguments
///
/// * `app` - The app it shows.
/// * `changed` - Called when what it draws of `app` differs.
/// * `cx` - The page's context; it is also redrawn each minute.
///
/// # Returns
///
/// The observation and the minute's timer, for the page to hold.
pub(crate) fn follow_automations<V: 'static>(
    app: &Entity<AppState>,
    changed: fn(&mut V, &mut Context<'_, V>),
    cx: &mut Context<'_, V>,
) -> (Subscription, Task<()>) {
    let mut seen = app.read(cx).automations_stamp();
    let subscription = cx.observe(app, move |page, app, cx| {
        let stamp = app.read(cx).automations_stamp();
        if stamp != seen {
            seen = stamp;
            changed(page, cx);
        }
    });
    let minutes = cx.spawn(async move |page, cx| {
        loop {
            cx.background_executor().timer(AGO).await;
            if page.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
        }
    });
    (subscription, minutes)
}

impl AppState {
    /// Asks `env` for what it declares and keeps each list it hasn't pushed
    /// meanwhile. A read that fails is asked again, less and less often, until
    /// the connection it was asked on is replaced.
    fn read_automation_overview(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if self.io.is_none() || self.client_for(env).is_none() {
            return;
        }
        let ask = self.ask_overview(env);
        cx.spawn(async move |this, cx| {
            let mut wait = FIRST_RETRY;
            loop {
                let running = this.update(cx, |app, _| {
                    let stands = app.overviewed.get(&env) == Some(&Overviewed::Asked(ask));
                    let client = app.client_for(env).filter(|_| stands)?.clone();
                    let io = app.io.as_ref()?;
                    Some(io.run(async move { client.automation_overview().await }))
                });
                let Ok(Some(running)) = running else {
                    return;
                };
                match running.await {
                    Some(Ok(lists)) => {
                        let _gone = this.update(cx, |app, cx| {
                            app.take_automation_overview(env, Some(ask), lists, cx);
                        });
                        return;
                    }
                    Some(Err(error)) => {
                        tracing::debug!(%error, "no word of what a Machine declares");
                    }
                    None => {}
                }
                cx.background_executor().timer(wait).await;
                wait = (wait * 2).min(LAST_RETRY);
            }
        })
        .detach();
    }

    /// Notes that `env` is being asked, and returns the read's number.
    pub(crate) fn ask_overview(&mut self, env: EnvironmentId) -> u64 {
        self.overview_asks += 1;
        self.overviewed
            .insert(env, Overviewed::Asked(self.overview_asks));
        self.overview_asks
    }

    /// Keeps `lists`, the whole answer of `env`'s daemon to the read `ask`,
    /// leaving a list it pushed while the answer was on its way; nothing once
    /// that read no longer stands. `None` is an answer nobody numbered.
    pub(crate) fn take_automation_overview(
        &mut self,
        env: EnvironmentId,
        ask: Option<u64>,
        lists: Vec<AutomationList>,
        cx: &mut Context<'_, Self>,
    ) {
        if ask.is_some_and(|ask| self.overviewed.get(&env) != Some(&Overviewed::Asked(ask))) {
            return;
        }
        let Some(slot) = self.environments.slot_of(env) else {
            return;
        };
        self.overviewed.insert(env, Overviewed::Known);
        for list in lists {
            let heard = self
                .store_for(env)
                .is_some_and(|store| store.automations(list.project).is_some());
            if !heard {
                let event = WorkspacesEvent::AutomationsChanged(list);
                self.receive_from(slot, Feed::Event(event), cx);
            }
        }
        cx.notify();
    }

    /// Asks each Environment that answers and wasn't asked since it last
    /// connected.
    pub(crate) fn read_undeclared(&mut self, cx: &mut Context<'_, Self>) {
        for env in self.answering() {
            if !self.overviewed.contains_key(&env) {
                self.read_automation_overview(env, cx);
            }
        }
    }

    /// Forgets that the Environment in `slot` was asked: it connected anew.
    pub(super) fn forget_declared(&mut self, slot: Slot) {
        if let Some(conn) = self.environments.slot(slot) {
            let env = conn.id.unwrap_or(UNKNOWN);
            self.overviewed.remove(&env);
        }
    }

    /// The Environments that answer, each once.
    fn answering(&self) -> Vec<EnvironmentId> {
        self.environments
            .all()
            .filter(|(_, conn)| conn.is_ready() && conn.duplicate_of.is_none())
            .map(|(_, conn)| conn.id.unwrap_or(UNKNOWN))
            .collect()
    }

    /// Whether `env` has said what it declares since it last connected.
    pub(crate) fn declares_known(&self, env: EnvironmentId) -> bool {
        self.overviewed.get(&env) == Some(&Overviewed::Known)
    }

    /// What the automation pages and notices draw of the app now.
    pub(crate) fn automations_stamp(&self) -> Stamp {
        let environments = self
            .environments
            .all()
            .filter(|(_, conn)| conn.duplicate_of.is_none())
            .map(|(slot, conn)| {
                let env = conn.id.unwrap_or(UNKNOWN);
                let member = self.member_key(slot, conn);
                Stamped {
                    env,
                    name: self.fleet_name_of(conn, member),
                    member,
                    contact: conn.connection,
                    revision: conn.store.automations_revision,
                    resubscriptions: conn.store.resubscriptions(),
                    overviewed: self.overviewed.get(&env).copied(),
                }
            })
            .collect();
        Stamp {
            environments,
            creating: self.creating.clone(),
        }
    }

    /// Every repository that declares an automation, as its Machine has it at
    /// `now`, milliseconds since the Unix epoch.
    pub(crate) fn automation_overview(&self, now: i64) -> Overview {
        let machines = self.automation_machines(None);
        let mut groups: BTreeMap<(String, Option<EnvironmentId>), Group<'_>> = BTreeMap::new();
        for (slot, conn) in self.environments.all() {
            if conn.duplicate_of.is_some() {
                continue;
            }
            let env = conn.id.unwrap_or(UNKNOWN);
            let outside = self.member_key(slot, conn).is_none();
            for project in conn.store.projects() {
                let Some(list) = conn.store.automations(project.id) else {
                    continue;
                };
                let name = project.name.to_string();
                let key = project.origin.clone();
                let identity = (
                    key.clone()
                        .unwrap_or_else(|| format!("{name} {}", project.id)),
                    outside.then_some(env),
                );
                let group = groups.entry(identity).or_insert_with(|| Group {
                    key,
                    pane: env,
                    machines: self.with_checkouts(&machines, project.id),
                    lists: Vec::new(),
                });
                group.lists.push(Listed {
                    env,
                    name,
                    list,
                    at_work: conn.store.active_pickups(project.id),
                });
            }
        }
        let mut repositories: Vec<_> = groups
            .values()
            .flat_map(|group| repositories(group, now))
            .collect();
        repositories.sort_by(|a, b| (&a.name, &a.runs_on).cmp(&(&b.name, &b.runs_on)));
        Overview {
            repositories,
            unreachable: unreachable(&machines),
            reading: machines.iter().any(|machine| {
                machine.contact == Connection::Ready && !self.declares_known(machine.env)
            }),
        }
    }
}

/// The names of the Machines that can't be reached or need an update.
fn unreachable(machines: &[Machine]) -> Vec<String> {
    let names: BTreeSet<&str> = machines
        .iter()
        .filter(|machine| {
            matches!(
                machine.contact,
                Connection::Unreachable | Connection::Incompatible
            )
        })
        .map(|machine| machine.name.as_str())
        .collect();
    names.into_iter().map(str::to_owned).collect()
}
