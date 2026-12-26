//! What a running Computer use session holds back (ADR 0022).
//!
//! While a session runs, Claude's pointer can reach the Concierge app
//! itself, and the daemon can't tell a click the user made from one Claude
//! made. So it refuses, from every client, what would let the session's
//! Task get work done elsewhere, or reach further, without the approvals
//! its own Approval mode asks for. What stops or lowers work, and what only
//! reads or files, always goes through.

use concierge_core::TaskId;
use concierge_protocol::{
    AccountKeyRequest, Failure, FailureKind, FixAction, HarnessFix, MediaRequest, MediaSettings,
    Request, SkillRequest,
};

use super::Broker;

/// Why a widening change is refused while a session runs.
const NO_WIDENING: &str = "Computer use is running, so no Task's Access level, Approval mode, \
    Grants or Folders can be widened until it stops. Stop Computer use first.";
/// Why an answer to another Task's permission prompt or Questions is
/// refused while a session runs.
const NO_OTHER_ANSWERS: &str = "Computer use is running for another Task, so only that Task's \
    permission prompts and questions can be answered until it stops. Stop Computer use first.";
/// Why a change to what new Tasks start with is refused while a session
/// runs: it widens every Task started after it, and Claude's pointer could
/// make it in the Settings screen.
const NO_NEW_DEFAULTS: &str = "Computer use is running, so what new Tasks start with can't \
    change until it stops. Stop Computer use first.";
/// Why a change to the hosts sandboxes reach is refused while a session
/// runs: it widens every Task's next `claude`, and Claude's pointer could
/// make it in the Settings screen.
const NO_NEW_HOSTS: &str = "Computer use is running, so the hosts Tasks may reach can't change \
    until it stops. Stop Computer use first.";
/// Why loading a picture from the web, or turning on loading them, is
/// refused while a session runs: Claude's pointer could make the daemon
/// reach a host the user never chose (ADR 0132).
const NO_WEB_PICTURES: &str = "Computer use is running, so pictures from the web can't load until \
    it stops. Stop Computer use first.";
/// Why a change to what Connectors Tasks get is refused while a session
/// runs: allowing one widens every Task it reaches, and Claude's pointer
/// could make the change in the Settings screen (ADR 0056).
const NO_NEW_CONNECTORS: &str = "Computer use is running, so the Connectors Tasks get can't \
    change until it stops. Stop Computer use first.";
/// Why moving files to the trash is refused while a session runs: it
/// can't be undone from Concierge, and Claude's pointer could ask for it
/// in the Storage section or a Task's delete confirmation (ADR 0051).
const NO_TRASH: &str = "Computer use is running, so no files can be moved to the trash until \
    it stops. Stop Computer use first.";
/// Why an Install or a sign-in is refused while a session runs: Claude's
/// pointer could run an installer, or sign every Task in to another account.
const NO_FIX: &str = "Computer use is running, so Concierge can't install a program or sign in \
    to one until it stops. Stop Computer use first.";
/// Why signing in to an Account is refused while a session runs: Claude's
/// pointer could sign this Machine in to someone else's Sync server, which
/// would get its Tasks once Machines sync (ADR 0065).
const NO_ACCOUNT_SIGN_IN: &str = "Computer use is running, so this Machine can't be signed in \
    to an Account until it stops. Stop Computer use first.";
/// Why signing this Machine, or another one, out of an Account is refused
/// while a session runs: signing out drops the Account's things here, and
/// signing out its last Machine deletes the Account on the server for good
/// (ADR 0097, 0098).
const NO_ACCOUNT_SIGN_OUT: &str = "Computer use is running, so no Machine can be signed out of \
    an Account until it stops. Stop Computer use first.";
/// Why anything about an Account's keys is refused while a session runs.
const NO_ACCOUNT_KEYS: &str = "Computer use is running, so no Recovery key can be shown, made or \
    entered until it stops. Stop Computer use first.";
/// Why a new, changed or enabled Skill, or a written Memory file, is
/// refused while a session runs: every Task after it would load it, and
/// Claude's pointer could make it in the Settings screen or another
/// Project's Memory tab (ADR 0090).
const NO_NEW_KNOWLEDGE: &str = "Computer use is running, so no Skill can be saved or turned \
    on, and no Memory file written, until it stops. Stop Computer use first.";
/// Why inviting a Collaborator is refused while a session runs.
const NO_INVITING: &str = "Computer use is running, so no one can be invited into a Task until it \
    stops. Stop Computer use first.";
/// Why publishing a Task is refused while a session runs.
const NO_PUBLISHING: &str = "Computer use is running, so no Task can be published until it \
    stops. Stop Computer use first.";
/// Why moving a thing to another Account is refused while a session runs:
/// Claude's pointer could send it to another Sync server (ADR 0097).
const NO_MOVING: &str = "Computer use is running, so nothing can move to another Account until \
    it stops. Stop Computer use first.";
/// Why removing a Task from the Sync server is refused while a session runs.
const NO_REMOVING: &str = "Computer use is running, so no Task can be removed from the Sync \
    server until it stops. Stop Computer use first.";
/// Why work outside the session's Task is refused while a session runs.
const NO_OTHER_WORK: &str = "Computer use is running, so no work can start or change outside \
    its Task until it stops: no message to another Task, no new Task, and no Automation run, \
    saved or turned on. Stop Computer use first.";

/// Why a request nobody classified is refused while a session runs.
const NO_UNCLASSIFIED: &str = "Computer use is running, so this can't be done until it stops. \
    Stop Computer use first.";

/// What `request` is refused with while the session of `running` runs, or
/// `None` when it is not refused.
///
/// The session's own Task takes messages as before. A message could start a
/// turn in a Task that runs in Auto or Never ask, and a Run, or a saved or
/// enabled Automation, starts one. Claude's pointer could read a Recovery key
/// off the screen or replace the one the user wrote down (ADR 0098), share a
/// Task with another Account, or put a Task where anyone with the address
/// reads it or take one off the server for good (ADR 0095).
fn refusal(request: &Request, running: TaskId) -> Option<&'static str> {
    Some(match request {
        _ if reaches_the_web(request) => NO_WEB_PICTURES,
        Request::SendMessage { task, .. } if *task == running => return None,
        Request::SendMessage { .. }
        | Request::CreateTask { .. }
        | Request::RunAutomationNow { .. }
        | Request::TriggerAutomation { .. }
        | Request::CreateAutomation { .. }
        | Request::UpdateAutomation { .. }
        | Request::SetAutomationEnabled { enabled: true, .. } => NO_OTHER_WORK,
        Request::AttachFolder { .. }
        | Request::AttachProjectFolder { .. }
        | Request::MapFolder { .. }
        | Request::SetFolderMode {
            read_only: false, ..
        } => NO_WIDENING,
        Request::SetNewTaskDefaults { .. } | Request::SetDefaultAccount { .. } => NO_NEW_DEFAULTS,
        Request::SetNetworkSettings { .. } => NO_NEW_HOSTS,
        Request::SetConnectors(_) | Request::SetEnsemblrTask { .. } => NO_NEW_CONNECTORS,
        Request::Skill(
            SkillRequest::Save { .. } | SkillRequest::SetEnabled { enabled: true, .. },
        )
        | Request::WriteMemoryFile { .. } => NO_NEW_KNOWLEDGE,
        Request::TrashFiles { .. } => NO_TRASH,
        Request::DeleteTask { trash, .. } if !trash.is_empty() => NO_TRASH,
        Request::FixHarness(HarnessFix {
            action: FixAction::Install { .. } | FixAction::SignIn { .. },
            ..
        }) => NO_FIX,
        _ => return account_or_sharing_refusal(request),
    })
}

/// What `request` is refused with when it reaches an Account, its keys or
/// another reader of a Task, or `None` when it is not refused.
fn account_or_sharing_refusal(request: &Request) -> Option<&'static str> {
    Some(match request {
        Request::SendAccountCode { .. }
        | Request::SignInAccount { .. }
        | Request::AccountKey(AccountKeyRequest::SignInAccountWithKey { .. }) => NO_ACCOUNT_SIGN_IN,
        Request::SignOutAccount { .. } | Request::SignOutMachine { .. } => NO_ACCOUNT_SIGN_OUT,
        Request::AccountKey(_) => NO_ACCOUNT_KEYS,
        Request::InviteCollaborator { .. } => NO_INVITING,
        Request::Publish { .. } => NO_PUBLISHING,
        Request::RemoveFromServer { .. } => NO_REMOVING,
        Request::MoveToAccount(_) => NO_MOVING,
        _ => return None,
    })
}

/// Whether `request` makes the daemon fetch a picture from the web, or
/// turns on fetching them: Claude's pointer could make it reach a host the
/// user never chose (ADR 0132).
fn reaches_the_web(request: &Request) -> bool {
    matches!(
        request,
        Request::Media(
            MediaRequest::LoadOnce { .. }
                | MediaRequest::SetSettings(MediaSettings {
                    load_from_web: true,
                })
        )
    )
}

/// Whether `request` goes through while a session runs, once [`refusal`]
/// has not refused it: the session's own Task works as before, the Task
/// refuses by itself what widens or answers for another Task, and stopping or
/// lowering work is always safe.
fn passes(request: &Request) -> bool {
    matches!(
        request,
        Request::SendMessage { .. }
            | Request::SetAccessLevel { .. }
            | Request::SetApprovalMode { .. }
            | Request::SetGrant { .. }
            | Request::MoveTask { .. }
            | Request::PlaceTask { .. }
            | Request::AnswerPermission { .. }
            | Request::AnswerQuestion { .. }
            | Request::Interrupt { .. }
            | Request::StopComputerUse { .. }
            | Request::Archive { .. }
            | Request::DeleteTask { .. }
            | Request::DetachFolder { .. }
            | Request::DetachProjectFolder { .. }
            | Request::SetFolderMode {
                read_only: true,
                ..
            }
            | Request::DeleteProject { .. }
            | Request::SetAutomationEnabled { enabled: false, .. }
            | Request::DeleteAutomation { .. }
            | Request::Skill(
                SkillRequest::SetEnabled { enabled: false, .. } | SkillRequest::Delete { .. }
            )
            | Request::DeleteMemoryFile { .. }
            | Request::RotateWebhookSecret { .. }
            | Request::RestartWhenIdle { .. }
            | Request::CancelRestart
            | Request::Updates(
                concierge_protocol::UpdateRequest::Restart { .. }
                    | concierge_protocol::UpdateRequest::Defer { .. }
            )
            | Request::FixHarness(HarnessFix {
                action: FixAction::StopInstall | FixAction::StopSignIn,
                ..
            })
            | Request::CancelAccountSignIn
            | Request::RemoveCollaborator { .. }
    ) || files_and_reads(request)
}

/// Whether `request` only files or names, or only reads, subscribes and
/// hosts the overlay. Filing and naming change no work: a Task that isn't
/// sent a message doesn't start one, whatever its model.
fn files_and_reads(request: &Request) -> bool {
    matches!(
        request,
        Request::RenameTask { .. }
            | Request::PinTask { .. }
            | Request::UnpinTask { .. }
            | Request::Unarchive { .. }
            | Request::SetModel { .. }
            | Request::SetThinkingLevel { .. }
            | Request::SetHarness { .. }
            | Request::SetAccount { .. }
            | Request::CreateProject { .. }
            | Request::RenameProject { .. }
            | Request::SetAccountAlias(_)
            | Request::PlaceProject { .. }
            | Request::PlaceAutomation { .. }
            | Request::OpenInstructions { .. }
            | Request::TaskDirectories { .. }
            | Request::SetTyping { .. }
            | Request::ListTasks { .. }
            | Request::Outputs { .. }
            | Request::ProjectOutputs { .. }
            | Request::PreviewInstructions { .. }
            | Request::ProjectMemory { .. }
            | Request::ReadMemoryFile { .. }
            | Request::Skill(SkillRequest::List | SkillRequest::Read { .. })
            | Request::ListProjects
            | Request::ListAutomations
            | Request::AutomationRuns { .. }
            | Request::RunOfTask { .. }
            | Request::FindFiles { .. }
            | Request::AccountReach { .. }
            | Request::History { .. }
            | Request::SubscribeTask { .. }
            | Request::SubscribeTaskList
            | Request::Search { .. }
            | Request::CheckSetup
            | Request::Accounts
            | Request::CheckGrants
            | Request::NewTaskDefaults
            | Request::Diagnostics
            | Request::NetworkSettings
            | Request::Media(_)
            | Request::Connectors { .. }
            | Request::Storage
            | Request::TaskStorage { .. }
            | Request::PublishedCopies { .. }
            | Request::CollaboratorKeys(_)
            | Request::Unpublish { .. }
            | Request::Updates(
                concierge_protocol::UpdateRequest::Watch { .. }
                    | concierge_protocol::UpdateRequest::Check
                    | concierge_protocol::UpdateRequest::SetAutomatic { enabled: false }
            )
            | Request::RestartStatus
            | Request::SubscribeComputerUse
            | Request::AnswerComputerUseConsent { .. }
            | Request::OverlayShown { .. }
            | Request::Unsubscribe { .. }
    )
}

impl Broker {
    /// Refuses `request` while a session runs when it would start or change
    /// work outside the session's Task, or widen the Folders a Task
    /// reaches. A change that widens a Task's Access level, Approval mode
    /// or Grants, or moves it into a Project, and an answer to another
    /// Task's permission prompt or Questions pass here: the Task refuses
    /// those itself, since only it knows what it holds now.
    ///
    /// Every request is named, in [`refusal`] or in [`passes`], and one
    /// that is in neither is refused, so a new request can't slip past
    /// unclassified.
    pub(crate) fn refuse_during_session(&self, request: &Request) -> Result<(), Failure> {
        let Some(running) = self.running() else {
            return Ok(());
        };
        let why = match refusal(request, running) {
            Some(why) => why,
            None if passes(request) => return Ok(()),
            None => NO_UNCLASSIFIED,
        };
        Err(Failure::new(FailureKind::InvalidRequest, why))
    }

    /// Refuses a change that would widen what any Task may do while a
    /// Computer use session runs: Claude's pointer could make it in the
    /// Concierge app itself. Lowering and stopping are always allowed.
    pub(crate) fn refuse_widening(&self) -> Result<(), Failure> {
        if self.running().is_some() {
            return Err(Failure::new(FailureKind::InvalidRequest, NO_WIDENING));
        }
        Ok(())
    }

    /// Refuses an answer to a permission prompt or Questions of `task`
    /// while another Task's Computer use session runs. The session's own
    /// Task may still answer: its pending tool call can't act until it is
    /// answered.
    pub(crate) fn refuse_permission_answer(&self, task: TaskId) -> Result<(), Failure> {
        match self.running() {
            Some(running) if running != task => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_OTHER_ANSWERS))
            }
            _ => Ok(()),
        }
    }
}
