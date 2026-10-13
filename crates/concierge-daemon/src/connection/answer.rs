//! The answers to the requests the registry handles by itself, one function
//! per family of requests.

use super::{ConnectionId, misrouted};
use crate::automation::RunNow;
use crate::registry::Registry;
use crate::remembered;
use crate::restart::PendingRestart;
use crate::{account, connectors, diagnostics, files, network, peer, storage};
use concierge_protocol::{Failure, Request, Response};
use std::sync::Arc;

/// Answers a request the registry handles by itself, in no particular
/// order with the requests around it.
pub(super) async fn answer(registry: Arc<Registry>, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::ListTasks { archived } => Response::Tasks {
            tasks: registry.list(archived).await?,
        },
        Request::CreateTask {
            access,
            approval_mode,
            project,
            folders,
            grants,
        } => Response::Task {
            task: registry
                .create(access, approval_mode, project, folders, grants)
                .await?,
        },
        contents @ (Request::History { .. }
        | Request::Outputs { .. }
        | Request::TaskDirectories { .. }
        | Request::FindFiles { .. }
        | Request::Search { .. }) => return answer_contents(&registry, contents).await,
        claude @ (Request::CheckClaude | Request::SignInClaude { .. } | Request::CancelSignIn) => {
            return answer_claude(&registry, claude).await;
        }
        Request::CheckGrants => Response::Grants {
            statuses: registry.check_grants().await,
        },
        settings @ (Request::NewTaskDefaults
        | Request::SetNewTaskDefaults { .. }
        | Request::Diagnostics
        | Request::NetworkSettings
        | Request::SetNetworkSettings { .. }) => return answer_settings(&registry, settings).await,
        storage @ (Request::Storage | Request::TaskStorage { .. } | Request::TrashFiles { .. }) => {
            return answer_storage(&registry, storage).await;
        }
        connectors @ (Request::Connectors { .. } | Request::SetConnectors { .. }) => {
            return answer_connectors(&registry, connectors).await;
        }
        request if account::is_account(&request) => {
            return account::answer(&registry.shared.account, request).await;
        }
        restart @ (Request::RestartWhenIdle { .. }
        | Request::CancelRestart
        | Request::RestartStatus) => answer_restart(&registry, &restart),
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
        automation => return answer_automation(&registry, automation).await,
    })
}

/// Answers a request for what Tasks hold: a Task's history, its outputs,
/// its directories, the files it could attach, and a search of every Task.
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
            outputs: registry.outputs(task).await?,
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
        // `answer` sends only these requests here.
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about Connectors: what each scope gets, and changing
/// it (ADR 0056).
async fn answer_connectors(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::SetConnectors {
            scope,
            replace,
            changes,
        } => {
            connectors::set(registry, scope, replace, changes).await?;
            Response::Done
        }
        Request::Connectors { scope } => Response::Connectors {
            report: Box::new(connectors::report(&registry.shared, scope).await?),
        },
        // `answer` sends only Connectors' requests here.
        other => return answer_automation(registry, other).await,
    })
}

/// Answers a request about the user's `claude`: checking it, and signing
/// in to it (ADR 0050).
async fn answer_claude(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::SignInClaude { method } => {
            registry.sign_in_claude(method).await?;
            Response::Done
        }
        Request::CancelSignIn => {
            registry.cancel_sign_in().await;
            Response::Done
        }
        // `CheckClaude`, the one request about `claude` left.
        _ => Response::Claude {
            check: Box::new(registry.check_claude().await),
        },
    })
}

/// Answers a request from Settings: the defaults new Tasks start with, the
/// daemon's diagnostics (ADR 0040), and the hosts sandboxes reach
/// (ADR 0048).
async fn answer_settings(registry: &Registry, request: Request) -> Result<Response, Failure> {
    Ok(match request {
        Request::NetworkSettings => Response::NetworkSettings {
            settings: Box::new(network::read(&registry.shared).await),
        },
        Request::SetNetworkSettings { allow, servers } => Response::NetworkSettings {
            settings: Box::new(network::set(&registry.shared, allow, servers).await?),
        },
        Request::SetNewTaskDefaults { defaults } => Response::NewTaskDefaults {
            defaults: remembered::set(&registry.shared, defaults).await?,
            models: registry.shared.offered.models(),
        },
        Request::Diagnostics => Response::Diagnostics {
            diagnostics: Box::new(diagnostics::gather(registry).await),
        },
        // `NewTaskDefaults`, the one request from Settings left.
        _ => Response::NewTaskDefaults {
            defaults: remembered::read(&registry.shared.store).await?,
            models: registry.shared.offered.models(),
        },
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

/// Answers a request about restarting the daemon (ADR 0025).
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
        // `RestartStatus`, the one request about restarting left.
        _ => match shared.restart.pending() {
            PendingRestart::None => Response::Done,
            PendingRestart::Now => Response::Restarting { waiting: 0 },
            PendingRestart::WhenIdle => Response::Restarting { waiting: busy() },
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
        Request::CreateAutomation { spec, connectors } => Response::Automation {
            automation: Box::new(registry.create_automation(spec, connectors).await?),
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
                RunNow::Requested { home } => Response::RunRequested { home },
            }
        }
        Request::TriggerAutomation { automation } => Response::Run {
            run: registry.trigger_automation(automation).await?,
        },
        project => return answer_project(registry, project).await,
    })
}

/// Answers a request about Projects.
pub(super) async fn answer_project(
    registry: &Registry,
    request: Request,
) -> Result<Response, Failure> {
    let project = match request {
        Request::ListProjects => {
            return Ok(Response::Projects {
                projects: registry.projects().await?,
            });
        }
        Request::OpenInstructions { project } => {
            return Ok(Response::Instructions {
                path: registry.open_instructions(project).await?,
            });
        }
        Request::DeleteProject { project } => {
            registry.delete_project(project).await?;
            return Ok(Response::Done);
        }
        Request::CreateProject { name, folders } => registry.create_project(name, folders).await?,
        Request::RenameProject { project, name } => registry.rename_project(project, name).await?,
        Request::AttachProjectFolder { project, path } => {
            registry.attach_project_folder(project, &path).await?
        }
        Request::DetachProjectFolder { project, path } => {
            registry.detach_project_folder(project, &path).await?
        }
        order => return answer_order(registry, order).await,
    };
    Ok(Response::Project { project })
}

/// Answers a request that pins or unpins a Task, or places a Task or a
/// Project in its list (ADR 0028, 0030). These take their turn with each
/// other, not with the Task's other requests: placing one reads where the
/// others sit.
async fn answer_order(registry: &Registry, request: Request) -> Result<Response, Failure> {
    match request {
        Request::PinTask { task, before } => registry.pin(task, before).await?,
        Request::UnpinTask { task } => registry.unpin(task).await?,
        Request::PlaceTask {
            task,
            next_to,
            below,
        } => registry.place_task(task, next_to, below).await?,
        Request::PlaceProject { project, before } => {
            registry.place_project(project, before).await?;
        }
        other => return Err(misrouted(&other)),
    }
    Ok(Response::Done)
}
