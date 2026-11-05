//! What a client sends for an Automation, checked and made into one, and
//! an Automation made back into what clients see.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use concierge_core::{
    Automation, AutomationId, Folder, FolderMode, Name, Project, RunMachines, Schedule,
    TaskDefinition, Trigger, WebhookSecret,
};
use concierge_protocol::{
    AutomationInfo, AutomationSpec, Failure, FailureKind, RunMachinesSpec, TriggerSpec, WebhookInfo,
};

use super::schedule::parse_cron;
use super::state::{TriggerState, trigger_state};
use crate::folder;
use crate::grants;
use crate::registry::Registry;
use crate::task::record::folder_paths;

/// How many random bytes a webhook secret is made of. Hex-encoded, they
/// are twice as many characters.
const SECRET_BYTES: usize = 32;

impl Registry {
    /// The Automation `id` that `spec` describes, running on the Run
    /// machines the spec picks, or on `machines` when it picks none. It
    /// stays turned on or off as `previous` was, and a new one starts turned
    /// on. A webhook Trigger keeps the secret `previous` had, and otherwise
    /// gets a new one.
    pub(super) async fn build_automation(
        &self,
        id: AutomationId,
        machines: RunMachines,
        spec: AutomationSpec,
        previous: Option<&Automation>,
    ) -> Result<Automation, Failure> {
        let machines = run_machines(spec.machines.as_ref(), machines)?;
        let name =
            Name::new(spec.name).map_err(|_| invalid("An Automation needs a name.".to_owned()))?;
        let access = grants::access_with(spec.access, &spec.grants)?;
        let mut definition = TaskDefinition::new(spec.prompt, access, spec.approval_mode)
            .map_err(|error| invalid(error.to_string()))?;
        let project = match spec.project {
            Some(project) => Some(self.project(project).await?),
            None => None,
        };
        if let Some(project) = &project {
            definition = definition.in_project(project.id());
        }
        let known = previous.map_or(&[][..], |previous| previous.definition().folders());
        for path in &spec.folders {
            definition = definition.with_folder(folder_at(path, known).await?);
        }
        let previous_marks =
            previous.map_or(&[][..], |previous| previous.definition().read_only_marks());
        for marked in kept_marks(
            &definition,
            project.as_ref(),
            previous_marks,
            &spec.read_only,
        )
        .await?
        {
            definition = definition.with_folder_mode(marked, FolderMode::ReadOnly);
        }
        let trigger = build_trigger(spec.trigger, previous).await?;
        let enabled = previous.is_none_or(Automation::enabled);
        Ok(Automation::new(id, name, definition, trigger, machines).with_enabled(enabled))
    }

    /// `automation` as a client sees it. `last_run` is when its latest Run
    /// started. One turned off isn't armed and has no next run.
    pub(super) fn automation_info(
        &self,
        automation: &Automation,
        last_run: Option<u64>,
    ) -> AutomationInfo {
        let state = if automation.enabled() {
            self.shared
                .triggers
                .state(automation.id())
                .unwrap_or_else(|| trigger_state(automation.trigger()))
        } else {
            TriggerState {
                armed: false,
                problem: None,
                next_run: None,
            }
        };
        AutomationInfo {
            id: automation.id(),
            slug: automation.slug().to_string(),
            spec: spec_of(automation),
            machine_names: automation
                .machines()
                .chosen()
                .unwrap_or_default()
                .iter()
                .map(|machine| crate::sync::machine_name(&self.shared, *machine))
                .collect(),
            runs_here: self.shared.store.runs_here(automation),
            account: self
                .shared
                .store
                .home_now(&concierge_store::Thing::Automation(automation.id())),
            enabled: automation.enabled(),
            armed: state.armed,
            problem: state.problem,
            next_run: state.next_run,
            last_run,
            webhook: match automation.trigger() {
                Trigger::LocalWebhook(secret) => Some(WebhookInfo {
                    url: format!(
                        "http://127.0.0.1:{}/hooks/{}",
                        self.shared.webhook_port,
                        automation.id()
                    ),
                    secret: secret.as_str().to_owned(),
                }),
                _ => None,
            },
        }
    }
}

/// The Folders among `definition`'s and its `project`'s that `paths` keep
/// read only (ADR 0093). A path the `previous` definition already marked
/// but that names neither any more, because the Project detached that
/// Folder, is dropped quietly, so the Automation stays editable; a new path
/// that names neither is refused.
async fn kept_marks(
    definition: &TaskDefinition,
    project: Option<&Project>,
    previous: &[Folder],
    paths: &[PathBuf],
) -> Result<Vec<Folder>, Failure> {
    let (old, new): (Vec<PathBuf>, Vec<PathBuf>) = paths
        .iter()
        .cloned()
        .partition(|path| previous.iter().any(|mark| mark.path() == path));
    let reachable: Vec<Folder> = definition
        .folders()
        .iter()
        .chain(project.map_or(&[][..], Project::folders))
        .cloned()
        .collect();
    let kept = old
        .iter()
        .filter_map(|path| folder::find(&reachable, std::slice::from_ref(path)).cloned());
    let added = folder::marked_for_task(definition.folders(), project, &new).await?;
    Ok(kept.chain(added).collect())
}

/// The Run machines `picked` says, or `otherwise` when it says none.
fn run_machines(
    picked: Option<&RunMachinesSpec>,
    otherwise: RunMachines,
) -> Result<RunMachines, Failure> {
    picked.map_or(Ok(otherwise), |picked| {
        picked.to_run_machines().map_err(|_| {
            invalid("Pick at least one Machine for the Automation to run on.".to_owned())
        })
    })
}

/// The Folder at `path`: one of `known`, the Folders the Automation has
/// already, as it is, or else the directory there on this Machine. So an
/// edit on a Run machine without that path keeps the Folders it didn't
/// touch (ADR 0092).
async fn folder_at(path: &Path, known: &[Folder]) -> Result<Folder, Failure> {
    match known.iter().find(|folder| folder.path() == path) {
        Some(folder) => Ok(folder.clone()),
        None => folder::resolve(path).await,
    }
}

/// The Trigger `spec` describes. A webhook keeps the secret `previous` had,
/// and otherwise gets a new one.
async fn build_trigger(
    spec: TriggerSpec,
    previous: Option<&Automation>,
) -> Result<Trigger, Failure> {
    Ok(match spec {
        TriggerSpec::Schedule { cron } => {
            let cron = cron.trim().to_owned();
            parse_cron(&cron)
                .map_err(|error| invalid(format!("{cron:?} isn't a cron expression: {error}.")))?;
            Trigger::Schedule(Schedule::new(cron))
        }
        TriggerSpec::WatchedFolder { path } => {
            let known = match previous.map(Automation::trigger) {
                Some(Trigger::WatchedFolder(folder)) => std::slice::from_ref(folder),
                _ => &[],
            };
            Trigger::WatchedFolder(folder_at(&path, known).await?)
        }
        TriggerSpec::LocalWebhook => {
            Trigger::LocalWebhook(match previous.map(Automation::trigger) {
                Some(Trigger::LocalWebhook(secret)) => secret.clone(),
                _ => new_secret()?,
            })
        }
        TriggerSpec::LoginOrWake => Trigger::LoginOrWake,
        TriggerSpec::TerminalCommand => Trigger::TerminalCommand,
    })
}

/// What a client edits in `automation`.
fn spec_of(automation: &Automation) -> AutomationSpec {
    let definition = automation.definition();
    AutomationSpec {
        name: automation.name().to_string(),
        prompt: definition.prompt().to_owned(),
        project: definition.project(),
        folders: folder_paths(definition.folders()),
        read_only: folder_paths(definition.read_only_marks()),
        access: definition.access().level(),
        grants: definition.access().grants().iter().collect(),
        approval_mode: definition.approval_mode(),
        trigger: match automation.trigger() {
            Trigger::Schedule(schedule) => TriggerSpec::Schedule {
                cron: schedule.cron().to_owned(),
            },
            Trigger::WatchedFolder(folder) => TriggerSpec::WatchedFolder {
                path: folder.path().to_owned(),
            },
            Trigger::LocalWebhook(_) => TriggerSpec::LocalWebhook,
            Trigger::LoginOrWake => TriggerSpec::LoginOrWake,
            Trigger::TerminalCommand => TriggerSpec::TerminalCommand,
        },
        machines: Some(RunMachinesSpec::of(automation.machines())),
    }
}

/// A webhook secret of [`SECRET_BYTES`] random bytes, in hex.
pub(super) fn new_secret() -> Result<WebhookSecret, Failure> {
    let mut bytes = [0_u8; SECRET_BYTES];
    getrandom::fill(&mut bytes).map_err(|error| {
        Failure::new(
            FailureKind::Internal,
            format!("Couldn't get random bytes for a webhook secret. ({error})"),
        )
    })?;
    let hex = bytes
        .iter()
        .fold(String::with_capacity(SECRET_BYTES * 2), |mut hex, byte| {
            // Writing to a String can't fail.
            let _infallible = write!(hex, "{byte:02x}");
            hex
        });
    WebhookSecret::new(hex).map_err(|error| {
        Failure::new(
            FailureKind::Internal,
            format!("Made a webhook secret that isn't one: {error}"),
        )
    })
}

pub(super) fn invalid(message: String) -> Failure {
    Failure::new(FailureKind::InvalidRequest, message)
}

#[cfg(test)]
mod tests {
    use super::{SECRET_BYTES, new_secret};

    #[test]
    fn a_new_webhook_secret_is_long_hex_and_never_the_same_twice() {
        let (first, second) = (new_secret().unwrap(), new_secret().unwrap());

        assert_eq!(first.as_str().len(), SECRET_BYTES * 2);
        assert!(first.as_str().bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }
}
