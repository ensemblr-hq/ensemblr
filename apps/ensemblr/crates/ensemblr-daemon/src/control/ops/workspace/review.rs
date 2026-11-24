//! The diff and its review comments (rows 39–42), on phase 10's services:
//! All changes (the merge base of `HEAD` and the Base branch against the
//! worktree, untracked files included), cut to an agent's payload on whole
//! files, or one file cut on hunks; the Workspace's own comments (GitHub's
//! threads left out), added with the agent's Session as their author and
//! resolved one way. A comment op pulls the Checks panel forward once per
//! batch: a minute's quiet ends one.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ensemblr_control::args::workspace::{
    AddDiffComments, Args, GetDiffComments, GetWorkspaceDiff, ResolveDiffComments,
};
use ensemblr_control::envelope::Code;
use ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS;
use ensemblr_control::{Envelope, Origin, Reply};
use ensemblr_core::review::anchor::{Placement, Side};
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::{ChangeStatus, ChangedFile, CommentId, DiffSource};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_protocol::{Failure, FocusPanel, FocusTarget, NewComment, ReviewFailure};
use serde_json::{Value, json};

use super::board::fit_list;
use super::{failed, with};
use crate::control::dispatch::scope::target;
use crate::control::feed;
use crate::review::{changes, comments};
use crate::shared::Shared;
use crate::state::lock;

/// Routes the diff's and comments' ops; `None` for any other.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Reply> {
    Some(match args {
        Args::GetWorkspaceDiff(args) => diff(shared, origin, args).await,
        Args::GetDiffComments(args) => comments(shared, origin, args).await,
        Args::AddDiffComments(args) => add_comments(shared, origin, args).await,
        Args::ResolveDiffComments(args) => resolve_comments(shared, origin, args).await,
        _ => return None,
    })
}

/// How long after a comment op the next one pulls Checks forward again.
const BATCH_QUIET: Duration = Duration::from_secs(60);

/// What a diff read answers when the worktree isn't there.
fn diff_failed(failure: &Failure) -> Envelope {
    match failure {
        Failure::NoLiveWorkspace => Envelope::new(
            Code::NotFound,
            "The workspace has no worktree on this machine, so there is no diff to read.",
        ),
        Failure::WorktreeNotFound => Envelope::new(
            Code::NotFound,
            "That worktree is gone (merged or discarded), so there is no diff to read.",
        ),
        failure => failed("Reading the diff", failure),
    }
}

fn path(text: &str) -> Result<RepoPath, Envelope> {
    RepoPath::parse(text).map_err(|_| {
        Envelope::new(
            Code::InvalidArgs,
            format!("`{text}` isn't a path inside the workspace."),
        )
    })
}

/// The Child worktree `worktree_id` names, opened for reading; `None` for
/// the root worktree.
fn open_child(
    shared: &Arc<Shared>,
    origin: &Origin,
    workspace: WorkspaceId,
    worktree_id: Option<&str>,
) -> Result<Option<changes::Child>, Envelope> {
    let Some(text) = worktree_id else {
        return Ok(None);
    };
    let (_, worktree) = super::super::worktree::named(shared, origin, text)?;
    changes::Child::open(shared, workspace, worktree)
        .map(Some)
        .map_err(|failure| diff_failed(&failure))
}

/// `get_workspace_diff` with `stat`: the files and their counts.
async fn stat(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    child: Option<&changes::Child>,
    source: DiffSource,
) -> Reply {
    let list = match child {
        Some(child) => changes::child::change_list(shared, child, source).await,
        None => changes::change_list(shared, workspace, source).await,
    }
    .map_err(|failure| diff_failed(&failure))?;
    let (files, omitted) = fit_list(list.files.iter().map(file_row).collect());
    Ok(json!({
        "baseRef": list.base.as_ref().map_or("HEAD", |base| base.as_str()),
        "files": files,
        "summary": {
            "files": list.totals.files,
            "added": list.totals.added,
            "removed": list.totals.removed,
        },
        "truncated": omitted > 0,
        "omittedFiles": omitted,
    }))
}

/// `get_workspace_diff` with `filePath`: that file's patch.
async fn file_patch(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    child: Option<&changes::Child>,
    source: DiffSource,
    file: &str,
    base: &str,
) -> Reply {
    let at = path(file)?;
    let patch = match child {
        Some(child) => {
            changes::child::file_patch(shared, child, source, &at, MAX_AGENT_PAYLOAD_CHARS).await
        }
        None => changes::file_patch(shared, workspace, source, &at, MAX_AGENT_PAYLOAD_CHARS).await,
    }
    .map_err(|failure| diff_failed(&failure))?;
    Ok(json!({
        "baseRef": base,
        "diff": patch.text,
        "truncated": patch.cut,
        "omittedFiles": 0,
    }))
}

/// `get_workspace_diff`: the files and their counts (`stat`), one file's
/// patch (`filePath`), or every file's, cut on whole files. With
/// `worktreeId` it reads that Child worktree against its merge base with
/// the root's branch.
pub(super) async fn diff(shared: &Arc<Shared>, origin: &Origin, args: &GetWorkspaceDiff) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let child = open_child(shared, origin, workspace, args.worktree_id.as_deref())?;
    let source = DiffSource::AllChanges;
    if args.stat == Some(true) {
        return stat(shared, workspace, child.as_ref(), source).await;
    }
    let base = match &child {
        Some(child) => child.root_branch().to_owned(),
        None => base_ref(shared, workspace),
    };
    if let Some(file) = &args.file_path {
        return file_patch(shared, workspace, child.as_ref(), source, file, &base).await;
    }
    let patch = match &child {
        Some(child) => changes::child::patch(shared, child, source, MAX_AGENT_PAYLOAD_CHARS).await,
        None => changes::patch(shared, workspace, source, MAX_AGENT_PAYLOAD_CHARS).await,
    }
    .map_err(|failure| diff_failed(&failure))?;
    let answer = json!({
        "baseRef": base,
        "diff": patch.text,
        "truncated": !patch.omitted.is_empty(),
        "omittedFiles": patch.omitted.len(),
    });
    if patch.omitted.is_empty() {
        return Ok(answer);
    }
    let (omitted, _) = fit_list(
        patch
            .omitted
            .iter()
            .map(|path| Value::from(path.as_str()))
            .collect(),
    );
    let note = format!(
        "The diff was cut to fit. Read each file left out on its own with `{}` and \
         `filePath`, after `stat: true` for the list.",
        origin.spelling.tool("get_workspace_diff")
    );
    Ok(with(with(answer, "omitted", omitted), "note", note))
}

/// The Base branch the diff is against, as the Workspace records it.
fn base_ref(shared: &Shared, workspace: WorkspaceId) -> String {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .and_then(|entry| {
            entry
                .workspace
                .base
                .as_ref()
                .map(|base| base.as_str().to_owned())
        })
        .unwrap_or_else(|| "HEAD".to_owned())
}

fn file_row(file: &ChangedFile) -> Value {
    let status = match &file.status {
        ChangeStatus::Added => "added",
        ChangeStatus::Untracked => "untracked",
        ChangeStatus::Modified => "modified",
        ChangeStatus::Deleted => "deleted",
        ChangeStatus::Renamed { .. } => "renamed",
        ChangeStatus::Conflicted => "conflicted",
    };
    let from = match &file.status {
        ChangeStatus::Renamed { from } => Some(from.as_str()),
        _ => None,
    };
    json!({
        "filePath": file.path.as_str(),
        "status": status,
        "binary": file.binary,
        "added": file.lines.map(|lines| lines.added),
        "removed": file.lines.map(|lines| lines.removed),
        "from": from,
    })
}

/// `get_diff_comments`: the Workspace's own comments, unresolved first.
pub(super) async fn comments(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &GetDiffComments,
) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let only = args.file_path.as_deref().map(path).transpose()?;
    let views = comments::list(shared, workspace, only.as_ref(), false)
        .await
        .map_err(|failure| failed("Reading the comments", &failure))?;
    let rows = views
        .iter()
        .map(|view| {
            let comment = &view.comment;
            let line = match view.placement {
                Placement::At { line } => Some(line),
                Placement::File => None,
                Placement::Outdated => comment.anchor.line,
            };
            json!({
                "commentId": comment.id.to_string(),
                "filePath": comment.path.as_str(),
                "lineNumber": line.map(|line| line + 1),
                "body": comment.body,
                "origin": match comment.author {
                    CommentAuthor::User => "user",
                    CommentAuthor::Agent { .. } => "agent",
                    CommentAuthor::Github { .. } => "github",
                },
                "resolved": comment.resolved.is_some(),
                "outdated": view.placement == Placement::Outdated,
            })
        })
        .collect();
    let (comments, omitted) = fit_list(rows);
    Ok(json!({ "comments": comments, "omittedComments": omitted }))
}

/// The author an agent's comment is signed with: its Session.
fn author(origin: &Origin) -> Result<CommentAuthor, Envelope> {
    origin
        .session()
        .map(|session| CommentAuthor::Agent { session })
        .ok_or_else(|| {
            Envelope::new(
                Code::DeniedScope,
                "Review comments are signed by the conversation that writes them, and this \
                 caller isn't one. Say what you found in your output instead.",
            )
        })
}

/// `add_diff_comments`: up to 50 comments, each on a file or one of its
/// lines (counted from 1), signed by the agent's Session.
pub(super) async fn add_comments(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &AddDiffComments,
) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let author = author(origin)?;
    let new = args
        .comments
        .iter()
        .map(|comment| {
            let line = match comment.line_number {
                Some(0) => {
                    return Err(Envelope::new(
                        Code::InvalidArgs,
                        "Lines count from 1; leave `lineNumber` out for the whole file.",
                    ));
                }
                line => line.map(|line| line - 1),
            };
            Ok(NewComment {
                path: path(&comment.file_path)?,
                line,
                side: Side::New,
                body: comment.body.clone(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ids = comments::add(shared, workspace, author, new)
        .await
        .map_err(|failure| comment_failed(&failure))?;
    pull_checks(shared, workspace);
    Ok(json!({
        "added": ids.len(),
        "commentIds": ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "message": "The comments are in the workspace's Checks list, where the user reads them.",
    }))
}

fn comment_failed(failure: &Failure) -> Envelope {
    match failure {
        Failure::Review(
            ReviewFailure::LineOutOfRange { .. }
            | ReviewFailure::NotAFile { .. }
            | ReviewFailure::InvalidPath { .. },
        ) => Envelope::new(
            Code::InvalidArgs,
            format!(
                "A comment names a file or a line the diff doesn't have ({failure}). Check \
                     it against `stat: true`."
            ),
        ),
        failure => failed("Adding the comments", failure),
    }
}

/// `resolve_diff_comments`: resolves, never reopens; another Workspace's,
/// a deleted or an unknown id is `notFound`.
pub(super) async fn resolve_comments(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &ResolveDiffComments,
) -> Reply {
    let workspace = target(shared, origin, args.workspace_id.as_deref())?;
    let by = author(origin)?;
    let mut not_found = Vec::new();
    let mut already = Vec::new();
    let mut ids = Vec::new();
    for named in args.comment_ids.iter().cloned() {
        let id = named.parse::<CommentId>().ok();
        let resolved = id.and_then(|id| {
            shared.review.records.read(workspace, |state| {
                state
                    .comments
                    .get(&id)
                    .map(|comment| comment.resolved.is_some())
            })
        });
        match (id, resolved) {
            (Some(id), Some(false)) => ids.push(id),
            (Some(_), Some(true)) => already.push(named),
            _ => not_found.push(named),
        }
    }
    let resolved = if ids.is_empty() {
        comments::Resolved::default()
    } else {
        comments::resolve(shared, workspace, ids, by, true)
            .await
            .map_err(|failure| failed("Resolving the comments", &failure))?
    };
    not_found.extend(resolved.not_found.iter().map(ToString::to_string));
    if !resolved.changed.is_empty() {
        pull_checks(shared, workspace);
    }
    Ok(json!({
        "resolved": resolved.changed.len(),
        "resolvedIds": resolved.changed.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "alreadyResolved": already,
        "notFound": not_found,
        "message": "Resolving only marks comments done; it never reopens one.",
    }))
}

/// Brings `workspace`'s Checks panel forward, unless a comment op did in
/// the last [`BATCH_QUIET`]; each op extends the batch.
fn pull_checks(shared: &Arc<Shared>, workspace: WorkspaceId) {
    let now = Instant::now();
    let pulled = lock(&shared.control.policy.workspace.checks_pulled)
        .insert(workspace, now)
        .is_some_and(|last| now.duration_since(last) < BATCH_QUIET);
    if !pulled {
        feed::focus(
            shared,
            workspace,
            FocusTarget::Panel {
                panel: FocusPanel::Checks,
            },
        );
    }
}
