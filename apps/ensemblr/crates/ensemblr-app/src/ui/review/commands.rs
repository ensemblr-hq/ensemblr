//! What each review command does (plan §3.4): the root's handlers, the
//! panels' buttons and their row and thread menus all come here, so a
//! command does one thing wherever it is picked. A command that acts on a
//! file acts on the document in front, else the Changes row the keyboard
//! is on; one that acts on a thread, on the thread last pointed at.

use ensemblr_client::{ChecksWant, DiscardScope, DocumentSelection, FileRef};
use ensemblr_core::RepoPath;
use ensemblr_core::WorktreeId;
use ensemblr_core::review::pr::{CheckState, PrState};
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_core::review::{ChangeStatus, DiffSource};
use gpui::{Action, AnyWindowHandle, App, Div, Entity, Window};

use super::{dialogs, file_search};
use crate::command::handlers::on;
use crate::command::review::{self as table, ReviewCommand, ReviewReason};
use crate::command::{CommandId, Ctx};
use crate::model::review::PanelTab;
use crate::model::review::changes::{self, ChangeRow};
use crate::state::review::{KeepPreview, Preview, ReviewState, ThreadRef};

/// Runs `command` on `review` from the root, a button or a menu in `window`.
pub(crate) fn run(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    window: &mut Window,
    cx: &mut App,
) {
    if pull_request(command, review, window, cx)
        || surface(command, review, window, cx)
        || navigate(command, review, window, cx)
    {
        return;
    }
    match command {
        ReviewCommand::SearchFiles => file_search::open(review.clone(), window, cx),
        ReviewCommand::KeepPreviewTabOpen => review.update(cx, |_, cx| cx.emit(KeepPreview)),
        ReviewCommand::DiscardAllUncommitted => {
            dialogs::discard(
                review.clone(),
                DiscardScope::AllUncommitted,
                None,
                window,
                cx,
            );
        }
        ReviewCommand::AddAllCommentsToChat => {
            let handle = Some(window.window_handle());
            review.update(cx, |review, cx| {
                review.to_chat(DocumentSelection::AllUnresolved, handle, cx);
            });
        }
        ReviewCommand::OpenDiff
        | ReviewCommand::OpenFile
        | ReviewCommand::AttachToChat
        | ReviewCommand::AttachDiffToChat
        | ReviewCommand::DiscardFile
        | ReviewCommand::CopyPath
        | ReviewCommand::ToggleViewed => {
            if let Some(target) = current_file(review, cx) {
                on_file_from(command, review, target, false, window, cx);
            }
        }
        ReviewCommand::AddCommentToChat
        | ReviewCommand::ResolveComment
        | ReviewCommand::ReplyToComment
        | ReviewCommand::DeleteComment
        | ReviewCommand::OpenOnGithub => {
            if let Some(thread) = review.read(cx).thread().cloned() {
                on_thread(command, review, &thread, window, cx);
            }
        }
        _ => tracing::debug!(?command, "not a panel command"),
    }
}

/// The commands that move around the panel: showing a tab, the lists with
/// the keyboard in them, and the next or previous changed file's diff.
/// Returns whether `command` was one.
fn navigate(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    match command {
        ReviewCommand::ShowAgents => show(review, PanelTab::Agents, window, cx),
        ReviewCommand::ShowAllFiles | ReviewCommand::ShowChanges => {
            let tab = if command == ReviewCommand::ShowAllFiles {
                PanelTab::AllFiles
            } else {
                PanelTab::Changes
            };
            let width = window.viewport_size().width;
            review.update(cx, |review, cx| review.show_list(tab, width, cx));
        }
        ReviewCommand::NextFile | ReviewCommand::PreviousFile => {
            let forward = command == ReviewCommand::NextFile;
            if let Some(path) = adjacent_changed_file(review.read(cx), forward) {
                let target = Target {
                    path,
                    source: None,
                    worktree: review.read(cx).view().worktree,
                };
                on_file_from(ReviewCommand::OpenDiff, review, target, true, window, cx);
            }
        }
        ReviewCommand::ShowChecks => show(review, PanelTab::Checks, window, cx),
        ReviewCommand::ShowUncommitted => {
            if let Some(workspace) = review.read(cx).shown().workspace {
                review.update(cx, |review, cx| {
                    review.update_view(workspace, |view| view.source = DiffSource::Uncommitted, cx);
                });
            }
            show(review, PanelTab::Changes, window, cx);
        }
        _ => return false,
    }
    true
}

/// Shows `tab`, opening the panel.
fn show(review: &Entity<ReviewState>, tab: PanelTab, window: &Window, cx: &mut App) {
    let width = window.viewport_size().width;
    review.update(cx, |review, cx| review.show_tab(tab, width, cx));
}

/// The pull request's commands; whether `command` was one.
fn pull_request(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let handle = Some(window.window_handle());
    let send = |action: PromptAction, cx: &mut App| {
        review.update(cx, |review, cx| review.send_action(action, handle, cx));
    };
    match command {
        ReviewCommand::PushBranch => review.update(cx, |review, cx| review.push(handle, cx)),
        ReviewCommand::CommitAndPush => send(PromptAction::CommitAndPush, cx),
        ReviewCommand::CreateOrUpdatePr => send(create_or_update(review, cx), cx),
        ReviewCommand::CreateDraftPr => {
            let draft = review.read(cx).draft();
            send(
                PromptAction::CreatePr {
                    draft: true,
                    title: draft.title,
                    body: draft.body,
                },
                cx,
            );
        }
        ReviewCommand::CreatePrManually => {
            review.update(cx, |review, cx| review.compare(handle, cx));
        }
        ReviewCommand::MarkPrReady => review.update(cx, |review, cx| review.mark_ready(handle, cx)),
        ReviewCommand::MergePr => dialogs::merge(review.clone(), window, cx),
        ReviewCommand::ResolveConflicts => resolve_conflicts(review, window, cx),
        ReviewCommand::FixErrors => fix_errors(review, window, cx),
        ReviewCommand::ReviewChanges => send(PromptAction::Review, cx),
        ReviewCommand::RefreshChecks => review.update(cx, |review, cx| review.refresh(handle, cx)),
        _ => return false,
    }
    true
}

/// Create PR with no open pull request, Update PR with one: the editor's
/// words, the ones the user didn't touch seeded from the pull request.
fn create_or_update(review: &Entity<ReviewState>, cx: &App) -> PromptAction {
    let state = review.read(cx);
    let draft = state.draft();
    let open = state
        .shown()
        .checks
        .as_ref()
        .and_then(|checks| checks.pr.as_ref())
        .is_some_and(|pr| matches!(pr.state, PrState::Draft | PrState::Open))
        || state
            .shown()
            .workspace
            .and_then(|workspace| state.app().read(cx).store().workspace(workspace))
            .and_then(|summary| summary.pr)
            .is_some_and(|pill| {
                !matches!(
                    pill,
                    ensemblr_core::review::pr::PrPill::Merged
                        | ensemblr_core::review::pr::PrPill::Closed
                )
            });
    if open {
        PromptAction::UpdatePr {
            title: draft.title,
            body: draft.body,
            title_touched: draft.title_touched,
            body_touched: draft.body_touched,
        }
    } else {
        PromptAction::CreatePr {
            draft: false,
            title: draft.title,
            body: draft.body,
        }
    }
}

/// Asks the agent to resolve the conflicts the daemon lists now for the
/// Workspace `review` shows, using `window` for toasts and `cx`. Nothing is
/// asked once another Workspace shows: its agent isn't the one asked.
fn resolve_conflicts(review: &Entity<ReviewState>, window: &Window, cx: &mut App) {
    let handle = Some(window.window_handle());
    review.update(cx, |review, cx| {
        review.run_while_shown(
            |client, workspace| async move { client.list_conflicts(workspace).await },
            handle,
            cx,
            |review, conflicts, window, cx| {
                let files: Vec<RepoPath> = conflicts
                    .in_progress
                    .into_iter()
                    .chain(conflicts.against_base)
                    .collect();
                if files.is_empty() {
                    say(window, crate::strings::review::said::NOTHING_CONFLICTS, cx);
                    return;
                }
                review.send_action(PromptAction::ResolveConflicts { files }, window, cx);
            },
        );
    });
}

/// Asks the agent to fix the checks that fail now for the Workspace `review`
/// shows, using `window` for toasts and `cx`. With the forge's last refresh
/// failed, whatever checks are cached are stale, so says why instead; with
/// none failing any more, says so.
fn fix_errors(review: &Entity<ReviewState>, window: &Window, cx: &mut App) {
    let handle = Some(window.window_handle());
    review.update(cx, |review, cx| {
        review.run_while_shown(
            |client, workspace| async move {
                let feed = client
                    .subscribe_checks(workspace, ChecksWant::BAND_ONLY)
                    .await?;
                Ok(feed.start().clone())
            },
            handle,
            cx,
            |review, checks, window, cx| {
                if let Some(failure) = checks.failure {
                    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
                    let since = crate::strings::review::ago(failure.since, now);
                    let why =
                        crate::strings::review::checks::refresh_failed(&failure.problem, &since);
                    say(window, why, cx);
                    return;
                }
                let failing: Vec<_> = checks
                    .pr
                    .map(|pr| pr.checks)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|check| matches!(check.state, CheckState::Fail | CheckState::Cancelled))
                    .collect();
                if failing.is_empty() {
                    let none = crate::strings::review::reason(ReviewReason::NoFailingChecks);
                    say(window, none, cx);
                    return;
                }
                review.send_action(PromptAction::FixErrors { failing }, window, cx);
            },
        );
    });
}

/// `text` as information in `window`, when there is one, with `cx`.
fn say(window: Option<AnyWindowHandle>, text: impl Into<gpui::SharedString>, cx: &mut App) {
    if let Some(window) = window {
        crate::state::toast::info(window, text, cx);
    }
}

/// The code surface's commands; whether `command` was one.
fn surface(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let toggle = |change: fn(&mut crate::state::review::Prefs), cx: &mut App| {
        review.update(cx, |review, cx| review.set_prefs(change, cx));
    };
    let doc = review.read(cx).active();
    match command {
        ReviewCommand::ToggleSplit => toggle(|prefs| prefs.split = !prefs.split, cx),
        ReviewCommand::ToggleWrap => toggle(|prefs| prefs.wrap = !prefs.wrap, cx),
        ReviewCommand::ToggleHiddenChars => toggle(|prefs| prefs.hidden = !prefs.hidden, cx),
        ReviewCommand::ToggleFileMode => toggle(|prefs| prefs.whole = !prefs.whole, cx),
        ReviewCommand::ToggleMarkdownSource => toggle(|prefs| prefs.source = !prefs.source, cx),
        ReviewCommand::NextChange | ReviewCommand::PreviousChange => {
            let forward = command == ReviewCommand::NextChange;
            if let Some(doc) = doc {
                doc.update(cx, |doc, cx| doc.step_change(forward, cx));
            }
        }
        ReviewCommand::AddComment => {
            if let Some(doc) = doc {
                // Over rendered Markdown the rows don't show: Source shows
                // them, and the note goes on the whole file.
                let rendered = doc
                    .read(cx)
                    .renders_markdown(review.read(cx).prefs().source);
                if rendered {
                    toggle(|prefs| prefs.source = true, cx);
                }
                doc.update(cx, |doc, cx| {
                    let at = if rendered {
                        None
                    } else {
                        doc.line_of(doc.cursor())
                    };
                    doc.start_comment(at, window, cx);
                });
            }
        }
        ReviewCommand::SubmitComment => {
            if let Some(doc) = doc {
                doc.update(cx, |doc, cx| doc.submit_comment(window, cx));
            }
        }
        _ => return false,
    }
    true
}

/// The next or previous visible changed file from the diff in front of
/// `state`, in the Changes tab's current order. Closed folders are skipped.
fn adjacent_changed_file(state: &ReviewState, forward: bool) -> Option<RepoPath> {
    let front = state.front()?;
    if !matches!(front, Preview::Diff { .. } | Preview::Conflict { .. }) {
        return None;
    }
    let path = state.front_path()?;
    let list = state.shown().changes.as_ref()?;
    let view = state.view();
    let rows = changes::rows(list, view.grouping, &view.collapsed);
    let mut files = rows.iter().filter_map(|row| match row {
        ChangeRow::File { index, .. } => list.files.get(*index).map(|file| &file.path),
        ChangeRow::Folder { .. } | ChangeRow::Heading { .. } => None,
    });
    let next = if forward {
        files.find(|file| *file == path)?;
        files.next()
    } else {
        let mut files = files.rev();
        files.find(|file| *file == path)?;
        files.next()
    };
    next.cloned()
}

/// A file a command acts on.
struct Target {
    path: RepoPath,
    /// The source of the diff it was named from; `None` for the panel's.
    source: Option<DiffSource>,
    /// The Child worktree it is in; `None` for the root.
    worktree: Option<WorktreeId>,
}

/// The file the file commands act on: the document in front's, else the
/// Changes row the keyboard is on. A file outside the worktree in front
/// has none: the row behind it isn't what the user is looking at.
fn current_file(review: &Entity<ReviewState>, cx: &App) -> Option<Target> {
    let state = review.read(cx);
    let shown = state.shown().workspace?;
    // A diff in front keeps its own source: the panel's may name another.
    match state
        .active()
        .map(|doc| doc.read(cx))
        .filter(|doc| doc.workspace() == shown)
    {
        Some(doc) => Some(Target {
            path: doc.path()?.clone(),
            source: doc.diff_source(),
            worktree: doc.worktree(),
        }),
        // A cursor left from another source names a file this list lacks.
        None => state
            .view()
            .cursor
            .clone()
            .filter(|path| {
                state
                    .shown()
                    .changes
                    .as_ref()
                    .is_some_and(|list| list.files.iter().any(|file| &file.path == path))
            })
            .map(|path| Target {
                path,
                source: None,
                worktree: state.view().worktree,
            }),
    }
}

/// Runs a file command on `path`, a row of Changes or All files: a file of
/// the worktree they show, from their source.
pub(crate) fn on_file(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    path: RepoPath,
    window: &mut Window,
    cx: &mut App,
) {
    let target = Target {
        path,
        source: None,
        worktree: review.read(cx).view().worktree,
    };
    on_file_from(command, review, target, false, window, cx);
}

/// Runs a file command on `path` of the root worktree, as Go to File and a
/// Checks thread name it, whatever worktree Changes and All files show.
pub(crate) fn on_root_file(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    path: RepoPath,
    window: &mut Window,
    cx: &mut App,
) {
    let target = Target {
        path,
        source: None,
        worktree: None,
    };
    on_file_from(command, review, target, false, window, cx);
}

/// Runs `command` on `target` in `review`'s Workspace, using `window` for
/// dialogs. A diff with its own `source` keeps it even if the panel shows
/// a conflict in another source. Otherwise the panel's source and conflicts
/// apply. When `focus_diff` is set, the opened diff takes the keyboard.
///
/// A Child worktree's files are read-only, and a conflict is read in the
/// root only. The panel's change list says which files are in conflict or
/// viewed for the worktree it shows alone: for a file of another, neither is
/// known, so no conflict view opens and no Viewed mark is toggled.
fn on_file_from(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    target: Target,
    focus_diff: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = Some(window.window_handle());
    let state = review.read(cx);
    let Some(workspace) = state.shown().workspace else {
        return;
    };
    let Target {
        path,
        source,
        worktree,
    } = target;
    if worktree.is_some()
        && matches!(
            command,
            ReviewCommand::AttachToChat
                | ReviewCommand::AttachDiffToChat
                | ReviewCommand::DiscardFile
                | ReviewCommand::ToggleViewed
        )
    {
        return;
    }
    let front = source.is_some();
    let source = source.unwrap_or(state.view().source);
    let list = (state.view().worktree == worktree)
        .then(|| state.shown().changes.as_ref())
        .flatten();
    let changed = list.and_then(|list| list.files.iter().find(|file| file.path == path).cloned());
    let viewed = list.map(|list| list.viewed.contains(&path));
    match command {
        ReviewCommand::OpenDiff => {
            let conflicted = worktree.is_none()
                && changed.is_some_and(|file| file.status == ChangeStatus::Conflicted);
            let preview = if !front && conflicted {
                Preview::Conflict { workspace, path }
            } else {
                Preview::Diff {
                    workspace,
                    source,
                    worktree,
                    path,
                }
            };
            review.update(cx, |review, cx| {
                if focus_diff {
                    review.open_focused_diff(preview, cx);
                } else {
                    review.open(preview, cx);
                }
            });
        }
        ReviewCommand::OpenFile => review.update(cx, |review, cx| {
            review.open(
                Preview::File {
                    workspace,
                    worktree,
                    file: FileRef::Workspace { path },
                },
                cx,
            );
        }),
        ReviewCommand::AttachToChat => {
            review.update(cx, |review, cx| review.paths_to_chat(vec![path], cx));
        }
        ReviewCommand::AttachDiffToChat => review.update(cx, |review, cx| {
            review.to_chat(DocumentSelection::Diff { source, path }, handle, cx);
        }),
        ReviewCommand::DiscardFile => {
            let name = path.to_string();
            dialogs::discard(
                review.clone(),
                DiscardScope::Files { paths: vec![path] },
                Some(&name),
                window,
                cx,
            );
        }
        ReviewCommand::CopyPath => {
            crate::state::toast::copy(window.window_handle(), path.to_string(), cx);
        }
        ReviewCommand::ToggleViewed => {
            if let Some(viewed) = viewed {
                review.update(cx, |review, cx| {
                    review.set_viewed(path, !viewed, handle, cx);
                });
            }
        }
        _ => tracing::debug!(?command, "not a file command"),
    }
}

/// A row menu's Keep Open: `path` opened by `open`, Open Diff or Open
/// File, then kept as a tab of its own rather than the preview tab.
pub(crate) fn keep_open(
    open: ReviewCommand,
    review: &Entity<ReviewState>,
    path: RepoPath,
    window: &mut Window,
    cx: &mut App,
) {
    // With nothing opened, Keep would keep whatever preview is in front.
    if review.read(cx).shown().workspace.is_none() {
        return;
    }
    on_file(open, review, path, window, cx);
    review.update(cx, |_, cx| cx.emit(KeepPreview));
}

/// Runs a thread command on `thread`.
pub(crate) fn on_thread(
    command: ReviewCommand,
    review: &Entity<ReviewState>,
    thread: &ThreadRef,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = Some(window.window_handle());
    match (command, thread) {
        (ReviewCommand::AddCommentToChat, ThreadRef::Local(id)) => {
            review.update(cx, |review, cx| {
                review.to_chat(
                    DocumentSelection::Comments {
                        comments: vec![*id],
                    },
                    handle,
                    cx,
                );
            });
        }
        (ReviewCommand::AddCommentToChat, ThreadRef::Github(url)) => {
            let urls = vec![url.clone()];
            review.update(cx, |review, cx| {
                review.to_chat(DocumentSelection::Github { urls }, handle, cx);
            });
        }
        (ReviewCommand::ResolveComment, ThreadRef::Local(id)) => {
            let resolved = review
                .read(cx)
                .shown()
                .review
                .comments
                .iter()
                .any(|view| view.comment.id == *id && view.comment.resolved.is_some());
            review.update(cx, |review, cx| {
                review.set_resolved(*id, !resolved, handle, cx);
            });
        }
        (ReviewCommand::ReplyToComment, ThreadRef::Local(id)) => {
            dialogs::reply(review.clone(), *id, window, cx);
        }
        (ReviewCommand::DeleteComment, ThreadRef::Local(id)) => {
            dialogs::delete_comment(review.clone(), *id, window, cx);
        }
        (ReviewCommand::OpenOnGithub, ThreadRef::Github(url)) => cx.open_url(url),
        _ => tracing::debug!(?command, "not for this thread"),
    }
}

/// Attaches one command's handler.
type Bind = fn(Div, &Ctx, &Entity<ReviewState>, ReviewCommand) -> Div;

/// `root` with `A`'s handler for `command` when it is live in `ctx`: each
/// runs through [`run`].
fn bind<A: Action>(
    root: Div,
    ctx: &Ctx,
    review: &Entity<ReviewState>,
    command: ReviewCommand,
) -> Div {
    let review = review.clone();
    on(
        root,
        CommandId::Review(command),
        ctx,
        move |_: &A, window, cx| run(command, &review, window, cx),
    )
}

/// Each command's handler, by its action.
const BINDS: [(ReviewCommand, Bind); 43] = [
    (ReviewCommand::SearchFiles, bind::<table::SearchFiles>),
    (
        ReviewCommand::KeepPreviewTabOpen,
        bind::<table::KeepPreviewTabOpen>,
    ),
    (ReviewCommand::PushBranch, bind::<table::PushBranch>),
    (ReviewCommand::CommitAndPush, bind::<table::CommitAndPush>),
    (
        ReviewCommand::CreateOrUpdatePr,
        bind::<table::CreateOrUpdatePr>,
    ),
    (ReviewCommand::CreateDraftPr, bind::<table::CreateDraftPr>),
    (
        ReviewCommand::CreatePrManually,
        bind::<table::CreatePrManually>,
    ),
    (ReviewCommand::MarkPrReady, bind::<table::MarkPrReady>),
    (ReviewCommand::MergePr, bind::<table::MergePr>),
    (
        ReviewCommand::ResolveConflicts,
        bind::<table::ResolveConflicts>,
    ),
    (ReviewCommand::FixErrors, bind::<table::FixErrors>),
    (ReviewCommand::ReviewChanges, bind::<table::ReviewChanges>),
    (ReviewCommand::RefreshChecks, bind::<table::RefreshChecks>),
    (
        ReviewCommand::DiscardAllUncommitted,
        bind::<table::DiscardAllUncommitted>,
    ),
    (
        ReviewCommand::AddAllCommentsToChat,
        bind::<table::AddAllCommentsToChat>,
    ),
    (ReviewCommand::ShowAgents, bind::<table::ShowAgents>),
    (ReviewCommand::ShowAllFiles, bind::<table::ShowAllFiles>),
    (ReviewCommand::ShowChanges, bind::<table::ShowChanges>),
    (ReviewCommand::ShowChecks, bind::<table::ShowChecks>),
    (
        ReviewCommand::ShowUncommitted,
        bind::<table::ShowUncommitted>,
    ),
    (ReviewCommand::ToggleSplit, bind::<table::ToggleSplit>),
    (ReviewCommand::ToggleWrap, bind::<table::ToggleWrap>),
    (
        ReviewCommand::ToggleHiddenChars,
        bind::<table::ToggleHiddenChars>,
    ),
    (ReviewCommand::ToggleFileMode, bind::<table::ToggleFileMode>),
    (
        ReviewCommand::ToggleMarkdownSource,
        bind::<table::ToggleMarkdownSource>,
    ),
    (ReviewCommand::ToggleViewed, bind::<table::ToggleViewed>),
    (ReviewCommand::NextChange, bind::<table::NextChange>),
    (ReviewCommand::PreviousChange, bind::<table::PreviousChange>),
    (ReviewCommand::NextFile, bind::<table::NextFile>),
    (ReviewCommand::PreviousFile, bind::<table::PreviousFile>),
    (ReviewCommand::AddComment, bind::<table::AddComment>),
    (ReviewCommand::SubmitComment, bind::<table::SubmitComment>),
    (ReviewCommand::OpenDiff, bind::<table::OpenDiff>),
    (ReviewCommand::OpenFile, bind::<table::OpenFile>),
    (ReviewCommand::AttachToChat, bind::<table::AttachToChat>),
    (
        ReviewCommand::AttachDiffToChat,
        bind::<table::AttachDiffToChat>,
    ),
    (ReviewCommand::DiscardFile, bind::<table::DiscardFile>),
    (ReviewCommand::CopyPath, bind::<table::CopyPath>),
    (
        ReviewCommand::AddCommentToChat,
        bind::<table::AddCommentToChat>,
    ),
    (ReviewCommand::ResolveComment, bind::<table::ResolveComment>),
    (ReviewCommand::ReplyToComment, bind::<table::ReplyToComment>),
    (ReviewCommand::DeleteComment, bind::<table::DeleteComment>),
    (ReviewCommand::OpenOnGithub, bind::<table::OpenOnGithub>),
];

/// `root`, the Main window's, with every review command's handler that is
/// live in `ctx`.
pub(crate) fn attach(root: Div, ctx: &Ctx, review: &Entity<ReviewState>) -> Div {
    BINDS.iter().fold(root, |root, (command, bind)| {
        bind(root, ctx, review, *command)
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::pr::PrPill;
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use gpui_component::WindowExt as _;
    use serde_json::{Value, json};

    use crate::command::review::ReviewCommand;
    use crate::model::workspaces::testing::workspace;
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    use crate::state::review::ReviewState;
    use crate::ui::review::fixtures;
    use crate::ui::review::tests::connected_with;

    /// The daemon's answer to a review `request`: the review subscription
    /// opens, `checks` answers a Checks one, and the rest is refused.
    fn answer(request: &Value, checks: Option<&Value>) -> Value {
        match (request["review"].as_str(), checks) {
            (Some("subscribe_review"), _) => json!({"ok": {
                "type": "review",
                "review": "review_subscribed",
                "view": {
                    "comments": [],
                    "github": {"threads": [], "fetched_at": null, "failure": null},
                    "todos": [],
                },
            }}),
            (Some("subscribe_checks"), Some(checks)) => {
                json!({"ok": {"type": "review", "review": "checks_subscribed", "checks": checks}})
            }
            _ => json!({"err": {"code": "unsupported"}}),
        }
    }

    /// Runs `command` on a review whose daemon answers Checks with `checks`,
    /// in a new window of `cx` that shows toasts, and waits for one. Returns
    /// the daemon, the runtime and the window.
    fn toasted(
        command: ReviewCommand,
        checks: Option<Value>,
        cx: &mut TestAppContext,
    ) -> (FakeDaemon, tokio::runtime::Runtime, &mut VisualTestContext) {
        let summary = workspace(1, 1, "Review the diff");
        let (fake, runtime, review): (_, _, Entity<ReviewState>) =
            connected_with(cx, summary, move |request| answer(request, checks.as_ref()));
        cx.run_until_parked();
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        window.update(|window, cx| super::run(command, &review, window, cx));
        let handle = window.update(|window, _| window.window_handle());
        wait_until(window, |cx| {
            cx.update_window(handle, |_, window, cx| window.notifications(cx).len() == 1)
                .expect("the window stays")
        });
        (fake, runtime, window)
    }

    #[gpui::test]
    fn resolve_conflicts_says_why_it_was_refused(cx: &mut TestAppContext) {
        toasted(ReviewCommand::ResolveConflicts, None, cx);
    }

    #[gpui::test]
    fn fix_errors_says_why_it_was_refused(cx: &mut TestAppContext) {
        toasted(ReviewCommand::FixErrors, None, cx);
    }

    #[gpui::test]
    fn fix_errors_after_a_failed_refresh_asks_no_agent(cx: &mut TestAppContext) {
        let mut stale = fixtures::checks(PrPill::Failing);
        stale.failure = fixtures::refresh_failed().failure;
        let stale = serde_json::to_value(stale).expect("it serialises");
        let (fake, _runtime, window) = toasted(ReviewCommand::FixErrors, Some(stale), cx);
        window.run_until_parked();
        assert!(
            fake.requests("review")
                .iter()
                .all(|request| request["review"] != "send_action")
        );
    }

    #[gpui::test]
    fn fix_errors_with_nothing_failing_any_more_asks_no_agent(cx: &mut TestAppContext) {
        let passing = serde_json::to_value(fixtures::checks(PrPill::Ready)).expect("it serialises");
        let (fake, _runtime, window) = toasted(ReviewCommand::FixErrors, Some(passing), cx);
        window.run_until_parked();
        assert!(
            fake.requests("review")
                .iter()
                .all(|request| request["review"] != "send_action")
        );
    }
}
