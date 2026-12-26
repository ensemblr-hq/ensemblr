//! The answers to the requests the registry handles by itself, one function
//! per family of requests.

use super::projects::answer_project;
use super::skills::answer_skills;
use super::{ConnectionId, misrouted};
use crate::automation::RunNow;
use crate::registry::Registry;
use crate::remembered;
use crate::restart::Plan;
use crate::{account, connectors, diagnostics, files, network, peer, published, storage, sync};
use concierge_protocol::{ConnectorChanges, Failure, Request, Response, SharedTask};
use std::sync::Arc;

/// Answers a request the registry handles by itself, in no particular
/// order with the requests around it.
pub(super) async fn answer(registry: Arc<Registry>, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::Updates(request) => return crate::updates::answer(&registry, request, None).await,
        Request::ListTasks { archived } => Response::Tasks {
            tasks: registry.list(archived).await?,
        },
        Request::CreateTask(new) => Response::Task {
            task: Box::new(registry.create(new).await?),
        },
        contents @ (Request::History { .. }
        | Request::Outputs { .. }
        | Request::TaskDirectories { .. }
        | Request::FindFiles { .. }
        | Request::Search { .. }) => return answer_contents(&registry, contents).await,
        claude @ (Request::CheckSetup | Request::FixHarness(_)) => {
            return answer_claude(&registry, claude).await;
        }
        Request::Media(request) => return crate::media::answer(&registry, request).await,
        Request::CheckGrants => Response::Grants {
            statuses: registry.check_grants().await,
        },
        settings @ (Request::NewTaskDefaults
        | Request::SetNewTaskDefaults { .. }
        | Request::SetDefaultAccount { .. }
        | Request::StarModel(_)
        | Request::Diagnostics
        | Request::NetworkSettings
        | Request::SetNetworkSettings { .. }) => return answer_settings(&registry, settings).await,
        storage @ (Request::Storage | Request::TaskStorage { .. } | Request::TrashFiles { .. }) => {
            return answer_storage(&registry, storage).await;
        }
        published @ (Request::Publish { .. }
        | Request::PublishedCopies { .. }
        | Request::Unpublish { .. }
        | Request::RemoveFromServer { .. }
        | Request::MoveToAccount(_)
        | Request::AccountReach { .. }
        | Request::CollaboratorKeys(_)) => return answer_published(&registry, published).await,
        request => return answer_management(&registry, request).await,
    })
}

/// Answers Connector, Account, restart, Folder, Skill and automation requests.
async fn answer_management(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        connectors @ (Request::Connectors { .. }
        | Request::SetConnectors(_)
        | Request::SetEnsemblrTask { .. }
        | Request::SetEnsemblrProjects(_)
        | Request::ListEnsemblrProjects) => {
            return answer_connectors(registry, connectors).await;
        }
        request if account::is_account(&request) => {
            return answer_account(registry, request).await;
        }
        restart @ (Request::RestartWhenIdle { .. }
        | Request::CancelRestart
        | Request::RestartStatus) => answer_restart(registry, &restart),
        Request::MapFolder {
            target,
            folder,
            path,
        } => {
            registry
                .map_folder(target, &folder, path.as_deref())
                .await?;
            Response::Done
        }
        skills @ (Request::ListSkills
        | Request::ReadSkill { .. }
        | Request::SaveSkill { .. }
        | Request::SetSkillEnabled { .. }
        | Request::DeleteSkill { .. }) => return answer_skills(registry, skills).await,
        automation => return answer_automation(registry, automation).await,
    })
}

/// Answers a request about the Accounts. Signing out deletes the Account's
/// stream here, so it is refused while its server doesn't hold all of it,
/// unless the user signs out on this Machine only (ADR 0097).
async fn answer_account(registry: &Registry, request: Request) -> Result<Response, Failure> {
    // An Account another Machine signed this one out of is only removed
    // from this Machine: its server no longer has the Machine.
    if let Request::SignOutAccount { account, force } = request
        && registry.shared.accounts.is_away(account)
    {
        sync::remove_away(registry, account, force).await?;
        return account::answer(&registry.shared.accounts, Request::Accounts).await;
    }
    if let Some(leaving) = leaving_unforced(registry, &request) {
        sync::refuse_unsent(registry, leaving).await?;
    }
    let answer = account::answer(&registry.shared.accounts, request).await;
    // A sign-in that took a stream over moved events between streams.
    for task in registry.shared.accounts.take_taken_over() {
        registry.remote_events(task, Vec::new(), true).await;
    }
    answer
}

/// The Account `request` signs this Machine out of without `force`, if it
/// does: a sign-out, or signing out this Machine's own stream from the list
/// of the Account's Machines.
fn leaving_unforced(registry: &Registry, request: &Request) -> Option<concierge_core::AccountId> {
    match request {
        Request::SignOutAccount {
            account,
            force: false,
        } => Some(*account),
        Request::SignOutMachine { account, machine } => registry
            .shared
            .accounts
            .get(*account)
            .filter(|known| known.stream == *machine)
            .map(|_| *account),
        _ => None,
    }
}

/// Answers a request for what Tasks hold: a Task's history, its outputs,
/// its directories, the files it could attach, and a search of every Task.
///
/// `answer` sends only those requests here. `registry` is the daemon and
/// `request` what was asked. Returns the answer.
///
/// # Errors
///
/// A [`Failure`] when the request can't be answered.
async fn answer_contents(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::History {
            task,
            before,
            limit,
        } => Response::History {
            page: registry.history(task, before, limit).await?,
        },
        Request::Outputs { task } => Response::Outputs {
            outputs: registry.shared.outputs(task).await?,
        },
        Request::TaskDirectories { task } => Response::TaskDirectories {
            directories: registry.task_directories(task).await?,
        },
        Request::FindFiles { task, query, limit } => Response::Files {
            files: files::find(registry, task, &query, limit).await?,
        },
        Request::Search { query, limit } => Response::SearchResults {
            hits: registry.search(query, limit).await?,
        },
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about what reaches a Sync server: a Task's Published
/// copies, removing a deleted Task from the server (ADR 0095), moving a
/// thing to another Account and what a message takes to one (ADR 0097).
async fn answer_published(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::Publish { task } => Response::PublishedCopies {
            copies: published::publish(registry, task).await?,
        },
        Request::PublishedCopies { task } => Response::PublishedCopies {
            copies: published::copies(registry, task).await?,
        },
        Request::Unpublish { task, id } => Response::PublishedCopies {
            copies: published::unpublish(registry, task, &id).await?,
        },
        Request::RemoveFromServer { task } => {
            sync::remove_from_server(registry, task).await?;
            Response::Done
        }
        Request::MoveToAccount(request) => {
            sync::move_thing(registry, request).await?;
            Response::Done
        }
        Request::AccountReach { task, paths } => Response::AccountReach {
            warnings: account::reach::warnings(registry, task, paths).await?,
        },
        Request::CollaboratorKeys(SharedTask { task }) => Response::CollaboratorKeys {
            keys: sync::collaborator_keys(&registry.shared, task).await?,
        },
        // `answer` sends only these requests here.
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about Connectors: what each scope gets, and changing
/// it (ADR 0056).
async fn answer_connectors(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::SetConnectors(ConnectorChanges {
            scope,
            replace,
            changes,
        }) => {
            connectors::set(registry, scope, replace, changes).await?;
            Response::Done
        }
        Request::Connectors { scope } => Response::Connectors {
            report: Box::new(connectors::report(&registry.shared, scope).await?),
        },
        // The Bridge Task (ADR 0124).
        Request::SetEnsemblrTask { task } => {
            crate::ensemblr::set_task(&registry.shared, task).await?;
            Response::Done
        }
        Request::SetEnsemblrProjects(links) => {
            registry.set_ensemblr_projects(links).await?;
            Response::Done
        }
        Request::ListEnsemblrProjects => Response::EnsemblrProjects {
            projects: crate::ensemblr::list_projects(&registry.shared).await?,
        },
        // `answer` sends only Connectors' requests here.
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about the user's `claude`: checking it, and signing
/// in to it (ADR 0050).
async fn answer_claude(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::FixHarness(fix) => {
            registry.fix_harness(fix).await?;
            Response::Done
        }
        // `CheckSetup`, the one request about the Harnesses left.
        _ => Response::Setup {
            check: Box::new(registry.check_setup().await),
        },
    })
}

/// Answers a request from Settings: the defaults new Tasks start with, the
/// daemon's diagnostics (ADR 0040), and the hosts sandboxes reach
/// (ADR 0048). `registry` is the daemon's state and `request` one of those;
/// any other is answered as `NewTaskDefaults`. Returns the answer, or what
/// reading or storing it failed with.
async fn answer_settings(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::NetworkSettings => Response::NetworkSettings {
            settings: Box::new(network::read(&registry.shared).await),
        },
        Request::SetNetworkSettings { allow, servers } => Response::NetworkSettings {
            settings: Box::new(network::set(&registry.shared, allow, servers).await?),
        },
        Request::SetNewTaskDefaults { defaults } => {
            let defaults = remembered::set(&registry.shared, defaults).await?;
            defaults_answer(&registry.shared, defaults).await?
        }
        Request::SetDefaultAccount { account } => {
            let defaults = remembered::set_default_account(&registry.shared, account).await?;
            defaults_answer(&registry.shared, defaults).await?
        }
        Request::StarModel(star) => {
            remembered::starred::set(&registry.shared, star).await?;
            let defaults = remembered::read(&registry.shared).await?;
            defaults_answer(&registry.shared, defaults).await?
        }
        Request::Diagnostics => Response::Diagnostics {
            diagnostics: Box::new(diagnostics::gather(registry).await),
        },
        _ => {
            let defaults = remembered::read(&registry.shared).await?;
            defaults_answer(&registry.shared, defaults).await?
        }
    })
}

/// The defaults answer: `defaults`, the models each installed Harness last
/// offered, and the starred models (ADR 0144).
async fn defaults_answer(
    shared: &crate::registry::Shared,
    defaults: concierge_protocol::NewTaskDefaults,
) -> Result<Response, Failure> {
    let installed_harnesses = shared.installed_harnesses();
    let harness_models = installed_harnesses
        .iter()
        .map(|harness| concierge_protocol::HarnessModels {
            harness: *harness,
            models: shared.offered_by(*harness).models(),
        })
        .collect();
    Ok(Response::NewTaskDefaults {
        defaults,
        models: shared.offered.models(),
        installed_harnesses,
        starred_models: remembered::starred::read(&shared.store)
            .await?
            .keys()
            .to_vec(),
        harness_models,
    })
}

/// Answers a request about what Concierge keeps on disk (ADR 0051).
async fn answer_storage(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::TaskStorage { task } => Response::TaskStorage {
            task: Box::new(storage::task_storage(registry, task).await?),
        },
        Request::TrashFiles { paths } => Response::Trashed {
            outcome: Box::new(storage::trash(registry, paths).await?),
        },
        // `Storage`, the one request about storage left.
        _ => Response::Storage {
            report: Box::new(storage::report(registry).await?),
        },
    })
}

/// Answers `request` about restarting the daemon whose Tasks `registry`
/// holds (ADR 0025): a restart, its cancelling, or `RestartStatus`.
fn answer_restart(registry: &Registry, request: &Request) -> Response {
    let shared = &registry.shared;
    let busy = || u32::try_from(shared.busy_tasks()).unwrap_or(u32::MAX);
    match request {
        &Request::RestartWhenIdle { now } => {
            let waiting = if now { 0 } else { busy() };
            tracing::info!(now, waiting, "a client asked the daemon to restart");
            shared.restart.request(now);
            Response::Restarting { waiting }
        }
        Request::CancelRestart => {
            shared.restart.cancel();
            Response::Done
        }
        _ => match shared.restart.pending() {
            Plan::Stay => Response::Done,
            Plan::Now => Response::Restarting { waiting: 0 },
            Plan::WhenIdle => Response::Restarting { waiting: busy() },
        },
    }
}

/// Answers an overlay host about Computer use.
///
/// Consent and the overlay's acknowledgement count only from a host on a
/// process outside every Task (ADR 0022); stopping counts from anyone.
pub(super) fn answer_computer_use(
    registry: &Registry,
    from: ConnectionId,
    peer: Option<i32>,
    request: Request,
) -> Result<Response, Failure> {
    let broker = &registry.shared.computer_use;
    match request {
        Request::AnswerComputerUseConsent {
            task,
            request,
            allow,
        } => {
            peer::may_host(peer)?;
            broker.answer(from, task, &request, allow)?;
        }
        Request::OverlayShown { task } => {
            peer::may_host(peer)?;
            broker.overlay_shown(from, task)?;
        }
        Request::StopComputerUse { task } => broker.stop(task),
        other => return Err(misrouted(&other)),
    }
    Ok(Response::Done)
}

/// Answers a request about Automations and their Runs.
async fn answer_automation(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::ListAutomations => Response::Automations {
            automations: registry.automations().await?,
        },
        Request::CreateAutomation {
            spec,
            connectors,
            account,
        } => Response::Automation {
            automation: Box::new(
                registry
                    .create_automation(spec, connectors, account)
                    .await?,
            ),
        },
        Request::UpdateAutomation {
            automation,
            spec,
            connectors,
        } => Response::Automation {
            automation: Box::new(
                registry
                    .update_automation(automation, spec, connectors)
                    .await?,
            ),
        },
        Request::SetAutomationEnabled {
            automation,
            enabled,
        } => Response::Automation {
            automation: Box::new(registry.set_automation_enabled(automation, enabled).await?),
        },
        Request::PlaceAutomation { automation, before } => {
            registry.place_automation(automation, before).await?;
            Response::Done
        }
        Request::DeleteAutomation { automation } => {
            registry.delete_automation(automation).await?;
            Response::Done
        }
        Request::RotateWebhookSecret { automation } => Response::Automation {
            automation: Box::new(registry.rotate_webhook_secret(automation).await?),
        },
        run => return answer_run(registry, run).await,
    })
}

/// Answers a request about an Automation's Runs.
async fn answer_run(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::AutomationRuns { automation, limit } => Response::Runs {
            runs: registry.automation_runs(automation, limit).await?,
        },
        Request::RunOfTask { task } => Response::RunOfTask {
            run: registry.run_of_task(task).await?,
        },
        Request::RunAutomationNow { automation } => {
            match registry.run_automation_now(automation).await? {
                RunNow::Started(run) => Response::Run { run },
                RunNow::Requested { machines } => Response::RunRequested { machines },
            }
        }
        Request::TriggerAutomation { automation } => Response::Run {
            run: registry.trigger_automation(automation).await?,
        },
        project => return answer_project(registry, project).await,
    })
}
