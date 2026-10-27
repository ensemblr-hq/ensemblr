//! What brings Shells and Terminal agents back after a daemon restart:
//! their rows in the local `terminals` table (never synced, ADR 0113) and
//! their scrollback in the worktree's `.context/terminals/<id>.log`, a
//! name built from the id alone and written `0600`, after the redactor.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::terminal::{TerminalId, TerminalKind, TuiHarness};
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::WorkState;
use ensemblr_terminal::Terminal;
use rusqlite::params;

use super::start;
use crate::shared::Shared;
use crate::store::StoreError;

/// The rule between a restored terminal's old scrollback and its new
/// process: dim, and no words (ADR 0115); the app labels the pane.
fn rule() -> Vec<u8> {
    format!("\x1b[2m{}\x1b[0m\r\n", "─".repeat(80)).into_bytes()
}

/// Where `terminal`'s scrollback is saved in `worktree`.
pub(super) fn log_path(worktree: &Path, terminal: TerminalId) -> PathBuf {
    let name = terminal.to_string();
    // An id spells a file name and nothing else.
    debug_assert!(
        name.bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    );
    worktree
        .join(".context")
        .join("terminals")
        .join(format!("{name}.log"))
}

/// Saves `terminal`'s scrollback in `worktree`, best effort.
pub(super) fn save(worktree: &Path, terminal: &Terminal) {
    let path = log_path(worktree, terminal.id());
    if let Err(error) = write_private(&path, &terminal.history_ansi()) {
        tracing::warn!(%error, terminal = %terminal.id(), "couldn't save a terminal's scrollback");
    }
}

/// Writes `bytes` to `path`, readable by the user alone, so a reader sees
/// the old file or the new one.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)?;
    }
    let temporary = path.with_extension("log.tmp");
    let _stale = fs::remove_file(&temporary);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)
}

/// A kept terminal's row.
struct Kept {
    id: TerminalId,
    workspace: WorkspaceId,
    kind: TerminalKind,
}

/// Records a new Shell or Terminal agent, so it comes back after a
/// restart.
pub(super) fn remember(
    shared: &Shared,
    terminal: TerminalId,
    workspace: WorkspaceId,
    kind: &TerminalKind,
) {
    let (text, ordinal) = match kind {
        TerminalKind::Shell { ordinal } => ("shell".to_owned(), *ordinal),
        TerminalKind::Agent { harness } => (format!("agent:{}", harness.program()), 0),
        TerminalKind::Setup | TerminalKind::Run { .. } => return,
    };
    let stored = shared.state.store().local(|sql| {
        sql.execute(
            "INSERT OR REPLACE INTO terminals (id, workspace, kind, ordinal, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                terminal.to_string(),
                workspace.to_string(),
                text,
                ordinal,
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    });
    if let Err(error) = stored {
        tracing::error!(%error, %terminal, "couldn't keep a terminal's row");
    }
}

/// Forgets a closed Shell or Terminal agent: its row and its scrollback.
pub(super) fn forget(shared: &Shared, workspace: WorkspaceId, terminal: TerminalId) {
    drop_row(shared, terminal);
    if let Some(worktree) = super::worktree(shared, workspace) {
        let _gone = fs::remove_file(log_path(&worktree, terminal));
    }
}

/// Forgets every row of `workspace`, archived or deleted: its scrollback
/// goes with its `.context/`.
pub(super) fn forget_workspace(shared: &Shared, workspace: WorkspaceId) {
    let dropped = shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM terminals WHERE workspace = ?1",
            params![workspace.to_string()],
        )?;
        Ok(())
    });
    if let Err(error) = dropped {
        tracing::error!(%error, %workspace, "couldn't forget a Workspace's terminals");
    }
}

fn drop_row(shared: &Shared, terminal: TerminalId) {
    let dropped = shared.state.store().local(|sql| {
        sql.execute(
            "DELETE FROM terminals WHERE id = ?1",
            params![terminal.to_string()],
        )?;
        Ok(())
    });
    if let Err(error) = dropped {
        tracing::error!(%error, %terminal, "couldn't forget a terminal's row");
    }
}

/// Every kept terminal's row; one that doesn't read is skipped.
fn rows(shared: &Shared) -> Vec<Kept> {
    let read = shared.state.store().read(|sql| {
        let mut statement =
            sql.prepare("SELECT id, workspace, kind, ordinal FROM terminals ORDER BY created_at")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, u16>(3)?,
            ))
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    });
    read.unwrap_or_else(|error: StoreError| {
        tracing::error!(%error, "couldn't read the kept terminals");
        Vec::new()
    })
    .into_iter()
    .filter_map(|(id, workspace, kind, ordinal)| {
        let kind = match kind.as_str() {
            "shell" => TerminalKind::Shell { ordinal },
            agent => {
                let program = agent.strip_prefix("agent:")?;
                let harness = TuiHarness::ALL
                    .into_iter()
                    .find(|harness| harness.program() == program)?;
                TerminalKind::Agent { harness }
            }
        };
        Some(Kept {
            id: id.parse().ok()?,
            workspace: workspace.parse().ok()?,
            kind,
        })
    })
    .collect()
}

/// Brings back every kept terminal of a live Workspace under its old id,
/// its saved scrollback above the rule; forgets the rest. The log stays
/// until the next save, so a crash after a restore loses nothing.
pub(super) async fn restore(shared: &Arc<Shared>) {
    for kept in rows(shared) {
        let Some(worktree) = live_worktree(shared, kept.workspace) else {
            drop_row(shared, kept.id);
            continue;
        };
        let history = fs::read(log_path(&worktree, kept.id)).ok().map(|mut log| {
            log.extend_from_slice(&rule());
            log
        });
        let restored = start::restore(shared, kept.workspace, kept.id, kept.kind, history).await;
        if let Err(failure) = restored {
            tracing::warn!(%failure, terminal = %kept.id, "couldn't bring a terminal back");
            drop_row(shared, kept.id);
        }
    }
}

fn live_worktree(shared: &Shared, workspace: WorkspaceId) -> Option<PathBuf> {
    shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .filter(|entry| {
            entry.workspace.lifecycle == Lifecycle::Live && entry.work != WorkState::Missing
        })
        .map(|entry| entry.place.path.clone())
}
