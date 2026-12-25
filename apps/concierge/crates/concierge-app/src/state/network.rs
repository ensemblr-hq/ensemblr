//! [`NetworkModel`]: the hosts a sandbox may reach below Home access, as
//! the daemon reads them from `sandbox.json`, for Settings' Network section
//! (ADR 0048). Each host added or removed is saved at once; until the
//! daemon answers, the pane shows what the user asked for (see
//! [`crate::state::value`]).

use std::collections::HashMap;
use std::future::Future;

use concierge_client::{Client, ClientError, NetworkSettings};
use gpui::{App, Context, Entity};

use crate::model::network::{
    Entry, HostList, check, editable, request, unreached, with_host, without_host,
};
use crate::state::app::AppState;
use crate::state::value::{Setting, Value};
use crate::words::tr_with;

/// The network settings and what became of the last change.
pub(crate) struct NetworkModel {
    /// What the daemon read from the file.
    value: Value<NetworkSettings>,
    /// What is typed in each list's field.
    drafts: HashMap<HostList, String>,
}

impl NetworkModel {
    /// Reads the settings now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            value: Value::new(app),
            drafts: HashMap::new(),
        };
        this.follow(cx);
        this
    }

    /// The settings the pane shows: what the user asked for while it is
    /// being saved, else what the daemon read.
    pub(crate) fn shown(&self) -> Option<&NetworkSettings> {
        self.value.shown()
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
            unreached(shown, self.value.app().read(cx).refused_hosts())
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
        self.change_to(to, cx);
        true
    }

    /// Takes in settings read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(&mut self, settings: NetworkSettings, cx: &mut Context<'_, Self>) {
        self.value.seed(settings);
        cx.notify();
    }

    pub(crate) fn refusal(&self) -> Option<&str> {
        self.value.refusal()
    }

    pub(crate) fn load_failed(&self) -> Option<&str> {
        self.value.load_failed()
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        self.value.app()
    }
}

impl Setting for NetworkModel {
    type Data = NetworkSettings;
    type Reply = NetworkSettings;

    fn value(&mut self) -> &mut Value<NetworkSettings> {
        &mut self.value
    }

    /// Reads the settings, for which the daemon reads the file again.
    async fn read(client: Client) -> Result<NetworkSettings, ClientError> {
        client.network_settings().await
    }

    fn write(
        client: Client,
        stored: &NetworkSettings,
        wanted: &NetworkSettings,
    ) -> impl Future<Output = Result<NetworkSettings, ClientError>> + Send + 'static + use<> {
        let (allow, servers) = request(stored, wanted);
        async move { client.set_network_settings(allow, servers).await }
    }

    fn accept(
        &mut self,
        reply: NetworkSettings,
        _saved: bool,
        _cx: &mut Context<'_, Self>,
    ) -> NetworkSettings {
        reply
    }

    fn refused(&mut self, error: &ClientError) -> String {
        tr_with(
            "settings-m-network-change-failed",
            &[("error", error.to_string().into())],
        )
    }
}

#[cfg(test)]
mod tests;
