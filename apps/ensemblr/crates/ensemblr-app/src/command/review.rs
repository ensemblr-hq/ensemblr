//! Phase 10's commands: their own table, which `command::all` joins to the
//! shell's, so the menu bar, the in-app menus, the keys and the palette get
//! them from one place (ADR 0116). Builder C owns this file: it makes each
//! command live in [`availability`] as its handler lands, and registers the
//! handler where the command shows.
//!
//! The pull request and Changes actions sit in File's `Pull Request ▸` and
//! `Changes ▸` submenus ([`submenu`], plan Q10), the toggles in View, and
//! the row and thread actions in the panels' own menus
//! ([`ReviewPlace`]).

use ensemblr_core::forge::Forge;
use ensemblr_core::review::pr::PrPill;
use gpui::{Action, actions};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::model::View;
use crate::state::app::AppState;
use crate::strings::review as words;

actions!(
    ensemblr_review,
    [
        /// Fuzzy-finds a file of the Workspace (⌘P).
        SearchFiles,
        /// Keeps the preview tab open as a tab of its own.
        KeepPreviewTabOpen,
        /// Pushes the branch.
        PushBranch,
        /// Asks the agent to commit everything and push.
        CommitAndPush,
        /// Asks the agent to create the pull request, or update it.
        CreateOrUpdatePr,
        /// Asks the agent to create a draft pull request.
        CreateDraftPr,
        /// Opens GitHub's compare page.
        CreatePrManually,
        /// Takes the pull request out of draft.
        MarkPrReady,
        /// Opens the merge dialog.
        MergePr,
        /// Asks the agent to resolve the conflicts.
        ResolveConflicts,
        /// Asks the agent to fix the failing checks.
        FixErrors,
        /// Opens a Review Session on the changes.
        ReviewChanges,
        /// Asks GitHub about the pull request now.
        RefreshChecks,
        /// Discards every uncommitted change, after asking.
        DiscardAllUncommitted,
        /// Attaches every unresolved comment thread to the chat, ten at most.
        AddAllCommentsToChat,
        /// Shows the right panel's Agents tab.
        ShowAgents,
        /// Shows the All files tab.
        ShowAllFiles,
        /// Shows the Changes tab.
        ShowChanges,
        /// Shows the Checks tab.
        ShowChecks,
        /// Shows the uncommitted changes in the Changes tab (⌥⌘U).
        ShowUncommitted,
        /// Splits the diff into old and new side by side, or not.
        ToggleSplit,
        /// Wraps long lines, or not.
        ToggleWrap,
        /// Shows tabs, trailing spaces and line ends, or not.
        ToggleHiddenChars,
        /// Shows the whole file around the changes, or only the hunks.
        ToggleFileMode,
        /// Shows a Markdown file's source, or its preview.
        ToggleMarkdownSource,
        /// Marks the file viewed, or not.
        ToggleViewed,
        /// Moves to the next change (F7).
        NextChange,
        /// Moves to the previous change (⇧F7).
        PreviousChange,
        /// Opens the next changed file's diff (Alt+F7).
        NextFile,
        /// Opens the previous changed file's diff (Alt+Shift+F7).
        PreviousFile,
        /// Comments on the line under the cursor (Enter).
        AddComment,
        /// Sends the comment being written (⌘↵).
        SubmitComment,
        /// Opens a changed file's diff.
        OpenDiff,
        /// Opens a file.
        OpenFile,
        /// Attaches a file or folder to the chat.
        AttachToChat,
        /// Attaches a file's diff to the chat.
        AttachDiffToChat,
        /// Discards a file's changes, after asking.
        DiscardFile,
        /// Copies a file's path.
        CopyPath,
        /// Attaches a comment's thread to the chat.
        AddCommentToChat,
        /// Resolves a comment, or reopens it.
        ResolveComment,
        /// Replies to a comment.
        ReplyToComment,
        /// Deletes a comment.
        DeleteComment,
        /// Opens a GitHub thread on GitHub.
        OpenOnGithub,
    ]
);

/// Phase 10's commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ReviewCommand {
    SearchFiles,
    KeepPreviewTabOpen,
    PushBranch,
    CommitAndPush,
    CreateOrUpdatePr,
    CreateDraftPr,
    CreatePrManually,
    MarkPrReady,
    MergePr,
    ResolveConflicts,
    FixErrors,
    ReviewChanges,
    RefreshChecks,
    DiscardAllUncommitted,
    AddAllCommentsToChat,
    ShowAgents,
    ShowAllFiles,
    ShowChanges,
    ShowChecks,
    ShowUncommitted,
    ToggleSplit,
    ToggleWrap,
    ToggleHiddenChars,
    ToggleFileMode,
    ToggleMarkdownSource,
    ToggleViewed,
    NextChange,
    PreviousChange,
    NextFile,
    PreviousFile,
    AddComment,
    SubmitComment,
    OpenDiff,
    OpenFile,
    AttachToChat,
    AttachDiffToChat,
    DiscardFile,
    CopyPath,
    AddCommentToChat,
    ResolveComment,
    ReplyToComment,
    DeleteComment,
    OpenOnGithub,
}

impl ReviewCommand {
    /// Every one, in order: what the tests hold the table to.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 43] = [
        Self::SearchFiles,
        Self::KeepPreviewTabOpen,
        Self::PushBranch,
        Self::CommitAndPush,
        Self::CreateOrUpdatePr,
        Self::CreateDraftPr,
        Self::CreatePrManually,
        Self::MarkPrReady,
        Self::MergePr,
        Self::ResolveConflicts,
        Self::FixErrors,
        Self::ReviewChanges,
        Self::RefreshChecks,
        Self::DiscardAllUncommitted,
        Self::AddAllCommentsToChat,
        Self::ShowAgents,
        Self::ShowAllFiles,
        Self::ShowChanges,
        Self::ShowChecks,
        Self::ShowUncommitted,
        Self::ToggleSplit,
        Self::ToggleWrap,
        Self::ToggleHiddenChars,
        Self::ToggleFileMode,
        Self::ToggleMarkdownSource,
        Self::ToggleViewed,
        Self::NextChange,
        Self::PreviousChange,
        Self::NextFile,
        Self::PreviousFile,
        Self::AddComment,
        Self::SubmitComment,
        Self::OpenDiff,
        Self::OpenFile,
        Self::AttachToChat,
        Self::AttachDiffToChat,
        Self::DiscardFile,
        Self::CopyPath,
        Self::AddCommentToChat,
        Self::ResolveComment,
        Self::ReplyToComment,
        Self::DeleteComment,
        Self::OpenOnGithub,
    ];
}

/// The panels' own menus, which `MenuPlace::Review` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ReviewPlace {
    /// A row of All files.
    FileRow,
    /// A row of Changes.
    ChangeRow,
    /// A comment thread, inline or in Checks.
    Thread,
}

/// The code surface's key context.
pub(crate) const CODE_SURFACE_CONTEXT: &str = "CodeSurface";

/// The comment composer's key context.
pub(crate) const COMPOSER_CONTEXT: &str = "CommentComposer";

/// Why a review command is disabled: `strings::review::reason` words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReviewReason {
    /// The branch has no pull request.
    NoPullRequest,
    /// The branch has an open pull request already.
    PullRequestOpen,
    /// The pull request isn't a draft.
    NotDraft,
    /// The pull request is a draft.
    Draft,
    /// The pull request is merged or closed.
    NotOpen,
    /// No check is failing.
    NoFailingChecks,
    /// The Workspace changed nothing.
    NoChanges,
}

/// What the target Workspace's summary says, for [`availability`]. What
/// only the panel knows (a row, a thread, the document in front) isn't
/// here: a command that acts on one acts on the panel's current one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    /// Its pull request's pill; `None` with no pull request.
    pub(crate) pr: Option<PrPill>,
    /// How many files it changed; `None` before the daemon counted.
    pub(crate) files: Option<u32>,
    /// The forge of its Project; `None` with none, or before the daemon said.
    pub(crate) forge: Option<Forge>,
}

impl Facts {
    /// The facts `app` holds for its target.
    pub(crate) fn of(app: &AppState) -> Self {
        let summary = app.target().and_then(|id| app.store().workspace(id));
        Self {
            pr: summary.and_then(|summary| summary.pr),
            files: summary.and_then(|summary| summary.changes.as_ref().map(|totals| totals.files)),
            forge: summary
                .and_then(|summary| app.store().project(summary.project))
                .and_then(|project| project.forge.as_ref())
                .map(|forge| forge.forge),
        }
    }
}

/// A shorthand for the table's entries.
const fn command(
    id: ReviewCommand,
    places: &'static [(MenuPlace, u8)],
    keys: Keys,
    scope: Scope,
) -> Command {
    Command {
        id: CommandId::Review(id),
        places,
        keys,
        scope,
    }
}

/// File's group for the two submenus and Keep Preview Tab Open.
const FILE_GROUP: u8 = 2;

/// View's group for the right panel's tabs (phase 9's dock takes 3 and 4).
const VIEW_TABS: u8 = 5;

/// View's group for the code surface's toggles.
const VIEW_DIFF: u8 = 6;

const FILE_ROW: MenuPlace = MenuPlace::Review(ReviewPlace::FileRow);
const CHANGE_ROW: MenuPlace = MenuPlace::Review(ReviewPlace::ChangeRow);
const THREAD: MenuPlace = MenuPlace::Review(ReviewPlace::Thread);

/// The table, in menu order within each place.
pub(crate) const COMMANDS: &[Command] = &[
    command(
        ReviewCommand::SearchFiles,
        &[(MenuPlace::File, 0)],
        Keys::Global("secondary-p"),
        Scope::Window,
    ),
    command(
        ReviewCommand::PushBranch,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::CommitAndPush,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::CreateOrUpdatePr,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::CreateDraftPr,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::CreatePrManually,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::MarkPrReady,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::MergePr,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::ResolveConflicts,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::FixErrors,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::ReviewChanges,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::RefreshChecks,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::AttachDiffToChat,
        &[(MenuPlace::File, FILE_GROUP), (CHANGE_ROW, 1)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::AttachToChat,
        &[
            (MenuPlace::File, FILE_GROUP),
            (CHANGE_ROW, 1),
            (FILE_ROW, 1),
        ],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::AddAllCommentsToChat,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::DiscardFile,
        &[(MenuPlace::File, FILE_GROUP), (CHANGE_ROW, 4)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::DiscardAllUncommitted,
        &[(MenuPlace::File, FILE_GROUP)],
        Keys::None,
        Scope::Workspace,
    ),
    command(
        ReviewCommand::ShowAgents,
        &[(MenuPlace::View, VIEW_TABS)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ShowAllFiles,
        &[(MenuPlace::View, VIEW_TABS)],
        Keys::Global("secondary-shift-e"),
        Scope::Window,
    ),
    command(
        ReviewCommand::ShowChanges,
        &[(MenuPlace::View, VIEW_TABS)],
        Keys::Global("secondary-shift-g"),
        Scope::Window,
    ),
    command(
        ReviewCommand::ShowUncommitted,
        &[(MenuPlace::View, VIEW_TABS)],
        Keys::Global("alt-secondary-u"),
        Scope::Window,
    ),
    command(
        ReviewCommand::ShowChecks,
        &[(MenuPlace::View, VIEW_TABS)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ToggleSplit,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ToggleWrap,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ToggleHiddenChars,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ToggleFileMode,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ToggleMarkdownSource,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ToggleViewed,
        &[(MenuPlace::View, VIEW_DIFF), (CHANGE_ROW, 3)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::NextChange,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::Context(CODE_SURFACE_CONTEXT, "f7"),
        Scope::Window,
    ),
    command(
        ReviewCommand::PreviousChange,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::Context(CODE_SURFACE_CONTEXT, "shift-f7"),
        Scope::Window,
    ),
    command(
        ReviewCommand::NextFile,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::Context(CODE_SURFACE_CONTEXT, "alt-f7"),
        Scope::Window,
    ),
    command(
        ReviewCommand::PreviousFile,
        &[(MenuPlace::View, VIEW_DIFF)],
        Keys::Context(CODE_SURFACE_CONTEXT, "alt-shift-f7"),
        Scope::Window,
    ),
    command(
        ReviewCommand::AddComment,
        &[],
        Keys::Context(CODE_SURFACE_CONTEXT, "enter"),
        Scope::Window,
    ),
    command(
        ReviewCommand::SubmitComment,
        &[],
        Keys::Context(COMPOSER_CONTEXT, "secondary-enter"),
        Scope::Window,
    ),
    command(
        ReviewCommand::OpenDiff,
        &[(CHANGE_ROW, 0)],
        Keys::None,
        Scope::Window,
    ),
    // A Changes row opens the file beside Open in ▸, its diff being its
    // View; All files has only the file.
    command(
        ReviewCommand::OpenFile,
        &[(CHANGE_ROW, 2), (FILE_ROW, 0)],
        Keys::None,
        Scope::Window,
    ),
    // After both Opens: in a row's menu, Keep Open follows the one it keeps.
    command(
        ReviewCommand::KeepPreviewTabOpen,
        &[
            (MenuPlace::File, FILE_GROUP),
            (CHANGE_ROW, 0),
            (FILE_ROW, 0),
        ],
        Keys::Global("shift-secondary-o"),
        Scope::Window,
    ),
    command(
        ReviewCommand::CopyPath,
        &[(CHANGE_ROW, 2), (FILE_ROW, 2)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::AddCommentToChat,
        &[(THREAD, 0)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ReplyToComment,
        &[(THREAD, 0)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::ResolveComment,
        &[(THREAD, 0)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::OpenOnGithub,
        &[(THREAD, 1)],
        Keys::None,
        Scope::Window,
    ),
    command(
        ReviewCommand::DeleteComment,
        &[(THREAD, 2)],
        Keys::None,
        Scope::Window,
    ),
];

/// The File submenu `command` sits in, if any.
pub(crate) const fn submenu(command: ReviewCommand) -> Option<ensemblr_lang::Msg> {
    match command {
        ReviewCommand::PushBranch
        | ReviewCommand::CommitAndPush
        | ReviewCommand::CreateOrUpdatePr
        | ReviewCommand::CreateDraftPr
        | ReviewCommand::CreatePrManually
        | ReviewCommand::MarkPrReady
        | ReviewCommand::MergePr
        | ReviewCommand::ResolveConflicts
        | ReviewCommand::FixErrors
        | ReviewCommand::ReviewChanges
        | ReviewCommand::RefreshChecks => Some(words::MENU_PULL_REQUEST),
        ReviewCommand::AttachDiffToChat
        | ReviewCommand::AttachToChat
        | ReviewCommand::AddAllCommentsToChat
        | ReviewCommand::DiscardFile
        | ReviewCommand::DiscardAllUncommitted => Some(words::MENU_CHANGES),
        _ => None,
    }
}

/// Whether `command` can run in `ctx`: in the Main window, on a shown
/// Workspace, connected; then what its pull request and changes allow.
/// The code surface's toggles are app-wide preferences, live whenever the
/// window is open.
pub(crate) fn availability(command: ReviewCommand, ctx: &Ctx) -> Availability {
    use Availability::{Disabled, Live};
    if !ctx.window_open {
        return Disabled(DisabledReason::NoWindow);
    }
    if toggle(command) {
        return Live;
    }
    if ctx.view != View::Workspace || ctx.selected.is_none() {
        return Disabled(DisabledReason::NothingSelected);
    }
    if !ctx.connected {
        return Disabled(DisabledReason::Disconnected);
    }
    // Nothing merges, and the pull request doesn't change, under a turn.
    if ctx.agent.turns_running && crate::model::review::checks::waits_for_agents(command) {
        return Disabled(DisabledReason::TurnsRunning);
    }
    match pull_request(command, ctx.review.pr) {
        Some(reason) => Disabled(DisabledReason::Review(reason)),
        None if needs_changes(command) && ctx.review.files == Some(0) => {
            Disabled(DisabledReason::Review(ReviewReason::NoChanges))
        }
        None => Live,
    }
}

/// The code surface's toggles.
const fn toggle(command: ReviewCommand) -> bool {
    matches!(
        command,
        ReviewCommand::ToggleSplit
            | ReviewCommand::ToggleWrap
            | ReviewCommand::ToggleHiddenChars
            | ReviewCommand::ToggleFileMode
            | ReviewCommand::ToggleMarkdownSource
    )
}

/// The commands that act on a change.
const fn needs_changes(command: ReviewCommand) -> bool {
    matches!(
        command,
        ReviewCommand::DiscardAllUncommitted
            | ReviewCommand::DiscardFile
            | ReviewCommand::OpenDiff
            | ReviewCommand::AttachDiffToChat
            | ReviewCommand::ToggleViewed
            | ReviewCommand::NextFile
            | ReviewCommand::PreviousFile
    )
}

/// Why `pr` keeps `command` from running, if it does.
const fn pull_request(command: ReviewCommand, pr: Option<PrPill>) -> Option<ReviewReason> {
    let open = matches!(
        pr,
        Some(
            PrPill::Open | PrPill::Checking | PrPill::Failing | PrPill::Conflicting | PrPill::Ready
        )
    );
    match (command, pr) {
        (ReviewCommand::CreateDraftPr | ReviewCommand::CreatePrManually, _)
            if open || matches!(pr, Some(PrPill::Draft)) =>
        {
            Some(ReviewReason::PullRequestOpen)
        }
        (ReviewCommand::CreateDraftPr | ReviewCommand::CreatePrManually, _)
        | (ReviewCommand::MarkPrReady, Some(PrPill::Draft))
        | (ReviewCommand::FixErrors, Some(PrPill::Failing)) => None,
        (ReviewCommand::MergePr, _) if open => None,
        (ReviewCommand::MarkPrReady | ReviewCommand::MergePr | ReviewCommand::FixErrors, None) => {
            Some(ReviewReason::NoPullRequest)
        }
        (
            ReviewCommand::MarkPrReady | ReviewCommand::MergePr | ReviewCommand::FixErrors,
            Some(PrPill::Merged | PrPill::Closed),
        ) => Some(ReviewReason::NotOpen),
        (ReviewCommand::MergePr | ReviewCommand::FixErrors, Some(PrPill::Draft)) => {
            Some(ReviewReason::Draft)
        }
        (ReviewCommand::MarkPrReady, Some(_)) => Some(ReviewReason::NotDraft),
        (ReviewCommand::FixErrors, Some(_)) => Some(ReviewReason::NoFailingChecks),
        _ => None,
    }
}

/// Builds one action.
type Build = fn() -> Box<dyn Action>;

/// Each command's action, built when asked for.
const ACTIONS: [(ReviewCommand, Build); 43] = [
    (ReviewCommand::SearchFiles, || Box::new(SearchFiles)),
    (ReviewCommand::KeepPreviewTabOpen, || {
        Box::new(KeepPreviewTabOpen)
    }),
    (ReviewCommand::PushBranch, || Box::new(PushBranch)),
    (ReviewCommand::CommitAndPush, || Box::new(CommitAndPush)),
    (ReviewCommand::CreateOrUpdatePr, || {
        Box::new(CreateOrUpdatePr)
    }),
    (ReviewCommand::CreateDraftPr, || Box::new(CreateDraftPr)),
    (ReviewCommand::CreatePrManually, || {
        Box::new(CreatePrManually)
    }),
    (ReviewCommand::MarkPrReady, || Box::new(MarkPrReady)),
    (ReviewCommand::MergePr, || Box::new(MergePr)),
    (ReviewCommand::ResolveConflicts, || {
        Box::new(ResolveConflicts)
    }),
    (ReviewCommand::FixErrors, || Box::new(FixErrors)),
    (ReviewCommand::ReviewChanges, || Box::new(ReviewChanges)),
    (ReviewCommand::RefreshChecks, || Box::new(RefreshChecks)),
    (ReviewCommand::DiscardAllUncommitted, || {
        Box::new(DiscardAllUncommitted)
    }),
    (ReviewCommand::AddAllCommentsToChat, || {
        Box::new(AddAllCommentsToChat)
    }),
    (ReviewCommand::ShowAgents, || Box::new(ShowAgents)),
    (ReviewCommand::ShowAllFiles, || Box::new(ShowAllFiles)),
    (ReviewCommand::ShowChanges, || Box::new(ShowChanges)),
    (ReviewCommand::ShowChecks, || Box::new(ShowChecks)),
    (ReviewCommand::ShowUncommitted, || Box::new(ShowUncommitted)),
    (ReviewCommand::ToggleSplit, || Box::new(ToggleSplit)),
    (ReviewCommand::ToggleWrap, || Box::new(ToggleWrap)),
    (ReviewCommand::ToggleHiddenChars, || {
        Box::new(ToggleHiddenChars)
    }),
    (ReviewCommand::ToggleFileMode, || Box::new(ToggleFileMode)),
    (ReviewCommand::ToggleMarkdownSource, || {
        Box::new(ToggleMarkdownSource)
    }),
    (ReviewCommand::ToggleViewed, || Box::new(ToggleViewed)),
    (ReviewCommand::NextChange, || Box::new(NextChange)),
    (ReviewCommand::PreviousChange, || Box::new(PreviousChange)),
    (ReviewCommand::NextFile, || Box::new(NextFile)),
    (ReviewCommand::PreviousFile, || Box::new(PreviousFile)),
    (ReviewCommand::AddComment, || Box::new(AddComment)),
    (ReviewCommand::SubmitComment, || Box::new(SubmitComment)),
    (ReviewCommand::OpenDiff, || Box::new(OpenDiff)),
    (ReviewCommand::OpenFile, || Box::new(OpenFile)),
    (ReviewCommand::AttachToChat, || Box::new(AttachToChat)),
    (ReviewCommand::AttachDiffToChat, || {
        Box::new(AttachDiffToChat)
    }),
    (ReviewCommand::DiscardFile, || Box::new(DiscardFile)),
    (ReviewCommand::CopyPath, || Box::new(CopyPath)),
    (ReviewCommand::AddCommentToChat, || {
        Box::new(AddCommentToChat)
    }),
    (ReviewCommand::ResolveComment, || Box::new(ResolveComment)),
    (ReviewCommand::ReplyToComment, || Box::new(ReplyToComment)),
    (ReviewCommand::DeleteComment, || Box::new(DeleteComment)),
    (ReviewCommand::OpenOnGithub, || Box::new(OpenOnGithub)),
];

/// The action `command` dispatches.
pub(crate) fn action(command: ReviewCommand) -> Box<dyn Action> {
    ACTIONS
        .iter()
        .find(|(listed, _)| *listed == command)
        .map_or_else(
            || {
                tracing::error!(?command, "a command with no action");
                Box::new(gpui::NoAction) as Box<dyn Action>
            },
            |(_, build)| build(),
        )
}

#[cfg(test)]
mod tests;
