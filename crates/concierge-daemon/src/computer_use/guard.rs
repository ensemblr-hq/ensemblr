//! What a running Computer use session holds back (ADR 0022).
//!
//! While a session runs, Claude's pointer can reach the Concierge app
//! itself, and the daemon can't tell a click the user made from one Claude
//! made. So it refuses, from every client, what would let the session's
//! Task get work done elsewhere, or reach further, without the approvals
//! its own Approval mode asks for. What stops or lowers work, and what only
//! reads or files, always goes through.

use concierge_core::TaskId;
use concierge_protocol::{Failure, FailureKind, Request};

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
/// Why a sign-in to Claude Code is refused while a session runs: Claude's
/// pointer could sign every Task in to another account.
const NO_SIGN_IN: &str = "Computer use is running, so Claude Code can't be signed in to \
    another account until it stops. Stop Computer use first.";
/// Why signing in to an Account is refused while a session runs: Claude's
/// pointer could sign this Machine in to someone else's Sync server, which
/// would get its Tasks once Machines sync (ADR 0065).
const NO_ACCOUNT_SIGN_IN: &str = "Computer use is running, so this Machine can't be signed in \
    to an Account until it stops. Stop Computer use first.";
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
/// Why removing a Task from the Sync server is refused while a session runs.
const NO_REMOVING: &str = "Computer use is running, so no Task can be removed from the Sync \
    server until it stops. Stop Computer use first.";
/// Why work outside the session's Task is refused while a session runs.
const NO_OTHER_WORK: &str = "Computer use is running, so no work can start or change outside \
    its Task until it stops: no message to another Task, no new Task, and no Automation run, \
    saved or turned on. Stop Computer use first.";

impl Broker {
    /// Refuses `request` while a session runs when it would start or change
    /// work outside the session's Task, or widen the Folders a Task
    /// reaches. A change that widens a Task's Access level, Approval mode
    /// or Grants, or moves it into a Project, and an answer to another
    /// Task's permission prompt or Questions pass here: the Task refuses
    /// those itself, since only it knows what it holds now.
    ///
    /// Every request is named, so a new one can't slip past unclassified.
    #[expect(
        clippy::match_same_arms,
        clippy::too_many_lines,
        reason = "each group of requests goes through for a reason of its own, and every request \
                  is named"
    )]
    pub(crate) fn refuse_during_session(&self, request: &Request) -> Result<(), Failure> {
        let Some(running) = self.running() else {
            return Ok(());
        };
        match request {
            // The session's own Task works as before.
            Request::SendMessage { task, .. } if *task == running => Ok(()),
            // A message could start a turn in a Task that runs in Auto or
            // Never ask; a Run, or a saved or enabled Automation, starts one.
            Request::SendMessage { .. }
            | Request::CreateTask { .. }
            | Request::RunAutomationNow { .. }
            | Request::TriggerAutomation { .. }
            | Request::CreateAutomation { .. }
            | Request::UpdateAutomation { .. }
            | Request::SetAutomationEnabled { enabled: true, .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_OTHER_WORK))
            }
            Request::AttachFolder { .. }
            | Request::AttachProjectFolder { .. }
            | Request::MapFolder { .. }
            | Request::SetFolderMode {
                read_only: false, ..
            } => Err(Failure::new(FailureKind::InvalidRequest, NO_WIDENING)),
            Request::SetNewTaskDefaults { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_NEW_DEFAULTS))
            }
            Request::SetNetworkSettings { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_NEW_HOSTS))
            }
            Request::SetConnectors { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_NEW_CONNECTORS))
            }
            Request::SaveSkill { .. }
            | Request::SetSkillEnabled { enabled: true, .. }
            | Request::WriteMemoryFile { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_NEW_KNOWLEDGE))
            }
            Request::TrashFiles { .. } => Err(Failure::new(FailureKind::InvalidRequest, NO_TRASH)),
            Request::DeleteTask { trash, .. } if !trash.is_empty() => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_TRASH))
            }
            Request::SignInClaude { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_SIGN_IN))
            }
            Request::SendAccountCode { .. } | Request::SignInAccount { .. } => Err(Failure::new(
                FailureKind::InvalidRequest,
                NO_ACCOUNT_SIGN_IN,
            )),
            // Claude's pointer could share a Task with another Account.
            Request::InviteCollaborator { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_INVITING))
            }
            // It could put a Task where anyone with the address reads it,
            // or take one off the server for good (ADR 0094).
            Request::Publish { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_PUBLISHING))
            }
            Request::RemoveFromServer { .. } => {
                Err(Failure::new(FailureKind::InvalidRequest, NO_REMOVING))
            }
            // The Task refuses these itself when they widen or answer for
            // another Task.
            Request::SetAccessLevel { .. }
            | Request::SetApprovalMode { .. }
            | Request::SetGrant { .. }
            | Request::MoveTask { .. }
            | Request::PlaceTask { .. }
            | Request::AnswerPermission { .. }
            | Request::AnswerQuestion { .. } => Ok(()),
            // Stopping or lowering work is always safe.
            Request::Interrupt { .. }
            | Request::StopComputerUse { .. }
            | Request::Archive { .. }
            | Request::DeleteTask { .. }
            | Request::DetachFolder { .. }
            | Request::DetachProjectFolder { .. }
            | Request::SetFolderMode {
                read_only: true, ..
            }
            | Request::DeleteProject { .. }
            | Request::SetAutomationEnabled { enabled: false, .. }
            | Request::DeleteAutomation { .. }
            | Request::SetSkillEnabled { enabled: false, .. }
            | Request::DeleteSkill { .. }
            | Request::DeleteMemoryFile { .. }
            | Request::RotateWebhookSecret { .. }
            | Request::RestartWhenIdle { .. }
            | Request::CancelRestart
            | Request::CancelSignIn
            | Request::SignOutAccount { .. }
            | Request::SignOutMachine { .. }
            | Request::RemoveCollaborator { .. } => Ok(()),
            // Filing and naming change no work: a Task that isn't sent a
            // message doesn't start one, whatever its model.
            Request::RenameTask { .. }
            | Request::PinTask { .. }
            | Request::UnpinTask { .. }
            | Request::Unarchive { .. }
            | Request::SetModel { .. }
            | Request::SetThinkingLevel { .. }
            | Request::SetHarness { .. }
            | Request::CreateProject { .. }
            | Request::RenameProject { .. }
            | Request::PlaceProject { .. }
            | Request::PlaceAutomation { .. }
            | Request::OpenInstructions { .. }
            | Request::TaskDirectories { .. }
            | Request::SetTyping { .. } => Ok(()),
            // Reading, subscribing and hosting the overlay.
            Request::ListTasks { .. }
            | Request::Outputs { .. }
            | Request::ProjectOutputs { .. }
            | Request::PreviewInstructions { .. }
            | Request::ProjectMemory { .. }
            | Request::ReadMemoryFile { .. }
            | Request::ListSkills
            | Request::ReadSkill { .. }
            | Request::ListProjects
            | Request::ListAutomations
            | Request::AutomationRuns { .. }
            | Request::RunOfTask { .. }
            | Request::FindFiles { .. }
            | Request::History { .. }
            | Request::SubscribeTask { .. }
            | Request::SubscribeTaskList
            | Request::Search { .. }
            | Request::CheckClaude
            | Request::Account
            | Request::CheckGrants
            | Request::NewTaskDefaults
            | Request::Diagnostics
            | Request::NetworkSettings
            | Request::Connectors { .. }
            | Request::Storage
            | Request::TaskStorage { .. }
            | Request::PublishedCopies { .. }
            | Request::Unpublish { .. }
            | Request::RestartStatus
            | Request::SubscribeComputerUse
            | Request::AnswerComputerUseConsent { .. }
            | Request::OverlayShown { .. }
            | Request::Unsubscribe { .. } => Ok(()),
        }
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
