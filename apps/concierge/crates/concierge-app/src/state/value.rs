//! A value the daemon keeps that a Settings pane changes: read when the pane
//! opens and on every new connection, shown as the user asked for it at once,
//! and saved one write at a time. The daemon answers requests concurrently, so
//! changes made while a write is on its way collapse into one that goes when
//! it answers, and the writes can't land in the wrong order.
//!
//! A pane holds a [`Value`] and implements [`Setting`] for its requests.

use std::future::Future;

use concierge_client::{Client, ClientError};
use gpui::{Context, Entity, Task};

use crate::state::app::{AppState, NOT_CONNECTED};

/// What a pane knows of its value: the daemon's last word, what the user
/// asked for since, and what went wrong.
pub(crate) struct Value<T> {
    app: Entity<AppState>,
    /// The connection the value was last read on.
    generation: u64,
    reading: Option<Task<()>>,
    /// What the daemon said it keeps.
    confirmed: Option<T>,
    /// What the user asked for, while it is being saved.
    wanted: Option<T>,
    /// `wanted` changed since the write on its way was built.
    queued: bool,
    /// Why the last read failed.
    load_failed: Option<String>,
    /// Why the last write failed, once nothing followed it.
    refusal: Option<String>,
}

impl<T> Value<T> {
    /// A value nothing is known of yet, read through `app`.
    pub(crate) const fn new(app: Entity<AppState>) -> Self {
        Self {
            app,
            generation: 0,
            reading: None,
            confirmed: None,
            wanted: None,
            queued: false,
            load_failed: None,
            refusal: None,
        }
    }

    /// Returns the app whose daemon keeps the value.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// Returns what the pane shows: what the user asked for while it is being
    /// saved, else what the daemon keeps.
    pub(crate) fn shown(&self) -> Option<&T> {
        self.wanted.as_ref().or(self.confirmed.as_ref())
    }

    /// Returns whether a change is on its way to the daemon.
    pub(crate) const fn is_saving(&self) -> bool {
        self.wanted.is_some()
    }

    /// Returns why the value couldn't be read.
    pub(crate) fn load_failed(&self) -> Option<&str> {
        self.load_failed.as_deref()
    }

    /// Returns why the last change didn't go through.
    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    /// Takes in `data` as the daemon's, as the snapshots do without one.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn seed(&mut self, data: T) {
        self.confirmed = Some(data);
    }
}

/// A pane's requests for the [`Value`] it holds. The provided methods read
/// and save it.
pub(crate) trait Setting: Sized + 'static {
    /// The value the pane changes.
    type Data: 'static;
    /// What the daemon answers a read or a write with.
    type Reply: Send + 'static;

    /// Returns the pane's value.
    fn value(&mut self) -> &mut Value<Self::Data>;

    /// Reads the value with `client`, failing as the request does.
    fn read(
        client: Client,
    ) -> impl Future<Output = Result<Self::Reply, ClientError>> + Send + 'static + use<Self>;

    /// Turns what the daemon keeps, `stored`, into `wanted` with `client`,
    /// failing as the request does.
    fn write(
        client: Client,
        stored: &Self::Data,
        wanted: &Self::Data,
    ) -> impl Future<Output = Result<Self::Reply, ClientError>> + Send + 'static + use<Self>;

    /// Takes in the rest of `reply`, which answers a write when `saved`, and
    /// returns the value in it.
    fn accept(&mut self, reply: Self::Reply, saved: bool, cx: &mut Context<'_, Self>)
    -> Self::Data;

    /// Takes in that a write failed with `error` and returns what to tell the
    /// user.
    fn refused(&mut self, error: &ClientError) -> String;

    /// Reads the value now and again on every new connection, and returns the
    /// pane's model, for its constructor.
    fn followed(mut self, cx: &mut Context<'_, Self>) -> Self {
        let app = self.value().app.clone();
        self.reload(cx);
        cx.observe(&app, |this, app, cx| {
            if app.read(cx).generation() != this.value().generation {
                this.reload(cx);
            }
            cx.notify();
        })
        .detach();
        self
    }

    /// Reads the value again, dropping a read still on its way. What shows
    /// stays until the answer is in.
    fn reload(&mut self, cx: &mut Context<'_, Self>) {
        let value = self.value();
        let app = value.app.read(cx);
        value.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app.io().run(Self::read(client));
        value.reading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                match read {
                    Ok(reply) => {
                        let data = this.accept(reply, false, cx);
                        let value = this.value();
                        value.confirmed = Some(data);
                        value.load_failed = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read a setting");
                        this.value().load_failed = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Shows `wanted` at once and saves it, after the write on its way if
    /// there is one.
    fn change_to(&mut self, wanted: Self::Data, cx: &mut Context<'_, Self>) {
        let value = self.value();
        value.refusal = None;
        let writing = value.wanted.replace(wanted).is_some();
        value.queued = writing;
        cx.notify();
        if writing {
            return;
        }
        let Some(mut write) = start_write(self, cx) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            loop {
                let answer = write.await;
                let next = this.update(cx, |this, cx| {
                    if take_answer(this, answer, cx) {
                        start_write(this, cx)
                    } else {
                        None
                    }
                });
                let Ok(Some(next)) = next else {
                    break;
                };
                write = next;
            }
        })
        .detach();
    }
}

/// Sends the write that takes the daemon's value to the one wanted. Without a
/// daemon there is none to send, and `setting` says so.
fn start_write<S: Setting>(
    setting: &mut S,
    cx: &mut Context<'_, S>,
) -> Option<impl Future<Output = Option<Result<S::Reply, ClientError>>> + use<S>> {
    let value = setting.value();
    value.queued = false;
    let app = value.app.read(cx);
    let (Some(client), Some(stored), Some(wanted)) =
        (app.client().cloned(), &value.confirmed, &value.wanted)
    else {
        value.wanted = None;
        value.refusal = Some(NOT_CONNECTED.to_string());
        cx.notify();
        return None;
    };
    Some(app.io().run(S::write(client, stored, wanted)))
}

/// Takes the daemon's `answer` to a write into `setting`: `None` when the
/// runtime stopped, as it does when the app quits. A change made meanwhile
/// makes the answer's refusal stale. Returns whether another write is due.
fn take_answer<S: Setting>(
    setting: &mut S,
    answer: Option<Result<S::Reply, ClientError>>,
    cx: &mut Context<'_, S>,
) -> bool {
    let refused = match answer {
        Some(Ok(reply)) => {
            // A read sent before this write would bring the old value back.
            setting.value().reading = None;
            let data = setting.accept(reply, true, cx);
            let value = setting.value();
            value.confirmed = Some(data);
            value.load_failed = None;
            None
        }
        Some(Err(error)) => {
            tracing::warn!(%error, "couldn't save a setting");
            Some(setting.refused(&error))
        }
        None => {
            setting.value().queued = false;
            None
        }
    };
    let value = setting.value();
    if value.queued {
        return true;
    }
    value.wanted = None;
    value.refusal = refused;
    cx.notify();
    false
}
