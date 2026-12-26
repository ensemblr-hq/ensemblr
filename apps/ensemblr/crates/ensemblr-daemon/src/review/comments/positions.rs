//! Where each comment sits on this Machine (`comment_positions`): written
//! with the comment, relocated when its file changes, first through Builder
//! A's diff from the text it last sat in, else by searching the file for
//! its line (`ensemblr_core::review::anchor::relocate`), else outdated.
//! Read once per Workspace and checked against the files as they are then,
//! which is how positions come back after a restart.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::review::anchor::{self, Placement, Side};
use ensemblr_core::review::comment::Comment;
use ensemblr_core::review::{CommentId, ContentHash};
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_protocol::Failure;
use rusqlite::{Connection, Transaction, params};

use crate::review::changes::{self, Text};
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

/// Where one comment sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Position {
    /// The content of the text it was placed in.
    pub(super) content: ContentHash,
    /// Its line there, if it has one.
    pub(super) line: Option<u32>,
    /// Where it sits.
    pub(super) placement: Placement,
}

impl Position {
    /// Where a comment written on `line` of `content` sits.
    pub(super) fn written(content: ContentHash, line: Option<u32>) -> Self {
        Self {
            content,
            line,
            placement: line.map_or(Placement::File, |line| Placement::At { line }),
        }
    }
}

/// The content of a position whose file is gone: git's null id, which no
/// text has, so the file's return is placed afresh, the same bytes included.
const NO_TEXT: ContentHash = ContentHash::from_bytes([0; 20]);

/// Every Workspace's positions, once read.
pub(super) type Positions = HashMap<WorkspaceId, HashMap<CommentId, Position>>;

/// Writes `position` of `comment`.
pub(super) fn put(
    sql: &Transaction<'_>,
    workspace: WorkspaceId,
    comment: CommentId,
    position: &Position,
) -> Result<(), StoreError> {
    let placement = serde_json::to_string(&position.placement)
        .map_err(|error| StoreError::Encode(error.to_string()))?;
    sql.execute(
        "INSERT OR REPLACE INTO comment_positions (comment, workspace, content, line, placement)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            comment.to_string(),
            workspace.to_string(),
            position.content.to_string(),
            position.line,
            placement
        ],
    )?;
    Ok(())
}

/// Forgets `comment`'s position.
pub(super) fn forget(sql: &Transaction<'_>, comment: CommentId) -> Result<(), StoreError> {
    sql.execute(
        "DELETE FROM comment_positions WHERE comment = ?1",
        params![comment.to_string()],
    )?;
    Ok(())
}

fn stored(
    connection: &Connection,
    workspace: WorkspaceId,
) -> Result<HashMap<CommentId, Position>, StoreError> {
    let mut select = connection.prepare(
        "SELECT comment, content, line, placement FROM comment_positions WHERE workspace = ?1",
    )?;
    let rows = select.query_map(params![workspace.to_string()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<u32>>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut positions = HashMap::new();
    for row in rows {
        let (comment, content, line, placement) = row?;
        let (Ok(comment), Ok(content), Ok(placement)) = (
            comment.parse::<CommentId>(),
            content.parse::<ContentHash>(),
            serde_json::from_str::<Placement>(&placement),
        ) else {
            continue;
        };
        positions.insert(
            comment,
            Position {
                content,
                line,
                placement,
            },
        );
    }
    Ok(positions)
}

/// Reads `workspace`'s positions the first time they are needed, then
/// checks every comment against its file as it is now. Whether a placement
/// changed.
pub(super) async fn load(shared: &Arc<Shared>, workspace: WorkspaceId) -> bool {
    let comments = &shared.review.comments;
    if lock(&comments.positions).contains_key(&workspace) {
        return false;
    }
    let read = shared
        .state
        .store()
        .read(|connection| stored(connection, workspace))
        .unwrap_or_else(|error| {
            tracing::warn!(%error, %workspace, "couldn't read the comments' positions");
            HashMap::new()
        });
    lock(&comments.positions).entry(workspace).or_insert(read);
    relocate(shared, workspace, |_| true).await
}

/// Where `comment` sits: as last worked out, else where it was written.
pub(super) fn placement(shared: &Shared, workspace: WorkspaceId, comment: &Comment) -> Placement {
    lock(&shared.review.comments.positions)
        .get(&workspace)
        .and_then(|positions| positions.get(&comment.id))
        .map_or_else(
            || Position::written(comment.anchor.content, comment.anchor.line).placement,
            |position| position.placement,
        )
}

/// The text a comment on `side` of `path` sits in: the worktree's, or the
/// All changes source's base.
pub(super) async fn side_text(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    side: Side,
    path: &RepoPath,
) -> Result<Option<Text>, Failure> {
    match side {
        Side::New => changes::worktree_text(shared, workspace, path).await,
        Side::Old => changes::base_text(shared, workspace, path).await,
    }
}

/// Whether a change to the worktree's `paths` touches `comment`.
pub(super) fn touches(
    paths: &std::collections::BTreeSet<std::path::PathBuf>,
    comment: &Comment,
) -> bool {
    comment.anchor.side == Side::New && paths.contains(Path::new(comment.path.as_str()))
}

/// Works out again where the comments `wanted` picks sit. Whether a
/// placement changed.
pub(super) async fn relocate(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    wanted: impl Fn(&Comment) -> bool,
) -> bool {
    let held = Arc::clone(
        lock(&shared.review.comments.relocating)
            .entry(workspace)
            .or_default(),
    );
    let _held = held.lock().await;
    let mut groups: BTreeMap<(RepoPath, bool), Vec<Comment>> = BTreeMap::new();
    shared.review.records.read(workspace, |state| {
        for comment in state.comments.values().filter(|comment| wanted(comment)) {
            let old = comment.anchor.side == Side::Old;
            groups
                .entry((comment.path.clone(), old))
                .or_default()
                .push(comment.clone());
        }
    });
    let mut moved = Vec::new();
    for ((path, old), comments) in groups {
        let side = if old { Side::Old } else { Side::New };
        match side_text(shared, workspace, side, &path).await {
            Ok(text) => moved.extend(place(shared, workspace, text.as_ref(), &comments).await),
            Err(failure) => {
                tracing::debug!(%workspace, %path, %failure, "couldn't read a commented file");
            }
        }
    }
    if moved.is_empty() {
        return false;
    }
    let written = shared.state.store().local(|sql| {
        moved
            .iter()
            .try_for_each(|(comment, position)| put(sql, workspace, *comment, position))
    });
    if let Err(error) = written {
        tracing::warn!(%error, %workspace, "couldn't keep the comments' positions");
    }
    let mut positions = lock(&shared.review.comments.positions);
    let positions = positions.entry(workspace).or_default();
    let mut changed = false;
    for (comment, position) in moved {
        let before = positions.insert(comment, position);
        changed |= before.map(|before| before.placement) != Some(position.placement);
    }
    changed
}

/// Where each of `comments` sits in `text` (`None`: the file is gone), for
/// those whose content changed. In the very text a comment was written in it
/// goes back where it was written, whatever its stored position says: a
/// search could not tell two identical lines apart.
async fn place(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    text: Option<&Text>,
    comments: &[Comment],
) -> Vec<(CommentId, Position)> {
    let mut moved = Vec::new();
    let lines: Vec<&str> = text
        .map(|text| text.text.lines().collect())
        .unwrap_or_default();
    for comment in comments {
        let last = lock(&shared.review.comments.positions)
            .get(&workspace)
            .and_then(|positions| positions.get(&comment.id))
            .copied();
        let Some(text) = text else {
            moved.push((
                comment.id,
                Position {
                    content: NO_TEXT,
                    line: None,
                    placement: Placement::Outdated,
                },
            ));
            continue;
        };
        if text.hash == comment.anchor.content {
            let written = Position::written(text.hash, comment.anchor.line);
            if last != Some(written) {
                moved.push((comment.id, written));
            }
            continue;
        }
        if last.is_some_and(|last| last.content == text.hash) {
            continue;
        }
        let placement = if comment.anchor.line.is_none() {
            Placement::File
        } else {
            let from = last.map_or(comment.anchor.content, |last| last.content);
            let at = last.map_or(comment.anchor.line, |last| last.line);
            let map = match at {
                Some(_) => changes::line_map(shared, from, text.hash).await,
                None => None,
            };
            anchor::relocate(&comment.anchor, at, map.as_ref(), &lines)
        };
        let line = match placement {
            Placement::At { line } => Some(line),
            Placement::File | Placement::Outdated => None,
        };
        moved.push((
            comment.id,
            Position {
                content: text.hash,
                line,
                placement,
            },
        ));
    }
    moved
}
