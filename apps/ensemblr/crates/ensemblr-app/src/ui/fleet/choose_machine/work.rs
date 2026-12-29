//! The choosing dialog's requests: what each reachable Environment declares,
//! and, on confirming, the switches and then the selection.

use std::collections::BTreeMap;
use std::time::Duration;

use ensemblr_client::{
    AutomationFailure, AutomationHost, AutomationList, AutomationView, Client, ClientError,
    Failure, ShownMachines,
};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};
use futures_util::StreamExt as _;
use futures_util::future::{self, Either};
use futures_util::stream::FuturesUnordered;
use gpui::{Context, SharedString, Task};

use super::{ChooseMachine, Loaded};
use crate::model::automation_machines::card::card;
use crate::model::automation_machines::choice::{Moving, Offered, Plan, Repo, Survey, plan};
use crate::model::automation_machines::scope::Scope;
use crate::model::automation_machines::{fleet_host, said};
use crate::model::workspaces::Store;
use crate::strings::{automation_machines as words, failures};

/// How long the dialog waits, over all its reads, before it shows the plan
/// without the Machines that haven't answered.
pub(super) const SURVEY_DEADLINE: Duration = Duration::from_secs(5);

/// The repositories `store` holds, as the dialog names them.
fn repos(env: EnvironmentId, store: &Store) -> Vec<Repo> {
    store
        .projects()
        .map(|project| {
            let origin = project.origin.as_deref();
            Repo {
                project: project.id,
                key: origin.map_or_else(|| format!("{env}/{}", project.id), str::to_owned),
                label: origin
                    .and_then(|origin| origin.split_once('/'))
                    .map_or_else(|| project.name.to_string(), |(_, path)| path.to_owned()),
            }
        })
        .collect()
}

/// One answer of a survey: the Environment, the Project when only its list was
/// asked for, and the lists.
type Answer = (
    EnvironmentId,
    Option<ProjectId>,
    Result<Vec<AutomationList>, ClientError>,
);

/// Asks `env` for its cached lists, or for `project`'s alone, refreshed.
///
/// Must run on the I/O runtime.
async fn ask(client: Client, env: EnvironmentId, project: Option<ProjectId>) -> Answer {
    let lists = match project {
        Some(project) => client.refresh_automations(project).await.map(|it| vec![it]),
        None => client.automation_overview().await,
    };
    (env, project, lists)
}

/// Whether `list` declares a pickup whose repository was never read.
fn lacks_details(list: &AutomationList) -> bool {
    let picks_up = |view: &AutomationView| matches!(view.action, Action::Pickup { .. });
    list.repository.is_none() && list.automations.iter().any(picks_up)
}

/// Where confirming stopped.
struct Stopped {
    /// What refused a switch or the selection.
    error: ClientError,
    /// The Project of the switch that was refused.
    project: Option<ProjectId>,
    /// The switches turned before.
    switched: Vec<(ProjectId, AutomationName)>,
}

/// What confirming asks the Fleet for.
struct Choice {
    /// The repositories it names; none for the default.
    repositories: Vec<String>,
    /// The Machine; none to follow the default.
    key: Option<MachineKey>,
    /// Which Machines the dialog shows as running them.
    shown: ShownMachines,
}

/// Why `error` stopped confirming, in words.
fn refusal(error: &ClientError) -> String {
    match error {
        ClientError::Daemon(Failure::Automation(AutomationFailure::SelectionChanged)) => {
            words::STALE.get().to_owned()
        }
        _ => failures::of(error),
    }
}

/// Turns each of `changes` on or off on `target`, then makes `choice` through
/// `chooser`. Nothing is turned when `chooser` knows of other Machines than were
/// shown; its daemon checks that again, against the whole Fleet, as it selects.
///
/// # Errors
///
/// What it stopped at, and the switches turned by then.
async fn apply(
    target: Client,
    chooser: Client,
    choice: Choice,
    changes: Vec<(ProjectId, Offered)>,
) -> Result<AutomationHost, Box<Stopped>> {
    let mut switched = Vec::new();
    let stopped = |error, project, switched| {
        Box::new(Stopped {
            error,
            project,
            switched,
        })
    };
    match chooser.automation_host().await {
        Ok(host) if ShownMachines::of(&host, &choice.repositories) == choice.shown => {}
        Ok(_) => {
            let stale = Failure::Automation(AutomationFailure::SelectionChanged);
            return Err(stopped(ClientError::Daemon(stale), None, switched));
        }
        Err(error) => return Err(stopped(error, None, switched)),
    }
    for (project, offered) in changes {
        let name = offered.view.name;
        let turned = if offered.ticked {
            target.enable_automation(project, name, offered.shown).await
        } else {
            target.disable_automation(project, name).await
        };
        if let Err(error) = turned {
            return Err(stopped(error, Some(project), switched));
        }
        switched.push((project, name));
    }
    chooser
        .select_automation_repositories(choice.repositories, choice.key, Some(choice.shown))
        .await
        .map_err(|error| stopped(error, None, switched))
}

/// The switches in `turned` on the Machine `target`, named as `plan` shows
/// them; `None` when there are none.
fn switched(target: &str, turned: &[(ProjectId, AutomationName)], plan: &Plan) -> Option<String> {
    let names: Vec<String> = turned
        .iter()
        .map(|(project, name)| {
            let offer = plan.offers.iter().find(|offer| offer.project == *project);
            offer.map_or_else(
                || name.to_string(),
                |offer| format!("{name} ({})", offer.label),
            )
        })
        .collect();
    (!names.is_empty()).then(|| words::switched(target, &names))
}

/// The automation whose refusal says it changed since it was shown.
const fn changed_by(error: &ClientError) -> Option<AutomationName> {
    match error {
        ClientError::Daemon(Failure::Automation(AutomationFailure::CommandChanged {
            automation,
        })) => Some(*automation),
        _ => None,
    }
}

impl ChooseMachine {
    /// Reads what the Fleet's members that answer declare, and plans; at the
    /// target, the pickup details that are missing of the repositories the
    /// choice moves are read too. The plan is made of what has arrived by
    /// [`SURVEY_DEADLINE`], so details that are late leave the cached list. It
    /// keeps the boxes of `was`, the one shown before.
    pub(super) fn read(&self, was: Option<Plan>, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let target = self.env;
        let Some(io) = app.io().cloned() else {
            return;
        };
        let fleet = card(&app.automation_machines(None));
        let list = app.fleet().list();
        let asked: BTreeMap<EnvironmentId, (Client, Survey)> = app
            .ready_clients()
            .into_iter()
            .filter(|(env, _)| fleet.members.iter().any(|member| member.env == *env))
            .filter_map(|(env, client)| {
                let repos = repos(env, app.store_for(env)?);
                let lists = Vec::new();
                Some((env, (client, Survey { env, repos, lists })))
            })
            .collect();
        let Some((_, survey)) = asked.get(&target) else {
            cx.spawn(async move |this, cx| {
                let _gone = this.update(cx, |this, cx| {
                    this.loaded = Loaded::Failed;
                    cx.notify();
                });
            })
            .detach();
            return;
        };
        let moved: Vec<ProjectId> = survey
            .repos
            .iter()
            .filter(|repo| self.scope.moves(&repo.key, list))
            .map(|repo| repo.project)
            .collect();
        let mut running: FuturesUnordered<_> = asked
            .iter()
            .map(|(env, (client, _))| io.run(ask(client.clone(), *env, None)))
            .collect();
        let mut deadline = cx.background_executor().timer(SURVEY_DEADLINE);
        cx.spawn(async move |this, cx| {
            let mut surveys: BTreeMap<EnvironmentId, Survey> = BTreeMap::new();
            loop {
                let answer = match future::select(running.next(), &mut deadline).await {
                    Either::Left((Some(answer), _)) => answer,
                    Either::Left((None, _)) | Either::Right(_) => break,
                };
                match (answer, asked.get(&target)) {
                    (Some((env, project, Ok(lists))), Some((client, _))) => {
                        if env == target && project.is_none() {
                            let cold = lists.iter().filter(|list| lacks_details(list));
                            running.extend(
                                cold.map(|list| list.project)
                                    .filter(|project| moved.contains(project))
                                    .map(|it| io.run(ask(client.clone(), env, Some(it)))),
                            );
                        }
                        let before = surveys
                            .remove(&env)
                            .or_else(|| asked.get(&env).map(|(_, survey)| survey.clone()));
                        if let Some(next) = before.map(|before| before.with(lists)) {
                            surveys.insert(env, next);
                        }
                    }
                    (Some((env, _, Err(error))), _) => {
                        tracing::warn!(%env, %error, "couldn't read an Environment's automations");
                    }
                    _ => {}
                }
                #[cfg(test)]
                let _gone = this.update(cx, |this, _| this.answered += 1);
            }
            let own = surveys.remove(&target);
            let others: Vec<Survey> = surveys.into_values().collect();
            let _gone = this.update(cx, |this, cx| {
                this.take_in(own.as_ref(), &others, was.as_ref(), cx);
            });
        })
        .detach();
    }

    /// Plans from what the target, if it answered, and the `others` declare,
    /// with the boxes of `was`, and keeps which Machines the plan is made on.
    fn take_in(
        &mut self,
        own: Option<&Survey>,
        others: &[Survey],
        was: Option<&Plan>,
        cx: &mut Context<'_, Self>,
    ) {
        let machines = self.app.read(cx).automation_machines(None);
        let host = fleet_host(&machines);
        let shown = host.map_or_else(ShownMachines::default, |host| {
            ShownMachines::of(host, self.scope.named())
        });
        let includes = |key: &str| {
            let stays = self.scope == Scope::Default && shown.own.contains_key(key);
            self.scope.moves(key, None) && !stays
        };
        let runs_on = |key: &str| {
            said(host?, Some(key))
                .selected
                .map(|machine| machine.environment)
        };
        let moving = Moving {
            includes: &includes,
            selected: &runs_on,
        };
        self.loaded = own.map_or(Loaded::Failed, |own| {
            let planned = plan(own, others, &moving);
            Loaded::Read(match was {
                Some(was) => planned.carrying(was),
                None => planned,
            })
        });
        self.shown = shown;
        cx.notify();
    }

    /// Turns the switches as ticked, then selects. A refusal leaves the
    /// dialog open, names the switches turned before it and reads again; an
    /// automation that changed meanwhile comes back unticked. Once the dialog
    /// was dismissed, the answer says all of it. A plan made on other Machines
    /// than run things now turns nothing.
    pub(super) fn confirm(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let app = self.app.read(cx);
        let Loaded::Read(plan) = &self.loaded else {
            return Task::ready(Ok(false));
        };
        let machine = card(&app.automation_machines(None))
            .members
            .into_iter()
            .find(|member| member.env == self.env);
        let (Some(io), Some(target), Some((chooser_env, chooser)), Some(machine)) = (
            app.io().cloned(),
            app.client_for(self.env).cloned(),
            app.automation_chooser(),
            machine,
        ) else {
            return Task::ready(Err(failures::of(&ClientError::Disconnected).into()));
        };
        let plan = plan.clone();
        let key = self.scope.sent(machine.key);
        let choice = Choice {
            repositories: self.scope.named().to_vec(),
            shown: ShownMachines {
                default: key.map_or(Some(machine.key), |_| self.shown.default),
                own: self.shown.own.clone(),
            },
            key,
        };
        let running = io.run(apply(target, chooser, choice, plan.changes()));
        self.changed = None;
        self.switched = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = running.await.unwrap_or_else(|| {
                Err(Box::new(Stopped {
                    error: ClientError::Disconnected,
                    project: None,
                    switched: Vec::new(),
                }))
            });
            let stopped = match answer {
                Ok(host) => {
                    let _gone = this.update(cx, |this, cx| {
                        this.app.update(cx, |app, cx| {
                            app.take_automation_host(chooser_env, host, cx);
                        });
                    });
                    return Ok(true);
                }
                Err(stopped) => stopped,
            };
            let switched = switched(&machine.name, &stopped.switched, &plan);
            let changed = stopped.project.zip(changed_by(&stopped.error));
            let why = match changed {
                Some((_, name)) => words::changed_meanwhile(name.as_str()),
                None => refusal(&stopped.error),
            };
            let was = match changed {
                Some((project, name)) => plan.ticked(project, name, false),
                None => plan,
            };
            let lines: Vec<String> = std::iter::once(why).chain(switched.clone()).collect();
            let seen = this.update(cx, |this, cx| {
                this.changed = changed;
                this.switched = switched.filter(|_| changed.is_some());
                this.loaded = Loaded::Reading;
                this.read(Some(was), cx);
                cx.notify();
                !this.dismissed
            });
            if changed.is_some() && seen.unwrap_or(false) {
                return Ok(false);
            }
            Err(lines.join(" ").into())
        })
    }
}
