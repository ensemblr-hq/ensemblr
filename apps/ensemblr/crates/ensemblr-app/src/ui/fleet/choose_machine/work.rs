//! The choosing dialog's requests: what each reachable Environment declares,
//! and, on confirming, the switches and then the selection.

use ensemblr_client::{AutomationFailure, AutomationList, Client, ClientError, Failure};
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::{AutomationName, EnvironmentId};
use gpui::{Context, SharedString, Task};

use super::{ChooseMachine, Loaded};
use crate::model::automation_machines::card::card;
use crate::model::automation_machines::choice::{Repo, Survey, plan};
use crate::model::workspaces::Store;
use crate::strings::failures;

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

/// Turns each of `changes` on or off on `target`, then selects `machine`
/// through `chooser`; the first refusal stops it.
async fn apply(
    target: Client,
    chooser: Client,
    machine: MachineKey,
    changes: Vec<(
        ensemblr_core::ProjectId,
        ensemblr_client::AutomationView,
        bool,
    )>,
) -> Result<ensemblr_client::AutomationHost, ClientError> {
    for (project, view, on) in changes {
        if on {
            target
                .enable_automation(project, view.name, view.action.shown())
                .await?;
        } else {
            target.disable_automation(project, view.name).await?;
        }
    }
    chooser.select_automation_machine(machine).await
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
    /// Reads what every Environment that answers declares, and plans.
    pub(super) fn read(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let target = self.env;
        let Some(io) = app.io().cloned() else {
            return;
        };
        let asked: Vec<Asked> = app
            .ready_clients()
            .into_iter()
            .filter_map(|(env, client)| {
                Some(Asked {
                    env,
                    repos: repos(env, app.store_for(env)?),
                    client,
                })
            })
            .collect();
        let selected = card(&app.automation_machines(None))
            .selected
            .map(|(env, _)| env);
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
        let running: Vec<_> = asked
            .into_iter()
            .map(|asked| io.run(survey(asked)))
            .collect();
        cx.spawn(async move |this, cx| {
            let mut own = None;
            let mut others = Vec::new();
            for answer in running {
                match answer.await {
                    Some((env, Ok(survey))) if env == target => own = Some(survey),
                    Some((_, Ok(survey))) => others.push(survey),
                    Some((env, Err(error))) => {
                        tracing::warn!(%env, %error, "couldn't read an Environment's automations");
                    }
                    None => {}
                }
            }
            let _gone = this.update(cx, |this, cx| {
                this.loaded = own.map_or(Loaded::Failed, |own| {
                    let planned = plan(&own, &others, selected);
                    Loaded::Read(
                        this.changed
                            .map(|name| planned.unticked(name))
                            .unwrap_or(planned),
                    )
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Turns the switches as ticked, then selects. An automation that changed
    /// meanwhile is read again, unticked, and the dialog stays.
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
        let running = io.run(apply(target, chooser, machine.key, plan.changes()));
        self.changed = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = running.await.unwrap_or(Err(ClientError::Disconnected));
            match answer {
                Ok(host) => {
                    let _gone = this.update(cx, |this, cx| {
                        this.app.update(cx, |app, cx| {
                            app.take_automation_host(chooser_env, host, cx);
                        });
                    });
                    Ok(true)
                }
                Err(error) => match changed_by(&error) {
                    Some(name) => {
                        let _gone = this.update(cx, |this, cx| {
                            this.changed = Some(name);
                            this.loaded = Loaded::Reading;
                            this.read(cx);
                            cx.notify();
                        });
                        Ok(false)
                    }
                    None => Err(failures::of(&error).into()),
                },
            }
        })
    }
}
