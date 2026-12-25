//! [`NetworkModel`]: the hosts a sandbox may reach below Home access, as
//! the daemon reads them from `sandbox.json`, for Settings' Network section
//! (ADR 0048). Each host added or removed is saved at once; until the
//! daemon answers, the pane shows what the user asked for. As for the
//! defaults, at most one save is on its way: changes made meanwhile
//! collapse into one that is sent when it answers.

use std::collections::HashMap;

use concierge_client::{ClientError, NetworkSettings};
use gpui::{App, Context, Entity, Subscription, Task};

use crate::model::network::{
    Entry, HostList, check, editable, request, unreached, with_host, without_host,
};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::words::tr_with;

/// The network settings and what became of the last change.
pub(crate) struct NetworkModel {
    app: Entity<AppState>,
    /// What the daemon read from the file, once it said.
    stored: Option<NetworkSettings>,
    /// What the user asked for, until the daemon answers.
    asked: Option<NetworkSettings>,
    /// What is typed in each list's field.
    drafts: HashMap<HostList, String>,
    /// Why the settings couldn't be read.
    load_failed: Option<String>,
    /// Why the daemon refused the last change.
    refusal: Option<String>,
    /// The connection the settings were read on.
    generation: u64,
    /// Successful saves, used to reject reads they overtook.
    saved_revision: u64,
    loading: Option<Task<()>>,
    saves: Saves,
    _subscriptions: Vec<Subscription>,
}

/// The changes on their way to the daemon.
#[derive(Default)]
struct Saves {
    /// Whether a save is on its way to the daemon.
    in_flight: bool,
    /// The save for the changes made while one was on its way.
    next: Option<NetworkSettings>,
    /// The tasks of the saves, until they are done.
    tasks: Vec<Task<()>>,
}

impl NetworkModel {
    /// Reads the settings now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, app, cx| {
            if app.read(cx).generation() != this.generation {
                this.load(cx);
            }
            cx.notify();
        })];
        let mut this = Self {
            app,
            stored: None,
            asked: None,
            drafts: HashMap::new(),
            load_failed: None,
            refusal: None,
            generation: 0,
            saved_revision: 0,
            loading: None,
            saves: Saves::default(),
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    /// Reads the settings from the daemon, which reads the file again.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        self.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app.io().run(async move { client.network_settings().await });
        let asked_at = self.saved_revision;
        self.loading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.loading = None;
                if this.saved_revision != asked_at {
                    cx.notify();
                    return;
                }
                match read {
                    Ok(settings) => {
                        this.stored = Some(settings);
                        this.load_failed = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read the network settings");
                        this.load_failed = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The settings the pane shows: what the user asked for while it is
    /// being saved, else what the daemon read.
    pub(crate) fn shown(&self) -> Option<&NetworkSettings> {
        self.asked.as_ref().or(self.stored.as_ref())
    }

    /// What is typed in `list`'s field.
    pub(crate) fn draft(&self, list: &HostList) -> &str {
        self.drafts.get(list).map_or("", String::as_str)
    }

    /// Takes in what the user typed in `list`'s field.
    pub(crate) fn set_draft(&mut self, list: HostList, text: String, cx: &mut Context<'_, Self>) {
        if self.draft(&list) != text {
            self.drafts.insert(list, text);
            cx.notify();
        }
    }

    /// What adding the text in `list`'s field would do.
    pub(crate) fn entry(&self, list: &HostList) -> Entry {
        self.shown()
            .map_or(Entry::Blank, |shown| check(shown, list, self.draft(list)))
    }

    /// Adds what is typed in `list`'s field and empties it, unless it can't
    /// be added. Whether it was.
    pub(crate) fn add_draft(&mut self, list: &HostList, cx: &mut Context<'_, Self>) -> bool {
        let Entry::Ready { host, .. } = self.entry(list) else {
            return false;
        };
        let added = self.add(list, &host, cx);
        if added {
            self.drafts.remove(list);
        }
        added
    }

    /// Adds `host` to `list`, unless it can't be added. Whether it was.
    pub(crate) fn add(&mut self, list: &HostList, host: &str, cx: &mut Context<'_, Self>) -> bool {
        let Some(shown) = self.shown() else {
            return false;
        };
        let Entry::Ready { host, .. } = check(shown, list, host) else {
            return false;
        };
        let to = with_host(shown, list, &host);
        self.change(to, cx)
    }

    /// Takes `host` out of `list`.
    pub(crate) fn remove(&mut self, list: &HostList, host: &str, cx: &mut Context<'_, Self>) {
        if let Some(shown) = self.shown() {
            let to = without_host(shown, list, host);
            self.change(to, cx);
        }
    }

    /// The hosts a Task's proxy refused that Folder access doesn't reach
    /// yet, for the pane to offer.
    pub(crate) fn suggestions(&self, cx: &App) -> Vec<String> {
        self.shown().map_or_else(Vec::new, |shown| {
            unreached(shown, self.app.read(cx).refused_hosts())
        })
    }

    /// Saves `to`, unless it changes nothing or the file can't be changed.
    /// Whether it went out or waits behind the save on its way.
    fn change(&mut self, to: NetworkSettings, cx: &mut Context<'_, Self>) -> bool {
        let Some(from) = self.shown() else {
            return false;
        };
        if to == *from || !editable(from) {
            return false;
        }
        if self.saves.in_flight {
            self.asked = Some(to.clone());
            self.saves.next = Some(to);
            cx.notify();
        } else {
            self.send(to, cx);
        }
        true
    }

    /// Sends what turns the stored settings into `to`. Only called with no
    /// save on its way.
    fn send(&mut self, to: NetworkSettings, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let (Some(client), Some(stored)) = (app.client().cloned(), self.stored.as_ref()) else {
            self.asked = None;
            self.refusal = Some(NOT_CONNECTED.to_string());
            cx.notify();
            return;
        };
        let (allow, servers) = request(stored, &to);
        self.saves.in_flight = true;
        self.refusal = None;
        self.asked = Some(to);
        let saved = app
            .io()
            .run(async move { client.set_network_settings(allow, servers).await });
        self.saves.tasks.retain(|task| !task.is_ready());
        self.saves.tasks.push(cx.spawn(async move |this, cx| {
            let Some(saved) = saved.await else {
                // The runtime stopped, as it does when the app quits.
                let _gone = this.update(cx, |this, cx| {
                    this.saves.in_flight = false;
                    this.saves.next = None;
                    this.asked = None;
                    cx.notify();
                });
                return;
            };
            let _gone = this.update(cx, |this, cx| this.saved(saved, cx));
        }));
        cx.notify();
    }

    /// Takes in the daemon's answer to the save on its way. What the file
    /// now says is taken in. Changes made meanwhile go next, and a refusal
    /// of this one is dropped; otherwise the wait ends and a refusal shows.
    fn saved(&mut self, saved: Result<NetworkSettings, ClientError>, cx: &mut Context<'_, Self>) {
        self.saves.in_flight = false;
        match &saved {
            Ok(settings) => {
                self.saved_revision += 1;
                self.stored = Some(settings.clone());
            }
            Err(error) => tracing::warn!(%error, "couldn't save the network settings"),
        }
        if let Some(next) = self.saves.next.take() {
            self.send(next, cx);
            return;
        }
        self.asked = None;
        if let Err(error) = saved {
            self.refusal = Some(tr_with(
                "settings-m-network-change-failed",
                &[("error", error.to_string().into())],
            ));
        }
        cx.notify();
    }

    /// Takes in settings read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(&mut self, settings: NetworkSettings, cx: &mut Context<'_, Self>) {
        self.stored = Some(settings);
        cx.notify();
    }

    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    pub(crate) fn load_failed(&self) -> Option<&str> {
        self.load_failed.as_deref()
    }

    /// Whether the latest change is on its way to the daemon.
    #[cfg(test)]
    pub(crate) const fn is_saving(&self) -> bool {
        self.asked.is_some()
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }
}

#[cfg(test)]
mod tests;
