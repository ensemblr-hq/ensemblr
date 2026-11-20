//! Running one client request for a view or a command, and saying how it
//! failed.

use ensemblr_client::{Client, ClientError};
use gpui::{App, Entity, SharedString};

use crate::state::app::AppState;
use crate::strings::failures;

/// Runs `work` with `app`'s client on the I/O runtime, then `done` with
/// what it answered, back on the app's thread. `false`, and nothing runs,
/// while no daemon is connected.
pub(crate) fn ask<T, F>(
    app: &Entity<AppState>,
    work: impl FnOnce(Client) -> F,
    cx: &mut App,
    done: impl FnOnce(Result<T, ClientError>, &mut App) + 'static,
) -> bool
where
    T: Send + 'static,
    F: Future<Output = Result<T, ClientError>> + Send + 'static,
{
    ask_with(app, AppState::client, work, cx, done)
}

/// `ask` through the client `pick` chooses; `false`, and nothing runs, when
/// it picks none or no I/O runtime is up.
pub(crate) fn ask_with<T, F>(
    app: &Entity<AppState>,
    pick: impl FnOnce(&AppState) -> Option<&Client>,
    work: impl FnOnce(Client) -> F,
    cx: &mut App,
    done: impl FnOnce(Result<T, ClientError>, &mut App) + 'static,
) -> bool
where
    T: Send + 'static,
    F: Future<Output = Result<T, ClientError>> + Send + 'static,
{
    let (client, io) = {
        let app = app.read(cx);
        match (pick(app), app.io()) {
            (Some(client), Some(io)) => (client.clone(), io.clone()),
            _ => return false,
        }
    };
    let running = io.run(work(client));
    cx.spawn(async move |cx| {
        let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| done(outcome, cx));
    })
    .detach();
    true
}

/// What `error` says, for a sheet's line or a toast.
pub(crate) fn said(error: &ClientError) -> SharedString {
    failures::of(error).into()
}
