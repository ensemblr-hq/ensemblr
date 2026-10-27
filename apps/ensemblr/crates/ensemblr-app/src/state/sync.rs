//! Phase 16's GPUI entities (Builder C's, from step 0): the sync feed
//! (`client.subscribe_sync`), which keeps `AppState`'s `model::sync`
//! overview current, and the sign-in and Collaborators sheets' state
//! (`account`, `collaborators`); [`ask`] runs one request for them and
//! the commands.

pub(crate) mod account;
pub(crate) mod collaborators;

use ensemblr_client::{Client, ClientError, FeedEvent, SyncOverview};
use gpui::{AnyWindowHandle, App, Context, Entity, SharedString, Subscription, Task, WeakEntity};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;
use tokio::sync::mpsc::UnboundedSender;

use crate::model::sync::SyncModel;
use crate::state::app::AppState;
use crate::strings::failures;

/// Follows the daemon's sync overview into `AppState`, from the moment the
/// app has a client; the client's feed reconnects by itself after that.
pub(crate) struct SyncFollow {
    app: WeakEntity<AppState>,
    follow: Option<Task<()>>,
    _app: Subscription,
}

impl SyncFollow {
    /// Follows `app`'s daemon.
    pub(crate) fn new(app: &Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let mut follow = Self {
            app: app.downgrade(),
            follow: None,
            _app: cx.observe(app, |this: &mut Self, app, cx| this.follow(&app, cx)),
        };
        follow.follow(app, cx);
        follow
    }

    fn follow(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        if self.follow.is_some() {
            return;
        }
        let shown = app.read(cx);
        let (Some(client), Some(io)) = (shown.client(), shown.io()) else {
            return;
        };
        let client = client.clone();
        let mut feed = io.forward(move |sender| follow_sync(client, sender));
        let app = self.app.clone();
        self.follow = Some(cx.spawn(async move |_, cx| {
            while let Some(overview) = feed.recv().await {
                let taken = app.update(cx, |app, cx| {
                    let next = SyncModel {
                        overview: Some(overview),
                    };
                    if *app.sync() != next {
                        *app.sync_mut() = next;
                        cx.notify();
                    }
                });
                if taken.is_err() {
                    return;
                }
            }
        }));
    }
}

/// Follows the overview until nobody listens; dropping the feed ends the
/// subscription at the daemon too.
async fn follow_sync(client: Client, sender: UnboundedSender<SyncOverview>) {
    tokio::select! {
        () = sender.closed() => {}
        () = pump(&client, &sender) => {}
    }
}

/// Hands on the overview at the start, then the whole of it again on each
/// change; signed out while the daemon is gone.
async fn pump(client: &Client, sender: &UnboundedSender<SyncOverview>) {
    let mut feed = match client.subscribe_sync().await {
        Ok(feed) => feed,
        Err(error) => {
            tracing::warn!(%error, "sync can't be followed");
            return;
        }
    };
    if sender.send(feed.overview().clone()).is_err() {
        return;
    }
    loop {
        let overview = match feed.next().await {
            Ok(FeedEvent::Changed(overview) | FeedEvent::Resubscribed(overview)) => overview,
            Ok(FeedEvent::Disconnected) => continue,
            Err(error) => {
                tracing::warn!(%error, "sync stopped being followed");
                return;
            }
        };
        if sender.send(overview).is_err() {
            return;
        }
    }
}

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
    let (client, io) = {
        let app = app.read(cx);
        match (app.client(), app.io()) {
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

/// Says `text` in `window`, as information or as a failure.
pub(crate) fn toast(window: AnyWindowHandle, text: SharedString, failed: bool, cx: &mut App) {
    let _closed = window.update(cx, |_, window, cx| {
        let note = if failed {
            Notification::error(text)
        } else {
            Notification::info(text)
        };
        window.push_notification(note, cx);
    });
}
