//! What each daemon failure code says to the user (phase 7, Builder B): one
//! arm per code (ADR 0115), so a new code doesn't compile until it has its
//! words. The daemon's own `Display` is for logs only. [`refused`] sorts
//! the codes by what they are about, and each group words its own.

use ensemblr_client::{
    BlobFailure, ClientError, Failure, FleetFailure, FolderFailure, MemoryFailure, MoveFailure,
    ProblemKind, SessionSetting, UploadFailure,
};
use ensemblr_core::NameProblem;
use ensemblr_core::branch::Holder;
use ensemblr_core::forge::Forge;

use crate::strings::chat::problems::start_sentence;
use crate::strings::forge::forge_arg;
use crate::strings::sidebar::harness;
use crate::strings::{tr, tr_with};

/// What a code a group doesn't expect says: never shown while [`refused`]
/// sorts the codes right, which a test holds.
fn any() -> &'static str {
    tr("failures-any")
}

/// What a request that failed says, in a toast.
///
/// `error` is the request's failure. Returns its sentence, in the language on
/// screen.
pub(crate) fn of(error: &ClientError) -> String {
    match error {
        ClientError::Unreachable { .. }
        | ClientError::Disconnected
        | ClientError::NotSent
        | ClientError::Handshake(_)
        | ClientError::Protocol(_)
        | ClientError::Unexpected => tr("failures-lost-daemon").to_owned(),
        ClientError::Unroutable(_) => tr("failures-unroutable").to_owned(),
        ClientError::Incompatible { .. } => tr("failures-incompatible").to_owned(),
        ClientError::AgentProcess => tr("failures-agent-process").to_owned(),
        ClientError::AppImageCache { path, source } => tr_with(
            "failures-appimage-cache",
            &[
                ("path", path.display().to_string().into()),
                ("reason", source.to_string().into()),
            ],
        ),
        ClientError::LocalPlaces(_)
        | ClientError::LocalKeyring(_)
        | ClientError::Spawn { .. }
        | ClientError::Service { .. }
        | ClientError::DaemonFailed { .. }
        | ClientError::DaemonRefused { .. }
        | ClientError::NotReady { .. } => tr("failures-daemon-start").to_owned(),
        ClientError::Daemon(failure) => refused(failure),
    }
}

/// [`of`], with a review failure in the words of `forge`, the forge of the
/// Project the request was about, where the caller knows it.
///
/// `error` is the request's failure. Returns its sentence.
pub(crate) fn of_on(error: &ClientError, forge: Option<Forge>) -> String {
    match error {
        ClientError::Daemon(Failure::Review(failure)) => super::review::failure_on(failure, forge),
        _ => of(error),
    }
}

/// The command a refusal asks the user to run, for the command chip under
/// its words: gh's sign-in, or glab's for the host the refusal names.
pub(crate) fn command(error: &ClientError) -> Option<gpui::SharedString> {
    match error {
        ClientError::Daemon(Failure::Review(
            ensemblr_client::ReviewFailure::GhNotAuthenticated,
        )) => Some(super::review::GH_SIGN_IN.get().into()),
        ClientError::Daemon(Failure::Review(
            ensemblr_client::ReviewFailure::GlabNotAuthenticated { host },
        )) => Some(super::review::glab_sign_in(Some(host)).into()),
        _ => None,
    }
}

/// What a refusal says: every code, sorted by what it is about.
pub(crate) fn refused(failure: &Failure) -> String {
    match failure {
        Failure::Refused => tr("failures-refused").to_owned(),
        Failure::CommandUnavailable { command } => tr_with(
            "failures-command-unavailable",
            &[("command", format!("/{command}").into())],
        ),
        Failure::BackgroundRunGone => tr("failures-background-run-gone").to_owned(),
        Failure::GoalClearTimedOut => tr("failures-goal-clear-timed-out").to_owned(),
        Failure::UpdateInProgress => tr("failures-update-in-progress").to_owned(),
        Failure::PromptNotSaved => tr("failures-internal").to_owned(),
        Failure::Dictation { problem } => {
            crate::strings::dictation::trouble(crate::model::dictation::Trouble::Daemon(*problem))
                .to_owned()
        }
        Failure::InvalidRequest { .. }
        | Failure::Unsupported
        | Failure::UnknownSubscription
        | Failure::SettingsChanged
        | Failure::Internal
        | Failure::UnknownProject { .. }
        | Failure::UnknownWorkspace { .. }
        | Failure::WorkspaceBusy { .. }
        | Failure::WorkspaceTouched { .. }
        | Failure::NoLiveWorkspace
        | Failure::AlreadyArchived
        | Failure::NotArchived
        | Failure::NotMerged
        | Failure::UncommittedWouldBeOverwritten { .. }
        | Failure::CaptureFailed { .. }
        | Failure::WorkspaceLocked
        | Failure::ProjectHasLockedWorkspaces { .. }
        | Failure::ProjectHasWorkspaces { .. } => request(failure),
        Failure::NotARepository { .. }
        | Failure::NotRepositoryRoot { .. }
        | Failure::CloneDestinationExists { .. }
        | Failure::DestinationExists { .. }
        | Failure::SettingsUnparseable { .. }
        | Failure::ForbiddenPlace { .. } => place(failure),
        Failure::GhUnavailable
        | Failure::GhFailed { .. }
        | Failure::GlabUnavailable
        | Failure::GlabFailed { .. }
        | Failure::GitFailed { .. }
        | Failure::BranchNotFound { .. }
        | Failure::BranchCheckedOut { .. }
        | Failure::BranchExists { .. }
        | Failure::BranchPinned { .. }
        | Failure::InvalidBranchName { .. }
        | Failure::InvalidName { .. }
        | Failure::BaseBranchMissing
        | Failure::PullRequestNotFound { .. }
        | Failure::ForkAsks { .. }
        | Failure::IssueNotFound { .. }
        | Failure::IssueNotOpen { .. }
        | Failure::NotNameable => git(failure),
        Failure::UnknownSession { .. }
        | Failure::SessionClosed { .. }
        | Failure::UnknownModel { .. }
        | Failure::HarnessUnavailable { .. }
        | Failure::SessionNotRunning { .. }
        | Failure::HarnessStartFailed { .. }
        | Failure::ModelOnOtherHarness { .. }
        | Failure::BranchUnsupported { .. }
        | Failure::BranchPointMissing { .. }
        | Failure::ResumeFailed { .. }
        | Failure::ChangeRefused { .. }
        | Failure::HarnessTimedOut { .. }
        | Failure::NoResetWaiting { .. }
        | Failure::TurnRunning
        | Failure::UnknownPrompt { .. }
        | Failure::InvalidReply { .. } => session(failure),
        Failure::Terminal(_)
        | Failure::Review(_)
        | Failure::Settings(_)
        | Failure::Attachment { .. }
        | Failure::Agent(_)
        | Failure::Control(_)
        | Failure::Integrations(_)
        | Failure::Automation(_)
        | Failure::Memory(_) => feature(failure),
        Failure::Blob(_)
        | Failure::Upload(_)
        | Failure::Folder(_)
        | Failure::Move(_)
        | Failure::Fleet(_) => environment(failure),
        Failure::MergeRefused { .. }
        | Failure::WorktreeCutRefused { .. }
        | Failure::WorktreeNotFound => super::child_worktrees::failure(failure),
    }
}

/// A refusal a feature's own strings word.
fn feature(failure: &Failure) -> String {
    match failure {
        Failure::Terminal(failure) => super::terminals::failure(failure),
        Failure::Review(failure) => super::review::failure(failure),
        Failure::Settings(failure) => super::settings::failure(failure),
        Failure::Attachment { problem } => super::chat::attachment(problem),
        Failure::Agent(failure) => super::agent::failure(failure),
        Failure::Control(failure) => super::control::failure(failure),
        Failure::Integrations(failure) => super::integrations::failure(failure),
        Failure::Automation(failure) => super::automations::failure(failure),
        Failure::Memory(failure) => memory(failure),
        _ => any().to_owned(),
    }
}

/// A refusal about the shared memory.
fn memory(failure: &MemoryFailure) -> String {
    match failure {
        MemoryFailure::Gone => super::memory::gone().to_owned(),
        MemoryFailure::Invalid { problem } => super::memory::invalid(*problem).to_owned(),
        MemoryFailure::Secret => super::memory::secret().to_owned(),
    }
}

/// A refusal about another Environment.
fn environment(failure: &Failure) -> String {
    match failure {
        Failure::Blob(failure) => blob(*failure).to_owned(),
        Failure::Upload(failure) => upload(*failure),
        Failure::Folder(failure) => folder(*failure).to_owned(),
        Failure::Move(failure) => moving(failure).to_owned(),
        Failure::Fleet(failure) => fleet(failure).to_owned(),
        _ => any().to_owned(),
    }
}

/// Why a Move refused a request, where no Workspace or computer can be named.
///
/// The Move dialog, which knows both, words every code itself. Returns the
/// sentence for `failure`.
fn moving(failure: &MoveFailure) -> &'static str {
    match failure {
        MoveFailure::Moving { .. } => tr("failures-move-moving"),
        _ => tr("failures-move-refused"),
    }
}

/// Why a Fleet request was refused, as `failure` says. Returns the sentence.
fn fleet(failure: &FleetFailure) -> &'static str {
    match failure {
        FleetFailure::NotJoined => tr("failures-fleet-not-joined"),
        FleetFailure::Keyring { .. } => tr("failures-fleet-keyring"),
        FleetFailure::BadHostname { reason, .. } => {
            crate::strings::appearance::hostname_problem(*reason)
        }
        FleetFailure::UnknownMember { .. } => tr("failures-fleet-unknown-member"),
    }
}

/// Why a read of a file on another Environment was refused (phase 19).
fn blob(failure: BlobFailure) -> &'static str {
    match failure {
        BlobFailure::NotFound => tr("failures-blob-not-found"),
        BlobFailure::OutsideReach => tr("failures-blob-outside-reach"),
        BlobFailure::Changed => tr("failures-blob-changed"),
        BlobFailure::TooLarge => tr("failures-blob-too-large"),
    }
}

/// Why an upload to another Environment was refused (phase 19).
fn upload(failure: UploadFailure) -> String {
    match failure {
        UploadFailure::TooLarge { max } => tr_with(
            "failures-upload-too-large",
            &[("max", (max / (1024 * 1024)).into())],
        ),
        UploadFailure::Unknown => tr("failures-upload-unknown").to_owned(),
        UploadFailure::OutOfOrder { .. } | UploadFailure::HashMismatch => {
            tr("failures-upload-garbled").to_owned()
        }
        UploadFailure::Disk => tr("failures-upload-disk").to_owned(),
    }
}

/// Why a folder on another Environment couldn't be listed (phase 19).
fn folder(failure: FolderFailure) -> &'static str {
    match failure {
        FolderFailure::NotFound => tr("failures-folder-not-found"),
        FolderFailure::NotAFolder => tr("failures-folder-not-a-folder"),
        FolderFailure::Denied => tr("failures-folder-denied"),
    }
}

/// A request the daemon couldn't take, or a Workspace or Project it can't
/// act on now.
fn request(failure: &Failure) -> String {
    match failure {
        Failure::InvalidRequest { .. } | Failure::Unsupported | Failure::UnknownSubscription => {
            tr("failures-request-invalid").to_owned()
        }
        Failure::SettingsChanged => super::repo_settings::SCRIPTS_CHANGED.get().to_owned(),
        Failure::Internal => tr("failures-internal").to_owned(),
        Failure::UnknownProject { .. } => tr("failures-unknown-project").to_owned(),
        Failure::UnknownWorkspace { .. } => tr("failures-unknown-workspace").to_owned(),
        Failure::WorkspaceTouched { .. } => super::picker::TOUCHED.get().to_owned(),
        Failure::WorkspaceBusy { .. } => tr("failures-workspace-busy").to_owned(),
        Failure::NoLiveWorkspace => tr("failures-no-live-workspace").to_owned(),
        Failure::AlreadyArchived => tr("failures-already-archived").to_owned(),
        Failure::NotArchived => tr("failures-not-archived").to_owned(),
        Failure::NotMerged => tr("failures-not-merged").to_owned(),
        Failure::UncommittedWouldBeOverwritten { files } => tr_with(
            "failures-uncommitted-overwrite",
            &[("files", named(files).into())],
        ),
        Failure::CaptureFailed { .. } => tr("failures-capture-failed").to_owned(),
        Failure::WorkspaceLocked => tr("failures-workspace-locked").to_owned(),
        Failure::ProjectHasLockedWorkspaces { count } => tr_with(
            "failures-project-has-locked-workspaces",
            &[("count", (*count).into())],
        ),
        Failure::ProjectHasWorkspaces { count } => tr_with(
            "failures-project-has-workspaces",
            &[("count", (*count).into())],
        ),
        _ => any().to_owned(),
    }
}

/// How many files a toast names before it counts the rest.
const NAMED_FILES: usize = 3;

/// `files` in a sentence: up to [`NAMED_FILES`] of them, then how many
/// more.
fn named(files: &[ensemblr_core::RepoPath]) -> String {
    let shown: Vec<&str> = files
        .iter()
        .take(NAMED_FILES)
        .map(ensemblr_core::RepoPath::as_str)
        .collect();
    let rest = files.len().saturating_sub(NAMED_FILES);
    match (shown.as_slice(), rest) {
        ([], _) => tr("failures-files-none").to_owned(),
        ([one], 0) => (*one).to_owned(),
        (shown, 0) => match shown.split_last() {
            Some((last, first)) => tr_with(
                "failures-files-and",
                &[("first", first.join(", ").into()), ("last", (*last).into())],
            ),
            None => String::new(),
        },
        (shown, rest) => tr_with(
            "failures-files-more",
            &[("shown", shown.join(", ").into()), ("rest", rest.into())],
        ),
    }
}

/// A place on disk that doesn't suit.
fn place(failure: &Failure) -> String {
    match failure {
        Failure::NotARepository { path } => tr_with(
            "failures-not-a-repository",
            &[("path", path.display().to_string().into())],
        ),
        Failure::NotRepositoryRoot { root, .. } => tr_with(
            "failures-not-repository-root",
            &[("root", root.display().to_string().into())],
        ),
        Failure::CloneDestinationExists { path } | Failure::DestinationExists { path } => tr_with(
            "failures-path-exists",
            &[("path", path.display().to_string().into())],
        ),
        Failure::SettingsUnparseable { path } => tr_with(
            "failures-settings-unparseable",
            &[("path", path.display().to_string().into())],
        ),
        Failure::ForbiddenPlace { path } => tr_with(
            "failures-forbidden-place",
            &[("path", path.display().to_string().into())],
        ),
        _ => any().to_owned(),
    }
}

/// git, GitHub, branches and names.
fn git(failure: &Failure) -> String {
    forge_cli(failure)
        .or_else(|| branch(failure))
        .or_else(|| reference(failure))
        .unwrap_or_else(|| any().to_owned())
}

/// The forge CLIs' and git's own failures.
///
/// `failure` is the failure to word. Returns its sentence, or `None` when it
/// is not one of these.
fn forge_cli(failure: &Failure) -> Option<String> {
    match failure {
        Failure::GhUnavailable => Some(tr_with(
            "failures-forge-cli-unavailable",
            &[forge_arg(Some(Forge::Github))],
        )),
        Failure::GlabUnavailable => Some(tr_with(
            "failures-forge-cli-unavailable",
            &[forge_arg(Some(Forge::Gitlab))],
        )),
        Failure::GhFailed { .. } => Some(tr_with(
            "failures-forge-cli-failed",
            &[forge_arg(Some(Forge::Github))],
        )),
        Failure::GlabFailed { .. } => Some(tr_with(
            "failures-forge-cli-failed",
            &[forge_arg(Some(Forge::Gitlab))],
        )),
        Failure::GitFailed { .. } => Some(tr("failures-git-failed").to_owned()),
        _ => None,
    }
}

/// Branch failures: missing, checked out, taken, pinned or malformed.
///
/// `failure` is the failure to word. Returns its sentence, or `None` when it
/// is not a branch failure.
fn branch(failure: &Failure) -> Option<String> {
    match failure {
        Failure::BranchNotFound { branch } => Some(tr_with(
            "failures-branch-not-found",
            &[("branch", branch.to_string().into())],
        )),
        Failure::BranchCheckedOut { branch, holder } => Some(match holder {
            Holder::Workspace { .. } => tr_with(
                "failures-branch-checked-out-workspace",
                &[("branch", branch.to_string().into())],
            ),
            Holder::ProjectRoot => tr_with(
                "failures-branch-checked-out-root",
                &[("branch", branch.to_string().into())],
            ),
            Holder::Elsewhere { path } => tr_with(
                "failures-branch-checked-out-elsewhere",
                &[
                    ("branch", branch.to_string().into()),
                    ("path", path.display().to_string().into()),
                ],
            ),
        }),
        Failure::BranchExists { branch } => Some(tr_with(
            "failures-branch-exists",
            &[("branch", branch.to_string().into())],
        )),
        Failure::BranchPinned { branch } => Some(tr_with(
            "failures-branch-pinned",
            &[("branch", branch.to_string().into())],
        )),
        Failure::InvalidBranchName { branch } => Some(tr_with(
            "failures-invalid-branch-name",
            &[("branch", branch.clone().into())],
        )),
        _ => None,
    }
}

/// Name, base branch, pull request and issue lookups that came up empty.
///
/// `failure` is the failure to word. Returns its sentence, or `None` when it
/// is not one of these.
fn reference(failure: &Failure) -> Option<String> {
    match failure {
        Failure::InvalidName { problem } => Some(name_problem(*problem).to_owned()),
        Failure::BaseBranchMissing => Some(tr("failures-base-branch-missing").to_owned()),
        Failure::PullRequestNotFound { number } => Some(tr_with(
            "failures-pull-request-not-found",
            &[("number", number.to_string().into())],
        )),
        Failure::ForkAsks { .. } => Some(tr("failures-fork-asks").to_owned()),
        Failure::IssueNotFound { number } => Some(tr_with(
            "failures-issue-not-found",
            &[("number", number.to_string().into())],
        )),
        Failure::IssueNotOpen { number } => Some(tr_with(
            "failures-issue-not-open",
            &[("number", number.to_string().into())],
        )),
        Failure::NotNameable => Some(tr("failures-not-nameable").to_owned()),
        _ => None,
    }
}

/// Agents and their chats.
fn session(failure: &Failure) -> String {
    match failure {
        Failure::UnknownSession { .. } | Failure::SessionClosed { .. } => {
            tr("failures-chat-closed").to_owned()
        }
        Failure::UnknownModel { model } => {
            tr_with("failures-unknown-model", &[("model", model.clone().into())])
        }
        Failure::HarnessUnavailable { harness: which } => tr_with(
            "failures-harness-unavailable",
            &[("harness", harness(*which).into())],
        ),
        Failure::SessionNotRunning { .. } => tr("failures-chat-not-running").to_owned(),
        Failure::HarnessStartFailed {
            harness: which,
            cause,
            ..
        } => start_sentence(ProblemKind::StartFailed { cause: *cause }, *which),
        Failure::ModelOnOtherHarness {
            model,
            harness: which,
        } => tr_with(
            "failures-model-on-other-harness",
            &[
                ("model", model.clone().into()),
                ("harness", harness(*which).into()),
            ],
        ),
        Failure::BranchUnsupported { harness: which } => tr_with(
            "failures-branch-unsupported",
            &[("harness", harness(*which).into())],
        ),
        Failure::BranchPointMissing { .. } => tr("failures-branch-point-missing").to_owned(),
        Failure::ResumeFailed {
            harness: which,
            reason,
            ..
        } => start_sentence(ProblemKind::ResumeFailed { reason: *reason }, *which),
        Failure::ChangeRefused {
            harness: which,
            setting,
            ..
        } => change_refused(*which, *setting, None),
        Failure::HarnessTimedOut { harness: which } => tr_with(
            "failures-harness-timed-out",
            &[("harness", harness(*which).into())],
        ),
        Failure::NoResetWaiting { .. } => tr("failures-no-reset-waiting").to_owned(),
        Failure::TurnRunning => tr("failures-turn-running").to_owned(),
        Failure::UnknownPrompt { .. } => tr("failures-unknown-prompt").to_owned(),
        Failure::InvalidReply { .. } => tr("failures-invalid-reply").to_owned(),
        _ => any().to_owned(),
    }
}

/// What the composer's strip says when the Harness `which` refused a change to
/// `setting`, one of the Session's settings: "Codex didn't take the model
/// gpt-x." `value` is what was asked for, when the caller knows it; the Harness's
/// own words ride along as the strip's tooltip. Returns the sentence.
pub(crate) fn change_refused(
    which: ensemblr_core::HarnessId,
    setting: SessionSetting,
    value: Option<&str>,
) -> String {
    let setting = match setting {
        SessionSetting::Model => "model",
        SessionSetting::ThinkingLevel => "thinking",
    };
    match value {
        Some(value) => tr_with(
            "failures-change-refused-value",
            &[
                ("harness", harness(which).into()),
                ("setting", setting.into()),
                ("value", value.into()),
            ],
        ),
        None => tr_with(
            "failures-change-refused",
            &[
                ("harness", harness(which).into()),
                ("setting", setting.into()),
            ],
        ),
    }
}

/// Why a name was refused.
fn name_problem(problem: NameProblem) -> &'static str {
    match problem {
        NameProblem::Empty => tr("failures-name-empty"),
        NameProblem::TooLong => tr("failures-name-too-long"),
        NameProblem::LeadingDot => tr("failures-name-leading-dot"),
        NameProblem::Disallowed => tr("failures-name-disallowed"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_client::{Failure, FleetFailure, GitCommand, MoveFailure};
    use ensemblr_core::{BranchName, HarnessId, NameProblem, SessionId, WorkspaceId};

    use super::{any, of, refused};

    #[test]
    fn an_appimage_without_a_private_copy_says_so_in_the_language_on_screen() {
        let error = ensemblr_client::ClientError::AppImageCache {
            path: PathBuf::from("/home/you/.cache"),
            source: std::io::ErrorKind::PermissionDenied.into(),
        };
        let _language = ensemblr_lang::serial();
        ensemblr_lang::set(ensemblr_lang::Language::German);
        let said = of(&error);

        assert!(
            said.starts_with("Ensemblr konnte unter /home/you/.cache"),
            "{said}"
        );
        assert!(said.ends_with("(permission denied)"), "{said}");
    }

    /// Checks that each sample failure renders its own localized text.
    #[test]
    fn every_group_words_the_codes_sent_to_it() {
        let branch = BranchName::new("you/rows").unwrap();
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(1));
        let failures = [
            Failure::Internal,
            Failure::UnknownWorkspace {
                workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            },
            Failure::ProjectHasWorkspaces { count: 3 },
            Failure::ProjectHasLockedWorkspaces { count: 3 },
            Failure::WorkspaceLocked,
            Failure::NotARepository {
                path: PathBuf::from("/home/you/code/notes"),
            },
            Failure::GitFailed {
                command: GitCommand::Fetch,
                status: Some(128),
            },
            Failure::BranchExists { branch },
            Failure::InvalidName {
                problem: NameProblem::TooLong,
            },
            Failure::NotNameable,
            Failure::SessionClosed { session },
            Failure::HarnessUnavailable {
                harness: HarnessId::Codex,
            },
            Failure::TurnRunning,
        ];
        for failure in failures {
            assert_ne!(refused(&failure), any(), "{failure:?}");
        }
    }

    #[test]
    fn move_and_fleet_refusals_are_in_the_apps_words() {
        let moving = MoveFailure::Moving {
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
        };
        assert_eq!(
            refused(&Failure::Move(moving)),
            "This Workspace is being moved."
        );
        assert_eq!(
            refused(&Failure::Fleet(FleetFailure::NotJoined)),
            "This computer isn't in a Fleet."
        );
    }

    #[test]
    fn a_session_that_cant_start_or_resume_says_why() {
        use ensemblr_client::{ResumeProblem, SessionSetting};
        use ensemblr_core::failure::StartCause;
        let codex = HarnessId::Codex;
        let started = |cause| Failure::HarnessStartFailed {
            harness: codex,
            cause,
            detail: None,
        };
        assert_eq!(
            refused(&started(StartCause::NotSignedIn)),
            "Codex isn't signed in."
        );
        assert_eq!(
            refused(&started(StartCause::Unready { exit: Some(3) })),
            "Codex exited with status 3 while starting."
        );
        let resumed = Failure::ResumeFailed {
            harness: codex,
            reason: ResumeProblem::NotFound,
            detail: None,
        };
        assert_eq!(refused(&resumed), "Codex no longer has this conversation.");
        let change = Failure::ChangeRefused {
            harness: codex,
            setting: SessionSetting::Model,
            detail: None,
        };
        assert_eq!(refused(&change), "Codex didn't take that model change.");
        assert_eq!(
            super::change_refused(codex, SessionSetting::Model, Some("gpt-x")),
            "Codex didn't take the model gpt-x."
        );
        let silent = Failure::HarnessTimedOut { harness: codex };
        assert_eq!(refused(&silent), "Codex didn't answer in time. Try again.");
        let waiting = Failure::NoResetWaiting {
            session: SessionId::from_uuid(uuid::Uuid::from_u128(1)),
        };
        for failure in [change, silent, waiting, resumed] {
            assert_ne!(refused(&failure), any(), "{failure:?}");
        }
    }

    #[test]
    fn a_branch_checked_out_elsewhere_says_where() {
        let held = |holder| Failure::BranchCheckedOut {
            branch: BranchName::new("feature").unwrap(),
            holder,
        };
        let stray = refused(&held(ensemblr_core::branch::Holder::Elsewhere {
            path: PathBuf::from("/home/you/old/feature"),
        }));
        assert!(stray.contains("at /home/you/old/feature."), "{stray}");
        let root = refused(&held(ensemblr_core::branch::Holder::ProjectRoot));
        assert!(root.contains("the Project's own folder"), "{root}");
    }

    #[test]
    fn a_refused_continue_names_the_files_in_the_way() {
        let path = |path: &str| ensemblr_core::RepoPath::parse(path).unwrap();
        let two = Failure::UncommittedWouldBeOverwritten {
            files: vec![path("src/a.rs"), path("README.md")],
        };
        assert!(
            refused(&two).contains("to src/a.rs and README.md."),
            "{}",
            refused(&two)
        );
        let five = Failure::UncommittedWouldBeOverwritten {
            files: ["a", "b", "c", "d", "e"].map(path).to_vec(),
        };
        assert!(refused(&five).contains("to a, b, c and 2 more."));
        assert_ne!(refused(&Failure::NotMerged), any());
    }
}
