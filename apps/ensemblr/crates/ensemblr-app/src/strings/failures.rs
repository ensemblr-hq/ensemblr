//! What each daemon failure code says to the user (phase 7, Builder B): one
//! arm per code (ADR 0115), so a new code doesn't compile until it has its
//! words. The daemon's own `Display` is for logs only. [`refused`] sorts
//! the codes by what they are about, and each group words its own.

use ensemblr_client::{
    BlobFailure, ClientError, CutoverFailure, Failure, FolderFailure, ProblemKind, SessionSetting,
    UploadFailure,
};
use ensemblr_core::NameProblem;
use ensemblr_core::branch::Holder;

use crate::strings::chat::problems::start_sentence;
use crate::strings::sidebar::harness;

/// What a code a group doesn't expect says: never shown while [`refused`]
/// sorts the codes right, which a test holds.
const ANY: &str = "Ensemblr's daemon refused that.";

/// What a request that failed says, in a toast.
pub(crate) fn of(error: &ClientError) -> String {
    match error {
        ClientError::Unreachable { .. }
        | ClientError::Disconnected
        | ClientError::Handshake(_)
        | ClientError::Protocol(_)
        | ClientError::Unexpected => {
            "Ensemblr lost its daemon. It's reconnecting; try again in a moment.".to_owned()
        }
        ClientError::Unroutable(_) => {
            "Ensemblr couldn't reach that computer. Its entry in the sidebar says why.".to_owned()
        }
        ClientError::Incompatible { .. } => "The daemon running is another version. Quit \
                                             Ensemblr and stop the daemon so the matching one \
                                             starts."
            .to_owned(),
        ClientError::Spawn { .. }
        | ClientError::Launchd { .. }
        | ClientError::DaemonFailed { .. }
        | ClientError::DaemonRefused { .. }
        | ClientError::NotReady { .. } => {
            "Ensemblr couldn't start its daemon. Its log says why.".to_owned()
        }
        ClientError::Daemon(failure) => refused(failure),
    }
}

/// The command a refusal asks the user to run, for the command chip under
/// its words: today only gh's sign-in.
pub(crate) fn command(error: &ClientError) -> Option<&'static str> {
    match error {
        ClientError::Daemon(Failure::Review(
            ensemblr_client::ReviewFailure::GhNotAuthenticated,
        )) => Some(super::review::GH_SIGN_IN),
        _ => None,
    }
}

/// What a refusal says: every code, sorted by what it is about.
pub(crate) fn refused(failure: &Failure) -> String {
    match failure {
        Failure::Refused => "The Harness refused the request.".to_owned(),
        Failure::BackgroundRunGone => "This run’s output is no longer available.".to_owned(),
        Failure::GoalClearTimedOut => {
            "The interrupted turn didn’t finish in time to clear the goal.".to_owned()
        }
        Failure::Dictation { problem } => {
            crate::strings::dictation::trouble(crate::model::dictation::Trouble::Daemon(*problem))
                .to_owned()
        }
        Failure::InvalidRequest { .. }
        | Failure::Unsupported
        | Failure::UnknownSubscription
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
        | Failure::ProjectHasWorkspaces { .. } => request(failure),
        Failure::NotARepository { .. }
        | Failure::NotRepositoryRoot { .. }
        | Failure::CloneDestinationExists { .. }
        | Failure::DestinationExists { .. }
        | Failure::SettingsUnparseable { .. }
        | Failure::ForbiddenPlace { .. } => place(failure),
        Failure::GhUnavailable
        | Failure::GhFailed { .. }
        | Failure::GitFailed { .. }
        | Failure::BranchNotFound { .. }
        | Failure::BranchCheckedOut { .. }
        | Failure::BranchExists { .. }
        | Failure::BranchPinned { .. }
        | Failure::InvalidBranchName { .. }
        | Failure::InvalidName { .. }
        | Failure::BaseBranchMissing
        | Failure::PullRequestNotFound { .. }
        | Failure::PullRequestFromFork { .. }
        | Failure::IssueNotFound { .. }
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
        | Failure::Integrations(_) => feature(failure),
        Failure::Cutover(_)
        | Failure::Blob(_)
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
        _ => ANY.to_owned(),
    }
}

/// A refusal about another Environment, or the one-time cutover.
fn environment(failure: &Failure) -> String {
    match failure {
        Failure::Cutover(failure) => cutover(failure).to_owned(),
        Failure::Blob(failure) => blob(*failure).to_owned(),
        Failure::Upload(failure) => upload(*failure),
        Failure::Folder(failure) => folder(*failure).to_owned(),
        // The code's own English until part C4 words each one.
        Failure::Move(failure) => failure.to_string(),
        // The code's own English until part D6 words each one.
        Failure::Fleet(failure) => failure.to_string(),
        _ => ANY.to_owned(),
    }
}

/// Why a read of a file on another Environment was refused (phase 19).
const fn blob(failure: BlobFailure) -> &'static str {
    match failure {
        BlobFailure::NotFound => "That file isn't there any more.",
        BlobFailure::OutsideReach => "Ensemblr can't open that file.",
        BlobFailure::Changed => "That file changed while it was being read. Try again.",
        BlobFailure::TooLarge => "That file is too large to open here.",
    }
}

/// Why an upload to another Environment was refused (phase 19).
fn upload(failure: UploadFailure) -> String {
    match failure {
        UploadFailure::TooLarge { max } => {
            format!(
                "That file is larger than the {} MB an attachment can hold.",
                max / (1024 * 1024)
            )
        }
        UploadFailure::Unknown => "That upload is gone. Attach the file again.".to_owned(),
        UploadFailure::OutOfOrder { .. } | UploadFailure::HashMismatch => {
            "The file didn't arrive intact. Try attaching it again.".to_owned()
        }
        UploadFailure::Disk => "The other computer couldn't save the file.".to_owned(),
    }
}

/// Why a folder on another Environment couldn't be listed (phase 19).
const fn folder(failure: FolderFailure) -> &'static str {
    match failure {
        FolderFailure::NotFound => "That folder isn't there.",
        FolderFailure::NotAFolder => "That isn't a folder.",
        FolderFailure::Denied => "Ensemblr can't read that folder.",
    }
}

/// Why the one-time Release cutover was refused.
const fn cutover(failure: &CutoverFailure) -> &'static str {
    match failure {
        CutoverFailure::WrongChannel { .. } => {
            "Only a Release build can move an Ensemblr 0.2 installation."
        }
        CutoverFailure::UnsupportedPlatform => {
            "This operating system can't move an Ensemblr 0.2 installation."
        }
        CutoverFailure::LegacyRunning => "Quit Ensemblr 0.2 and stop its daemon, then check again.",
        CutoverFailure::StalePlan { .. } => {
            "The Ensemblr 0.2 files changed after review. Check them again before running cutover."
        }
        CutoverFailure::UnsafeSource { .. } => {
            "The Ensemblr 0.2 folder has an unsafe path, so nothing was moved."
        }
        CutoverFailure::Scan { .. } => {
            "Ensemblr couldn't check the 0.2 installation. Its daemon log says why."
        }
        CutoverFailure::Apply { .. } => {
            "Ensemblr couldn't finish cutover. The 0.2 files remain in place, and the daemon log says why."
        }
    }
}

/// A request the daemon couldn't take, or a Workspace or Project it can't
/// act on now.
fn request(failure: &Failure) -> String {
    match failure {
        Failure::InvalidRequest { .. } | Failure::Unsupported | Failure::UnknownSubscription => {
            "Ensemblr's daemon didn't take that request. Update the app and the daemon together."
                .to_owned()
        }
        Failure::Internal => "Something went wrong in the daemon. Its log says what.".to_owned(),
        Failure::UnknownProject { .. } => "That Project is no longer there.".to_owned(),
        Failure::UnknownWorkspace { .. } => "That Workspace is no longer there.".to_owned(),
        Failure::WorkspaceTouched { .. } => super::picker::TOUCHED.to_owned(),
        Failure::WorkspaceBusy { .. } => {
            "That Workspace is busy with something else. Try again when it's done.".to_owned()
        }
        Failure::NoLiveWorkspace => "That Workspace has no worktree.".to_owned(),
        Failure::AlreadyArchived => "That Workspace is archived already.".to_owned(),
        Failure::NotArchived => "That Workspace isn't archived.".to_owned(),
        Failure::NotMerged => {
            "That Workspace's PR hasn't merged, so there's nothing to continue from.".to_owned()
        }
        Failure::UncommittedWouldBeOverwritten { files } => format!(
            "Continuing would overwrite uncommitted changes to {}. Commit or discard them, \
             then continue again.",
            named(files)
        ),
        Failure::CaptureFailed { .. } => {
            "The Workspace's work couldn't be kept, so nothing was removed.".to_owned()
        }
        Failure::ProjectHasWorkspaces { count } => {
            format!("The Project still has {count} live Workspaces.")
        }
        _ => ANY.to_owned(),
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
        ([], _) => "some files".to_owned(),
        ([one], 0) => (*one).to_owned(),
        (shown, 0) => match shown.split_last() {
            Some((last, first)) => format!("{} and {last}", first.join(", ")),
            None => String::new(),
        },
        (shown, rest) => format!("{} and {rest} more", shown.join(", ")),
    }
}

/// A place on disk that doesn't suit.
fn place(failure: &Failure) -> String {
    match failure {
        Failure::NotARepository { path } => format!("{} isn't a git repository.", path.display()),
        Failure::NotRepositoryRoot { root, .. } => {
            format!("Open the checkout's root instead: {}.", root.display())
        }
        Failure::CloneDestinationExists { path } | Failure::DestinationExists { path } => {
            format!("{} exists already.", path.display())
        }
        Failure::SettingsUnparseable { path } => format!("{} doesn't parse.", path.display()),
        Failure::ForbiddenPlace { path } => {
            format!("{} belongs to Ensemblr 0.2 or Concierge.", path.display())
        }
        _ => ANY.to_owned(),
    }
}

/// git, GitHub, branches and names.
fn git(failure: &Failure) -> String {
    match failure {
        Failure::GhUnavailable => {
            "The GitHub CLI, gh, isn't installed or isn't signed in.".to_owned()
        }
        Failure::GhFailed { .. } => {
            "The GitHub CLI failed. Run gh auth status to see why.".to_owned()
        }
        Failure::GitFailed { .. } => "git failed. The daemon's log has its output.".to_owned(),
        Failure::BranchNotFound { branch } => format!("There's no branch {branch}."),
        Failure::BranchCheckedOut { branch, holder } => match holder {
            Holder::Workspace { .. } => format!("{branch} is checked out in another Workspace."),
            Holder::ProjectRoot => format!(
                "{branch} is checked out in the Project's own folder. Switch that folder to \
                 another branch, or start a new branch from it."
            ),
            Holder::Elsewhere { path } => format!(
                "{branch} is checked out at {}. Switch that folder to another branch or remove \
                 the worktree, or start a new branch from it.",
                path.display()
            ),
        },
        Failure::BranchExists { branch } => format!("A branch {branch} exists already."),
        Failure::BranchPinned { branch } => {
            format!("{branch} wasn't made by this Workspace, so it keeps its name.")
        }
        Failure::InvalidBranchName { branch } => format!("{branch} isn't a valid branch name."),
        Failure::InvalidName { problem } => name_problem(*problem).to_owned(),
        Failure::BaseBranchMissing => "The Project has no base branch to start from.".to_owned(),
        Failure::PullRequestNotFound { number } => format!("There's no pull request #{number}."),
        Failure::PullRequestFromFork { number } => {
            format!("Pull request #{number} comes from a fork, which a Workspace can't adopt.")
        }
        Failure::IssueNotFound { number } => format!("There's no issue #{number}."),
        Failure::NotNameable => {
            "You named that Workspace, so agents leave its name alone.".to_owned()
        }
        _ => ANY.to_owned(),
    }
}

/// Agents and their chats.
fn session(failure: &Failure) -> String {
    match failure {
        Failure::UnknownSession { .. } | Failure::SessionClosed { .. } => {
            "That chat is closed.".to_owned()
        }
        Failure::UnknownModel { model } => format!("No agent runs the model {model}."),
        Failure::HarnessUnavailable { harness: which } => {
            format!("{} isn't available.", harness(*which))
        }
        Failure::SessionNotRunning { .. } => "That chat isn't running.".to_owned(),
        Failure::HarnessStartFailed {
            harness: which,
            cause,
            ..
        } => start_sentence(ProblemKind::StartFailed { cause: *cause }, *which),
        Failure::ModelOnOtherHarness {
            model,
            harness: which,
        } => format!("{model} runs on {}.", harness(*which)),
        Failure::BranchUnsupported { harness: which } => {
            format!("{} can't branch a chat.", harness(*which))
        }
        Failure::BranchPointMissing { .. } => "There's no prompt there to branch at.".to_owned(),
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
        Failure::HarnessTimedOut { harness: which } => {
            format!("{} didn't answer in time. Try again.", harness(*which))
        }
        Failure::NoResetWaiting { .. } => {
            "That rate limit has no known reset to wait for.".to_owned()
        }
        Failure::TurnRunning => "Wait for the agent to finish its turn.".to_owned(),
        Failure::UnknownPrompt { .. } => "That question was answered already.".to_owned(),
        Failure::InvalidReply { .. } => "Those answers don't fit the questions.".to_owned(),
        _ => ANY.to_owned(),
    }
}

/// What the composer's strip says when the Harness refused a change to one
/// of the Session's settings: "Codex didn't take the model gpt-x." `value`
/// is what was asked for, when the caller knows it; the Harness's own words
/// ride along as the strip's tooltip.
pub(crate) fn change_refused(
    which: ensemblr_core::HarnessId,
    setting: SessionSetting,
    value: Option<&str>,
) -> String {
    let name = match setting {
        SessionSetting::Model => "model",
        SessionSetting::ThinkingLevel => "Thinking level",
        SessionSetting::PermissionMode => "Permission mode",
    };
    match value {
        Some(value) => format!("{} didn't take the {name} {value}.", harness(which)),
        None => format!("{} didn't take that {name} change.", harness(which)),
    }
}

/// Why a name was refused.
const fn name_problem(problem: NameProblem) -> &'static str {
    match problem {
        NameProblem::Empty => "A name can't be empty.",
        NameProblem::TooLong => "That name is too long: 64 characters at most.",
        NameProblem::LeadingDot => "A name can't start with a dot.",
        NameProblem::Disallowed => {
            "Use letters, digits, spaces, dots, dashes and underscores in a name."
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_client::{Failure, GitCommand};
    use ensemblr_core::{BranchName, HarnessId, NameProblem, SessionId, WorkspaceId};

    use super::{ANY, refused};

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
            assert_ne!(refused(&failure), ANY, "{failure:?}");
        }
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
            assert_ne!(refused(&failure), ANY, "{failure:?}");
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
        assert_ne!(refused(&Failure::NotMerged), ANY);
    }
}
