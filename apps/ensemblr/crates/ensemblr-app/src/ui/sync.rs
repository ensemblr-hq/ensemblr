//! Phase 16's views (Builder C's, from step 0): the lease badge on a
//! sidebar row and a Board card, the Workspace header's lease pill and
//! Move here, the composer's banner while the lease is elsewhere, the
//! Orphaned-ref notice, the Collaborators sheet, the Account sheet, and
//! the sync status in the sidebar footer. Each enters the views other
//! phases own through one call there, which C adds beside its view.
//!
//! - `lease`: the row's and card's line, the header's pill, the composer's
//!   banner and the Orphaned-ref notice;
//! - `status`: the sidebar footer's sync status and its popover;
//! - `account`: the Account sheet (signing in, the Recovery key, the
//!   Machines, signing out);
//! - `collaborators`: the Collaborators sheet;
//! - `dialogs`: the Orphaned refs, Projects from other Machines, and the
//!   sign-out confirmation.

mod account;
mod collaborators;
mod dialogs;
mod lease;
mod status;
#[cfg(test)]
mod tests;

use ensemblr_client::WorkspaceSyncView;
use ensemblr_core::WorkspaceId;
use gpui::{App, Entity, SharedString, Window};

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::account::show_account;
pub(crate) use self::account::{nav_row, open_account};
pub(crate) use self::collaborators::open_collaborators;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::collaborators::show_collaborators;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::dialogs::show_orphaned;
pub(crate) use self::lease::{BannerView, banner, second_line, status_line, title_band};
pub(crate) use self::status::footer;
use crate::command::sync::SyncCommand;
use crate::state::app::AppState;
use crate::state::sync::{ask, said, toast};
use crate::strings::sync as words;

/// A Sync dialog's closing button: a dismissal, so the small bordered one
/// the dialogs' Cancel is, never the primary a commit takes.
fn dismiss(id: &'static str, label: &'static str) -> gpui_component::button::Button {
    use ensemblr_ui::parts::Dense as _;
    use gpui_component::WindowExt as _;
    gpui_component::button::Button::new(id)
        .outline()
        .dense()
        .label(label)
        .on_click(|_, window, cx| window.close_dialog(cx))
}

/// Runs `id`.
pub(crate) fn run(id: SyncCommand, app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let target = app.read(cx).target();
    match id {
        SyncCommand::MoveHere | SyncCommand::StopAndMoveHere => {
            if let Some(workspace) = target {
                move_here(
                    app,
                    workspace,
                    id == SyncCommand::StopAndMoveHere,
                    window,
                    cx,
                );
            }
        }
        SyncCommand::KeepItThere => {
            if let Some(workspace) = target {
                keep_it_there(app, workspace, window, cx);
            }
        }
        SyncCommand::InviteCollaborator => {
            if let Some(workspace) = target {
                open_collaborators(app, workspace, window, cx);
            }
        }
        SyncCommand::ShowOrphaned => {
            if let Some(workspace) = target {
                dialogs::open_orphaned(app, workspace, window, cx);
            }
        }
        SyncCommand::MapOrCloneProject => dialogs::open_projects(app, window, cx),
        SyncCommand::SignIn => open_account(app, window, cx),
        SyncCommand::SignOut => dialogs::confirm_sign_out(app, false, window, cx),
        SyncCommand::SyncNow => sync_now(app, window, cx),
    }
}

/// Asks for `workspace`'s lease; the holder stops its work first with
/// `stop`.
pub(crate) fn move_here(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    stop: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    let shown = app.clone();
    workspace_request(
        app,
        move |client| async move { client.move_here(workspace, stop).await },
        cx,
        move |outcome, cx| match outcome {
            Ok(view) => {
                if matches!(view.lease, ensemblr_client::LeaseView::Asking { .. }) {
                    toast(handle, words::ASKED.into(), false, cx);
                }
                crate::state::sync::collaborators::put(&shown, view, cx);
            }
            Err(error) => toast(handle, error, true, cx),
        },
    );
}

/// Stops asking for `workspace`'s lease.
pub(crate) fn keep_it_there(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    let shown = app.clone();
    workspace_request(
        app,
        move |client| async move { client.keep_it_there(workspace).await },
        cx,
        move |outcome, cx| match outcome {
            Ok(view) => crate::state::sync::collaborators::put(&shown, view, cx),
            Err(error) => toast(handle, error, true, cx),
        },
    );
}

/// Runs a request that answers a Workspace's view; the failure in words.
fn workspace_request<F>(
    app: &Entity<AppState>,
    work: impl FnOnce(ensemblr_client::Client) -> F,
    cx: &mut App,
    done: impl FnOnce(Result<WorkspaceSyncView, SharedString>, &mut App) + 'static,
) where
    F: Future<Output = Result<WorkspaceSyncView, ensemblr_client::ClientError>> + Send + 'static,
{
    let done = std::rc::Rc::new(std::cell::RefCell::new(Some(done)));
    let answered = std::rc::Rc::clone(&done);
    let asked = ask(app, work, cx, move |outcome, cx| {
        if let Some(done) = answered.borrow_mut().take() {
            done(outcome.map_err(|error| said(&error)), cx);
        }
    });
    if !asked && let Some(done) = done.borrow_mut().take() {
        // No daemon: say so where the answer would have shown.
        done(Err(said(&ensemblr_client::ClientError::Disconnected)), cx);
    }
}

/// Runs a round now, and says how it went.
fn sync_now(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    let shown = app.clone();
    let asked = ask(
        app,
        |client| async move { client.sync_overview(true).await },
        cx,
        move |outcome, cx| match outcome {
            Ok(overview) => {
                shown.update(cx, |app, cx| {
                    app.sync_mut().overview = Some(overview);
                    cx.notify();
                });
                toast(handle, words::SYNCED.into(), false, cx);
            }
            Err(error) => toast(handle, said(&error), true, cx),
        },
    );
    if !asked {
        toast(
            handle,
            said(&ensemblr_client::ClientError::Disconnected),
            true,
            cx,
        );
    }
}
