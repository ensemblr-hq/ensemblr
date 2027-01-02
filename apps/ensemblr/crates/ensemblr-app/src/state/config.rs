//! `config.json` in the app (phase 15, Builder C): [`ConfigModel`]
//! subscribes once the app is connected and keeps the snapshot warm, so
//! opening Settings asks the daemon nothing. A change shows at once: it
//! waits in the model, keyed by its setting, until `config_changed` confirms
//! it, or its failure reverts it and says why under its row.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use ensemblr_client::settings::{ConfigSnapshot, Followed, RootChanged};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::EnvironmentId;
use ensemblr_core::catalogue::Catalogue;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::root::RootVerdict;
use gpui::{Context, Entity, Subscription, Task};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::model::Connection;
use crate::model::chat::Preferences;
use crate::model::settings::rows::Pending;
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::state::retry::{RETRY_FIRST, retried};
use crate::strings::failures;

/// How long a change waits before its row shows a spinner (the design
/// language, §2.10).
const SPINNER_AFTER: Duration = Duration::from_millis(300);

/// What the subscription's pump hands the model.
#[derive(Debug)]
enum Feed {
    /// The config as it is now.
    Snapshot(Box<ConfigSnapshot>),
    /// The connection dropped; the subscription comes back by itself.
    Disconnected,
    /// The subscription ended for good.
    Failed(ClientError),
}

/// One change on its way.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    /// The value it sets; `None` removes the key.
    value: Option<Value>,
    /// Which change this is, so an older answer can't settle a newer one.
    seq: u64,
    /// The revision the daemon wrote it at, once it answered.
    revision: Option<u64>,
    /// It has waited long enough to show a spinner.
    slow: bool,
}

/// The config as the daemon last said, and the changes on their way.
pub(crate) struct ConfigModel {
    app: Entity<AppState>,
    io: Option<Io>,
    /// The Environment whose config this is, when it isn't this computer's.
    env: Option<EnvironmentId>,
    /// The Environment's client, once connected.
    client: Option<Client>,
    snapshot: Option<Box<ConfigSnapshot>>,
    /// The subscription is up.
    live: bool,
    changes: BTreeMap<SettingId, Change>,
    /// What went wrong with a setting's last change, until the next.
    problems: BTreeMap<SettingId, String>,
    seq: u64,
    follow: Option<Task<()>>,
    /// `FinishOnboarding` went out, for the wizard's tests.
    finished: u32,
    /// The models the Harnesses offer, once Models asked.
    catalogue: Option<Catalogue>,
    /// The catalogue on its way, if it was asked for.
    listing: Option<Task<()>>,
    /// The app's `models_revision` the catalogue was last asked for at.
    models_revision: u64,
    /// The daemon's version a snapshot gives in place of asking a daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    said_version: Option<String>,
    /// Another Environment's daemon refused to be followed on the client
    /// the model holds.
    refused: bool,
    _app: Subscription,
}

impl std::fmt::Debug for ConfigModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigModel")
            .field("revision", &self.revision())
            .field("live", &self.live)
            .field("changes", &self.changes.len())
            .finish_non_exhaustive()
    }
}

impl ConfigModel {
    /// Follows the config through `app`'s client on `io`; with no `io`, it
    /// follows nothing and shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        Self::of(app, io, None, cx)
    }

    /// Follows another Environment's config, `env`, once it is connected,
    /// for Settings to edit; it hands nothing to the app, which reads its
    /// own Environment's.
    pub(crate) fn elsewhere(
        app: Entity<AppState>,
        io: Option<Io>,
        env: EnvironmentId,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self::of(app, io, Some(env), cx)
    }

    /// The config of the Environment `env`, or the app's own when `None`,
    /// read over `io` in `cx`, following `app` until it is connected.
    /// Returns the model.
    fn of(
        app: Entity<AppState>,
        io: Option<Io>,
        env: Option<EnvironmentId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let observe = cx.observe(&app, |this, _, cx| {
            this.follow_when_connected(cx);
            this.follow_models(cx);
        });
        let mut model = Self {
            app,
            io,
            env,
            client: None,
            snapshot: None,
            live: false,
            changes: BTreeMap::new(),
            problems: BTreeMap::new(),
            seq: 0,
            follow: None,
            finished: 0,
            catalogue: None,
            listing: None,
            models_revision: 0,
            #[cfg(any(test, feature = "ui-snapshots"))]
            said_version: None,
            refused: false,
            _app: observe,
        };
        model.follow_when_connected(cx);
        model
    }

    /// The I/O runtime, when the app follows a daemon.
    pub(crate) const fn io(&self) -> Option<&Io> {
        self.io.as_ref()
    }

    /// The config is another Environment's, not this computer's.
    pub(crate) const fn is_elsewhere(&self) -> bool {
        self.env.is_some()
    }

    /// Another Environment's daemon refused to be followed, until its next
    /// connection.
    pub(crate) const fn refused(&self) -> bool {
        self.refused
    }

    /// The other Environment whose config this is; `None` for this
    /// computer's.
    pub(crate) const fn env(&self) -> Option<EnvironmentId> {
        self.env
    }

    /// The config as the daemon last said, once it has.
    pub(crate) fn snapshot(&self) -> Option<&ConfigSnapshot> {
        self.snapshot.as_deref()
    }

    /// The snapshot's revision.
    pub(crate) fn revision(&self) -> Option<u64> {
        self.snapshot.as_ref().map(|snapshot| snapshot.revision)
    }

    /// Changes can be sent: the subscription is up, or (offline, for
    /// fixtures) a snapshot was given.
    pub(crate) fn connected(&self) -> bool {
        self.snapshot.is_some() && (self.live || self.io.is_none())
    }

    /// `id`'s change on its way, if one is.
    pub(crate) fn pending(&self, id: SettingId) -> Option<Pending> {
        self.changes.get(&id).map(|change| Pending {
            value: change.value.clone(),
            slow: change.slow,
        })
    }

    /// What went wrong with `id`'s last change.
    pub(crate) fn problem(&self, id: SettingId) -> Option<&str> {
        self.problems.get(&id).map(String::as_str)
    }

    /// How many times the wizard was marked done.
    #[cfg(test)]
    pub(crate) const fn finished(&self) -> u32 {
        self.finished
    }

    /// Takes `snapshot` as the daemon's: fixtures feed it here, the pump
    /// does too.
    pub(crate) fn receive(&mut self, snapshot: ConfigSnapshot, cx: &mut Context<'_, Self>) {
        let revision = snapshot.revision;
        self.snapshot = Some(Box::new(snapshot));
        // A change the daemon wrote at this revision or before is in it now.
        self.changes
            .retain(|_, change| change.revision.is_none_or(|at| at > revision));
        self.hand_on(cx);
        cx.notify();
    }

    /// Hands what the rest of the app reads to `AppState`: the chat tabs'
    /// preferences (phase 8).
    fn hand_on(&self, cx: &mut Context<'_, Self>) {
        if self.env.is_some() {
            return;
        }
        let Some(snapshot) = self.snapshot.as_deref() else {
            return;
        };
        let value = |id: SettingId| {
            snapshot
                .values
                .iter()
                .find(|resolved| resolved.id == id)
                .map(|resolved| &resolved.value)
        };
        let preferences = Preferences::from_config(value);
        self.app
            .update(cx, |app, cx| app.take_config(preferences, cx));
    }

    /// Sets `id` to `value` (`None` removes it, so its default fills in):
    /// shown at once, sent to the daemon's one writer, reverted with the
    /// reason under its row if refused.
    pub(crate) fn set(&mut self, id: SettingId, value: Option<Value>, cx: &mut Context<'_, Self>) {
        self.seq += 1;
        let seq = self.seq;
        self.problems.remove(&id);
        self.changes.insert(
            id,
            Change {
                value: value.clone(),
                seq,
                revision: None,
                slow: false,
            },
        );
        cx.notify();
        let Some(sent) = self.send(move |client| async move {
            client.patch_config(vec![ConfigChange { id, value }]).await
        }) else {
            // Offline: a fixture keeps the change as it is.
            return;
        };
        cx.spawn(async move |this, cx| {
            let answer = sent.await;
            let _gone = this.update(cx, |model, cx| model.answered(id, seq, answer, cx));
        })
        .detach();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SPINNER_AFTER).await;
            let _gone = this.update(cx, |model, cx| {
                if let Some(change) = model.changes.get_mut(&id)
                    && change.seq == seq
                {
                    change.slow = true;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// `id`'s value as shown: the change on its way, else the daemon's;
    /// `None` before either, or for a change that removes it.
    pub(crate) fn value(&self, id: SettingId) -> Option<Value> {
        match self.changes.get(&id) {
            Some(change) => change.value.clone(),
            None => self.snapshot().and_then(|snapshot| {
                snapshot
                    .values
                    .iter()
                    .find(|resolved| resolved.id == id)
                    .map(|resolved| resolved.value.clone())
            }),
        }
    }

    /// `id`'s list of strings as shown: the change on its way, else the
    /// daemon's; empty before either.
    pub(crate) fn strings(&self, id: SettingId) -> Vec<String> {
        self.value(id)
            .as_ref()
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The models the Harnesses offer, once loaded.
    pub(crate) const fn catalogue(&self) -> Option<&Catalogue> {
        self.catalogue.as_ref()
    }

    /// Has [`Self::daemon_version`] answer `version`, for a snapshot, which
    /// has no daemon to ask.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_daemon_version(&mut self, version: &str) {
        self.said_version = Some(version.to_owned());
    }

    /// Takes `catalogue` as the daemon's: fixtures feed it here.
    pub(crate) fn set_catalogue(&mut self, catalogue: Catalogue, cx: &mut Context<'_, Self>) {
        self.catalogue = Some(catalogue);
        cx.notify();
    }

    /// Asks for the catalogue once, for Models' pickers and list.
    pub(crate) fn load_catalogue(&mut self, cx: &mut Context<'_, Self>) {
        if self.catalogue.is_none() && self.listing.is_none() {
            self.ask_catalogue(cx);
        }
    }

    /// Asks for the catalogue again through `cx` when someone asked for it
    /// once and a daemon said since that it may have changed. The one it has
    /// stays until the answer.
    fn follow_models(&mut self, cx: &mut Context<'_, Self>) {
        let wanted = self.catalogue.is_some() || self.listing.is_some();
        if wanted && self.app.read(cx).models_revision() != self.models_revision {
            self.ask_catalogue(cx);
        }
    }

    /// Asks the daemon for the catalogue, in place of an answer still on its
    /// way, and takes the answer in through `cx`.
    fn ask_catalogue(&mut self, cx: &mut Context<'_, Self>) {
        self.models_revision = self.app.read(cx).models_revision();
        let Some(sent) = self.send(|client| async move { client.list_models().await }) else {
            return;
        };
        self.listing = Some(cx.spawn(async move |this, cx| {
            let answer = sent.await;
            let _gone = this.update(cx, |model, cx| {
                model.listing = None;
                match answer {
                    Ok(catalogue) => model.set_catalogue(catalogue, cx),
                    Err(error) => tracing::warn!(%error, "couldn't list the models"),
                }
            });
        }));
    }

    /// Marks the wizard done: the daemon writes `completedAt` with its own
    /// clock.
    pub(crate) fn finish_onboarding(&mut self, cx: &mut Context<'_, Self>) {
        self.finished += 1;
        let Some(sent) = self.send(|client| async move { client.finish_onboarding().await }) else {
            return;
        };
        cx.spawn(async move |_, _| {
            if let Err(error) = sent.await {
                tracing::warn!(%error, "couldn't mark the wizard done");
            }
        })
        .detach();
    }

    /// Whether `path` can be the root.
    pub(crate) fn check_root(
        &self,
        path: PathBuf,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<RootVerdict, String>> {
        self.ask(
            move |client| async move { client.check_root(path).await },
            cx,
        )
    }

    /// Makes `path` the root.
    pub(crate) fn set_root(
        &self,
        path: PathBuf,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<RootChanged, String>> {
        self.ask(move |client| async move { client.set_root(path).await }, cx)
    }

    /// The daemon's version, for Diagnostics.
    pub(crate) fn daemon_version(
        &self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<String, String>> {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(version) = &self.said_version {
            return Task::ready(Ok(version.clone()));
        }
        self.ask(|client| async move { client.daemon_version().await }, cx)
    }

    /// Compacts the store: its size before and after, in bytes.
    pub(crate) fn compact_store(
        &self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<(u64, u64), String>> {
        self.ask(|client| async move { client.compact_store().await }, cx)
    }

    /// Sends `work` on the client, answering what it says or, in words, why
    /// it failed.
    fn ask<T, F, W>(&self, work: W, cx: &mut Context<'_, Self>) -> Task<Result<T, String>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
        W: FnOnce(Client) -> F + 'static,
    {
        let Some(sent) = self.send(work) else {
            return Task::ready(Err(failures::of(&ClientError::Disconnected)));
        };
        cx.spawn(async move |_, _| sent.await.map_err(|error| failures::of(&error)))
    }

    /// `work`'s answer, on the I/O runtime; `None` with no client.
    fn send<T, F, W>(
        &self,
        work: W,
    ) -> Option<impl Future<Output = Result<T, ClientError>> + use<T, F, W>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
        W: FnOnce(Client) -> F + 'static,
    {
        let io = self.io.as_ref()?;
        let client = self.client.clone()?;
        let running = io.run(work(client));
        Some(async move { running.await.unwrap_or(Err(ClientError::Disconnected)) })
    }

    /// Settles `id`'s change on its way with `answer`, as the daemon would, for
    /// the tests that have none. `cx` is the model's.
    #[cfg(test)]
    pub(crate) fn answer_change(
        &mut self,
        id: SettingId,
        answer: Result<u64, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(seq) = self.changes.get(&id).map(|change| change.seq) {
            self.answered(id, seq, answer, cx);
        }
    }

    /// The daemon answered change `seq` of `id`.
    fn answered(
        &mut self,
        id: SettingId,
        seq: u64,
        answer: Result<u64, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        let now = self.revision();
        let Some(change) = self.changes.get_mut(&id) else {
            return;
        };
        if change.seq != seq {
            return;
        }
        match answer {
            Ok(revision) => {
                if now.is_some_and(|now| now >= revision) {
                    self.changes.remove(&id);
                } else {
                    change.revision = Some(revision);
                }
            }
            Err(error) => {
                tracing::debug!(%error, setting = id.key(), "the change was refused");
                self.changes.remove(&id);
                self.problems.insert(id, failures::of(&error));
            }
        }
        cx.notify();
    }

    /// Subscribes once the app has a client.
    fn follow_when_connected(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let client = match self.env {
            Some(env) => app.client_for(env).cloned(),
            None if app.connection() == Connection::Ready => app.client().cloned(),
            None => None,
        };
        let Some(client) = client else {
            return;
        };
        // The app notifies at every streamed line: the client it followed
        // already, or another Environment's that refused, is left alone; a
        // client made again for a redial is followed afresh.
        let same = self
            .client
            .as_ref()
            .is_some_and(|known| known.same(&client));
        if same && (self.follow.is_some() || self.refused) {
            return;
        }
        if !same {
            self.follow = None;
            self.live = false;
            self.refused = false;
        }
        self.client = Some(client.clone());
        let Some(io) = &self.io else {
            return;
        };
        let mut feed = io.forward(move |sender| pump(client, sender));
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(feed) = feed.recv().await {
                if this.update(cx, |model, cx| model.fed(feed, cx)).is_err() {
                    return;
                }
            }
        }));
    }

    fn fed(&mut self, feed: Feed, cx: &mut Context<'_, Self>) {
        match feed {
            Feed::Snapshot(snapshot) => {
                self.live = true;
                self.receive(*snapshot, cx);
            }
            Feed::Disconnected => {
                self.live = false;
                cx.notify();
            }
            Feed::Failed(error) => {
                tracing::warn!(%error, "stopped following config.json");
                self.live = false;
                self.follow = None;
                // This computer's is asked again at the app's next change, as
                // before; so is another Environment's after a dropped link.
                // A refusal from another Environment waits for a new client,
                // so it isn't asked again at every streamed line.
                self.refused = self.env.is_some() && !error.is_transient();
                cx.notify();
            }
        }
    }
}

/// Follows the config through `client` and hands each snapshot, dropped link
/// and final failure to the model through `sender`. Returns when a failure
/// waiting won't fix ends it or nobody listens; a first subscription lost to
/// a dropped connection is asked for again.
async fn pump(client: Client, sender: UnboundedSender<Feed>) {
    let opened = retried(
        || client.subscribe_config(),
        RETRY_FIRST,
        |error, _| tracing::debug!(%error, "config.json is asked for again"),
    )
    .await;
    let mut subscription = match opened {
        Ok(subscription) => subscription,
        Err(error) => {
            let _gone = sender.send(Feed::Failed(error));
            return;
        }
    };
    if sender
        .send(Feed::Snapshot(subscription.start().clone()))
        .is_err()
    {
        return;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(Followed::Changed(snapshot) | Followed::Resubscribed(snapshot)) => {
                Feed::Snapshot(snapshot)
            }
            Ok(Followed::Disconnected) => Feed::Disconnected,
            Err(error) => {
                let _gone = sender.send(Feed::Failed(error));
                return;
            }
        };
        if sender.send(feed).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    /// Checks that config receives its snapshot after its first subscription drops.
    #[test]
    fn the_config_is_followed_when_its_first_subscription_is_dropped() {
        let snapshot = serde_json::to_value(snapshot(None)).expect("a snapshot serializes");
        let first = first_after_a_drop(
            json!({"ok": {"type": "config_subscribed", "snapshot": snapshot}}),
            super::pump,
        );
        assert!(matches!(first, Some(super::Feed::Snapshot(_))));
    }

    use ensemblr_client::settings::ConfigSnapshot;
    use ensemblr_core::EnvironmentId;
    use ensemblr_core::config::resolve::{Resolved, Source};
    use ensemblr_core::config::spec::SettingId;
    use gpui::{AppContext as _, TestAppContext};
    use serde_json::json;

    use super::ConfigModel;
    use crate::model::chat::SendKey;
    use crate::model::onboarding::testing::snapshot;
    use crate::state::app::AppState;
    use crate::state::fake_daemon::retry::first_after_a_drop;

    /// A config whose send shortcut is ⌘↩.
    fn mod_enter() -> ConfigSnapshot {
        let mut snapshot = snapshot(None);
        snapshot.values.push(Resolved {
            id: SettingId::SendShortcut,
            value: json!("mod+enter"),
            source: Source::Config,
            locked: false,
        });
        snapshot
    }

    #[gpui::test]
    fn this_computers_config_sets_the_composers_preferences(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let own = cx.new(|cx| ConfigModel::new(app.clone(), None, cx));

        own.update(cx, |config, cx| config.receive(mod_enter(), cx));

        app.read_with(cx, |app, _| {
            assert_eq!(app.chat().preferences.send_with, SendKey::ModEnter);
        });
    }

    #[gpui::test]
    fn another_environments_config_leaves_the_composer_as_it_was(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let env = EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
        let other = cx.new(|cx| ConfigModel::elsewhere(app.clone(), None, env, cx));

        other.update(cx, |config, cx| config.receive(mod_enter(), cx));

        app.read_with(cx, |app, _| {
            assert_eq!(app.chat().preferences.send_with, SendKey::Enter);
        });
        other.read_with(cx, |config, _| {
            assert!(config.is_elsewhere());
            assert_eq!(config.env(), Some(env));
        });
    }
}
