//! What brings Shells back after a daemon restart:
//! their rows in the local `terminals` table (never synced, ADR 0113) and
//! their scrollback in the worktree's `.context/terminals/<id>.log`, a
//! name built from the id alone and written `0600`, after the redactor.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::terminal::{SCROLLBACK_MB, TerminalId, TerminalKind};
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::WorkState;
use ensemblr_terminal::Terminal;
use rusqlite::params;

use super::start;
use crate::context_files;
use crate::shared::Shared;
use crate::store::StoreError;

/// The most of a saved log a restore reads: the largest scrollback the
/// setting takes, in bytes of cells.
fn log_max() -> u64 {
    u64::from(*SCROLLBACK_MB.end()) * 1_000_000
}

/// Where the logs live, relative to the worktree.
const LOG_DIR: &str = ".context/terminals";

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
    worktree.join(LOG_DIR).join(format!("{name}.log"))
}

/// Saves `terminal`'s scrollback in `worktree`, best effort.
pub(super) fn save(worktree: &Path, terminal: &Terminal) {
    // No more than a restore reads, so it reads the newest output.
    let max = usize::try_from(log_max()).unwrap_or(usize::MAX);
    if let Err(error) = write_private(worktree, terminal.id(), &terminal.history_ansi(max)) {
        tracing::warn!(%error, terminal = %terminal.id(), "couldn't save a terminal's scrollback");
    }
}

/// Writes `bytes` to `terminal`'s log in `worktree`, readable by the user
/// alone, so a reader sees the old file or the new one. A `.context/` an
/// agent made a link refuses the save.
fn write_private(worktree: &Path, terminal: TerminalId, bytes: &[u8]) -> io::Result<()> {
    context_files::dir_inside(worktree, Path::new(LOG_DIR), 0o700)?;
    let path = log_path(worktree, terminal);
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
    /// `None` for a kind this build doesn't keep: a Terminal agent an
    /// older build kept (ADR 0141).
    kind: Option<TerminalKind>,
}

/// Records a new Shell, so it comes back after a restart.
pub(super) fn remember(
    shared: &Shared,
    terminal: TerminalId,
    workspace: WorkspaceId,
    kind: &TerminalKind,
) {
    let (text, ordinal) = match kind {
        TerminalKind::Shell { ordinal } => ("shell".to_owned(), *ordinal),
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

/// Forgets a closed Shell: its row and its scrollback.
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
        let kind = (kind == "shell").then_some(TerminalKind::Shell { ordinal });
        Some(Kept {
            id: id.parse().ok()?,
            workspace: workspace.parse().ok()?,
            kind,
        })
    })
    .collect()
}

/// Brings back every kept terminal of a live Workspace under its old id,
/// its saved scrollback above the rule; forgets the rest, and every row
/// of a kind this build doesn't keep, with its log. The log stays until
/// the next save, so a crash after a restore loses nothing.
pub(super) async fn restore(shared: &Arc<Shared>) {
    for kept in rows(shared) {
        let Some(kind) = kept.kind else {
            forget(shared, kept.workspace, kept.id);
            continue;
        };
        let Some(worktree) = live_worktree(shared, kept.workspace) else {
            drop_row(shared, kept.id);
            continue;
        };
        let history = read_log(worktree, kept.id).await;
        let restored = start::restore(shared, kept.workspace, kept.id, kind, history).await;
        // Its row stays for the next start: a failure here (no PTY left, say)
        // may pass, and the Workspace's archive drops the row anyway.
        if let Err(failure) = restored {
            tracing::warn!(%failure, terminal = %kept.id, "couldn't bring a terminal back; trying again at the next start");
        }
    }
}

/// `terminal`'s saved scrollback with the rule after it, read off the
/// runtime's threads. A log that is a link, not a plain file or not there
/// reads as none; one over [`log_max`] is cut.
async fn read_log(worktree: PathBuf, terminal: TerminalId) -> Option<Vec<u8>> {
    let read = tokio::task::spawn_blocking(move || {
        context_files::dir_inside(&worktree, Path::new(LOG_DIR), 0o700)?;
        context_files::read_capped(&log_path(&worktree, terminal), log_max())
    })
    .await;
    match read {
        Ok(Ok(mut log)) => {
            log.extend_from_slice(&rule());
            Some(log)
        }
        Ok(Err(error)) if error.kind() == io::ErrorKind::NotFound => None,
        Ok(Err(error)) => {
            tracing::warn!(%error, %terminal, "couldn't read a terminal's saved scrollback");
            None
        }
        Err(error) => {
            tracing::warn!(%error, %terminal, "the scrollback read's task failed");
            None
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

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use ensemblr_core::terminal::TerminalId;

    use super::{LOG_DIR, log_path, read_log, write_private};

    #[tokio::test]
    async fn a_log_that_links_outside_the_worktree_is_not_read() {
        let worktree = tempfile::tempdir().unwrap();
        let secret = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(secret.path(), "secret").unwrap();
        let terminal = TerminalId::from_uuid(uuid::Uuid::now_v7());
        std::fs::create_dir_all(worktree.path().join(LOG_DIR)).unwrap();
        symlink(secret.path(), log_path(worktree.path(), terminal)).unwrap();

        assert_eq!(read_log(worktree.path().to_owned(), terminal).await, None);
    }

    #[tokio::test]
    async fn a_saved_log_reads_back_with_the_rule_after_it() {
        let worktree = tempfile::tempdir().unwrap();
        let terminal = TerminalId::from_uuid(uuid::Uuid::now_v7());
        write_private(worktree.path(), terminal, b"scrollback").unwrap();

        let log = read_log(worktree.path().to_owned(), terminal)
            .await
            .unwrap();

        assert!(log.starts_with(b"scrollback\x1b[2m"));
    }

    #[test]
    fn a_dot_context_that_links_outside_refuses_the_save() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), worktree.path().join(".context")).unwrap();

        assert!(
            write_private(
                worktree.path(),
                TerminalId::from_uuid(uuid::Uuid::now_v7()),
                b"x"
            )
            .is_err()
        );
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}
