//! The choosing dialog's requests: what each reachable Environment declares,
//! and, on confirming, the switches and then the selection.

use std::time::Duration;

use ensemblr_client::{
    AutomationFailure, AutomationHost, AutomationList, AutomationView, Client, ClientError, Failure,
};
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};
use futures_util::StreamExt as _;
use futures_util::future::{self, Either};
use futures_util::stream::FuturesUnordered;
use gpui::{Context, SharedString, Task};

use super::{ChooseMachine, Loaded};
use crate::model::automation_machines::card::card;
use crate::model::automation_machines::choice::{Plan, Repo, Survey, plan};
use crate::model::workspaces::Store;
use crate::strings::failures;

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

/// An Environment to survey: what its Store holds and how to ask it.
struct Asked {
    env: EnvironmentId,
    repos: Vec<Repo>,
    client: Client,
}

/// What `asked`'s daemon declares.
async fn survey(asked: Asked) -> (EnvironmentId, Result<Survey, ClientError>) {
    let env = asked.env;
    let lists: Result<Vec<AutomationList>, ClientError> = asked.client.automation_overview().await;
    (
        env,
        lists.map(|lists| Survey {
            env,
            repos: asked.repos,
            lists,
        }),
    )
}

/// Why confirming stopped: the Project of the switch the daemon refused, none
/// when it was the selection, and what it said.
type Refused = (Option<ProjectId>, ClientError);

/// Turns each of `changes` on or off on `target`, then selects `machine`
/// through `chooser`; the first refusal stops it.
async fn apply(
    target: Client,
    chooser: Client,
    machine: MachineKey,
    changes: Vec<(ProjectId, AutomationView, bool)>,
) -> Result<AutomationHost, Refused> {
    for (project, view, on) in changes {
        let turned = if on {
            target
                .enable_automation(project, view.name, view.action.shown())
                .await
        } else {
            target.disable_automation(project, view.name).await
        };
        turned.map_err(|error| (Some(project), error))?;
    }
    chooser
        .select_automation_machine(machine)
        .await
        .map_err(|error| (None, error))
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
    /// Reads what the Fleet's members that answer declare, and plans. A member
    /// that hasn't answered within [`SURVEY_DEADLINE`] is left out; the plan
    /// keeps the boxes of `was`, the one shown before.
    pub(super) fn read(&self, was: Option<Plan>, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let target = self.env;
        let Some(io) = app.io().cloned() else {
            return;
        };
        let fleet = card(&app.automation_machines(None));
        let asked: Vec<Asked> = app
            .ready_clients()
            .into_iter()
            .filter(|(env, _)| fleet.members.iter().any(|member| member.env == *env))
            .filter_map(|(env, client)| {
                Some(Asked {
                    env,
                    repos: repos(env, app.store_for(env)?),
                    client,
                })
            })
            .collect();
        let selected = fleet.selected.map(|(env, _)| env);
        if !asked.iter().any(|asked| asked.env == target) {
            cx.spawn(async move |this, cx| {
                let _gone = this.update(cx, |this, cx| {
                    this.loaded = Loaded::Failed;
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        let mut running: FuturesUnordered<_> = asked
            .into_iter()
            .map(|asked| io.run(survey(asked)))
            .collect();
        let mut deadline = cx.background_executor().timer(SURVEY_DEADLINE);
        cx.spawn(async move |this, cx| {
            let mut own = None;
            let mut others = Vec::new();
            loop {
                let answer = match future::select(running.next(), &mut deadline).await {
                    Either::Left((Some(answer), _)) => answer,
                    Either::Left((None, _)) | Either::Right(_) => break,
                };
                match answer {
                    Some((env, Ok(survey))) if env == target => own = Some(survey),
                    Some((_, Ok(survey))) => others.push(survey),
                    Some((env, Err(error))) => {
                        tracing::warn!(%env, %error, "couldn't read an Environment's automations");
                    }
                    None => {}
                }
                #[cfg(test)]
                let _gone = this.update(cx, |this, _| this.answered += 1);
            }
            let _gone = this.update(cx, |this, cx| {
                this.loaded = own.map_or(Loaded::Failed, |own| {
                    let planned = plan(&own, &others, selected);
                    Loaded::Read(match &was {
                        Some(was) => planned.carrying(was),
                        None => planned,
                    })
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Turns the switches as ticked, then selects. A refusal leaves the
    /// dialog open and reads again, since switches before it were turned; an
    /// automation that changed meanwhile comes back unticked.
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
        let shown = plan.clone();
        let running = io.run(apply(target, chooser, machine.key, shown.changes()));
        self.changed = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = running
                .await
                .unwrap_or(Err((None, ClientError::Disconnected)));
            match answer {
                Ok(host) => {
                    let _gone = this.update(cx, |this, cx| {
                        this.app.update(cx, |app, cx| {
                            app.take_automation_host(chooser_env, host, cx);
                        });
                    });
                    Ok(true)
                }
                Err((project, error)) => {
                    let changed = project.zip(changed_by(&error));
                    let was = match changed {
                        Some((project, name)) => shown.ticked(project, name, false),
                        None => shown,
                    };
                    let _gone = this.update(cx, |this, cx| {
                        this.changed = changed;
                        this.loaded = Loaded::Reading;
                        this.read(Some(was), cx);
                        cx.notify();
                    });
                    match changed {
                        Some(_) => Ok(false),
                        None => Err(failures::of(&error).into()),
                    }
                }
            }
        })
    }
}
