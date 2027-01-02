//! The open tab's parts: its timeline and composer, made when it opens,
//! a draft tab's timeline of echoes from the moment Send is pressed, a
//! composer given or taken away as its Session's depth changes, and a
//! message given back to the composer that holds the tab now.

use ensemblr_core::SessionId;
use gpui::{AppContext as _, Context, Entity, Subscription};

use super::{Open, TabsEvent, TabsModel};
use crate::model::chat::TabKey;
use crate::model::chat::sub_agent::shows_composer;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::{SessionTimeline, Settled};
use crate::state::config::ConfigModel;
use crate::state::prefs::Prefs;

impl TabsModel {
    /// Gives the open tab a composer once its Session takes messages (a
    /// sub-agent promoted), and takes it away while it doesn't.
    pub(super) fn follow_depth(&mut self, cx: &mut Context<'_, Self>) {
        let Some(open) = self.open.as_ref() else {
            return;
        };
        let (key, timeline, has) = (open.key, open.timeline.clone(), open.composer.is_some());
        let wanted = shows_composer(key, self.app.read(cx).store());
        if !wanted {
            self.follow_catalogue(cx);
        }
        if wanted == has {
            return;
        }
        let composer = wanted.then(|| self.new_composer(key, timeline, cx));
        if let Some(open) = self.open.as_mut() {
            open.composer = composer;
        }
        cx.notify();
    }

    /// Asks for the models' catalogue, once, and draws again when it
    /// arrives: a sub-agent's strip names its model from it.
    fn follow_catalogue(&mut self, cx: &mut Context<'_, Self>) {
        if self.catalogue.is_some() {
            return;
        }
        let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) else {
            return;
        };
        self.catalogue = Some(cx.observe(&config, |_, _, cx| cx.notify()));
        config.update(cx, ConfigModel::load_catalogue);
    }

    /// A composer for `key`'s tab, with `timeline`.
    pub(super) fn new_composer(
        &self,
        key: TabKey,
        timeline: Option<Entity<SessionTimeline>>,
        cx: &mut Context<'_, Self>,
    ) -> Entity<ComposerState> {
        let (app, workspace) = (self.app.clone(), self.workspace);
        cx.new(|cx| ComposerState::new(app, workspace, key, timeline, cx))
    }

    /// Hands the open tab's composer a message refused, or an attachment that
    /// failed to store, while another composer held it. A sub-agent's tab
    /// keeps them until it has a composer.
    pub(super) fn take_back(&self, cx: &mut Context<'_, Self>) {
        let Some(open) = self.open.as_ref().filter(|_| !self.suspended) else {
            return;
        };
        let Some(composer) = open.composer.clone() else {
            return;
        };
        let key = open.key;
        let (given, unstored) = self.app.update(cx, |app, _| {
            let chat = app.chat_mut();
            (chat.given_back.remove(&key), chat.unstored.remove(&key))
        });
        if let Some((message, why)) = given {
            composer.update(cx, |composer, cx| composer.take_back(message, why, cx));
        }
        if let Some((message, why)) = unstored {
            composer.update(cx, |composer, cx| {
                composer.restore_unstored(message, why, cx);
            });
        }
    }

    /// Opens `key`'s timeline and composer, dropping the open tab's.
    pub(super) fn open_tab(&mut self, key: TabKey, cx: &mut Context<'_, Self>) {
        self.close_activity(cx);
        let timeline = match key {
            TabKey::Session(session) => self.new_timeline(session, cx),
            TabKey::Draft(_) => None,
        };
        let composer = shows_composer(key, self.app.read(cx).store())
            .then(|| self.new_composer(key, timeline.clone(), cx));
        if composer.is_none() {
            self.follow_catalogue(cx);
        }
        let recorded = timeline
            .as_ref()
            .map(|timeline| self.follow_echoes(timeline, cx));
        let activity = timeline
            .as_ref()
            .map(|timeline| self.follow_activity(timeline, cx));
        self.open = Some(Open {
            key,
            timeline,
            composer,
            _recorded: recorded,
            _activity: activity,
        });
        self.show_echoes(cx);
        self.clear_unread(cx);
        cx.notify();
    }

    /// Moves the open transcript to its Environment's client once that one
    /// is made anew: the old one may still answer, over a route left behind.
    /// `cx` is the tabs'.
    pub(super) fn follow_client(&mut self, cx: &mut Context<'_, Self>) {
        if self.suspended || !matches!(self.active(), Some(TabKey::Session(_))) {
            return;
        }
        let app = self.app.read(cx);
        let Some((client, io)) = app
            .client_of_workspace(self.workspace)
            .cloned()
            .zip(app.io().cloned())
        else {
            return;
        };
        let replaced = |timeline: &&Entity<SessionTimeline>| {
            let held = timeline.read(cx).client.as_ref();
            held.is_some_and(|held| !held.same(&client))
        };
        let Some(timeline) = self.timeline().filter(replaced).cloned() else {
            return;
        };
        timeline.update(cx, |timeline, cx| {
            timeline.suspend(cx);
            timeline.resume(client, &io, cx);
        });
    }

    /// Hands the open tab's timeline its prompts sent and not yet
    /// recorded; a draft tab with one gets a timeline of its own to show
    /// it, the moment Send is pressed. A draft whose prompt was taken back to
    /// edit loses that timeline and shows its heading again. `cx` makes the
    /// timeline and reads the app.
    pub(super) fn show_echoes(&mut self, cx: &mut Context<'_, Self>) {
        let Some((key, shown)) = self
            .open
            .as_ref()
            .filter(|_| !self.suspended)
            .map(|open| (open.key, open.timeline.clone()))
        else {
            return;
        };
        let echoes = self.app.read(cx).chat().echoes_of(key).to_vec();
        let timeline = match (shown, key) {
            (Some(_), TabKey::Draft(_)) if echoes.is_empty() => {
                self.swap_timeline(None, cx);
                return;
            }
            (Some(timeline), _) => timeline,
            (None, TabKey::Draft(draft)) if !echoes.is_empty() => {
                let session = self.opening_of(draft, cx);
                let workspace = self.workspace;
                let timeline = cx.new(|cx| SessionTimeline::echoes_only(session, workspace, cx));
                let recorded = self.follow_echoes(&timeline, cx);
                self.swap_timeline(Some((timeline.clone(), recorded)), cx);
                timeline
            }
            (None, _) => return,
        };
        timeline.update(cx, |timeline, cx| timeline.set_echoes(&echoes, cx));
    }

    /// Gives the open tab `timeline` and its subscription, or none.
    fn swap_timeline(
        &mut self,
        timeline: Option<(Entity<SessionTimeline>, Subscription)>,
        cx: &mut Context<'_, Self>,
    ) {
        let (timeline, recorded) = timeline.unzip();
        self.open = self.open.take().map(|open| Open {
            timeline,
            _recorded: recorded,
            ..open
        });
        cx.notify();
    }

    /// The Session draft tab `draft`'s first prompt opens, or none yet.
    fn opening_of(&self, draft: u32, cx: &gpui::App) -> SessionId {
        self.app
            .read(cx)
            .chat()
            .workspaces
            .get(&self.workspace)
            .and_then(|tabs| tabs.opening.iter().find(|opening| opening.draft == draft))
            .map_or_else(
                || SessionId::from_uuid(uuid::Uuid::nil()),
                |opening| opening.session,
            )
    }

    /// Settles in `AppState` what `timeline` saw become of its echoes, and
    /// says why the queue's row has one.
    fn follow_echoes(
        &self,
        timeline: &Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        let app = self.app.clone();
        cx.subscribe(timeline, move |_, _, settled: &Settled, cx| {
            app.update(cx, |app, cx| {
                if app.chat_mut().retire(&settled.gone) {
                    cx.notify();
                }
            });
            for why in &settled.said {
                cx.emit(TabsEvent::Failed(why.clone().into()));
            }
        })
    }

    /// Refreshes window commands when `timeline`'s activity facts change.
    fn follow_activity(
        &self,
        timeline: &Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        let app = self.app.clone();
        let mut previous = crate::command::activity::Facts::of(timeline.read(cx));
        cx.observe(timeline, move |_, timeline, cx| {
            let facts = crate::command::activity::Facts::of(timeline.read(cx));
            if previous != facts {
                previous = facts;
                app.update(cx, |_, cx| cx.notify());
            }
        })
    }

    /// Creates a timeline following `session` in `cx` if its Workspace is connected.
    fn new_timeline(
        &self,
        session: SessionId,
        cx: &mut Context<'_, Self>,
    ) -> Option<Entity<SessionTimeline>> {
        let app = self.app.read(cx);
        let (client, io) = (
            app.client_of_workspace(self.workspace)?.clone(),
            app.io()?.clone(),
        );
        let tool_calls = app.chat().preferences.tool_calls;
        let known = app.store().sessions.get(&session).cloned();
        let model = app.model(self.workspace).cloned();
        Some(cx.new(|cx| {
            let mut timeline = SessionTimeline::new(session, known, client, &io, tool_calls, cx);
            if let Some(model) = model {
                timeline.track_paths(&model, cx);
            }
            timeline
        }))
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl TabsModel {
    /// Shows `timeline` as the open tab's, with a composer of its own: the
    /// snapshots' and view tests' way to show rows without a daemon.
    pub(crate) fn show_timeline(
        &mut self,
        timeline: Entity<SessionTimeline>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(key) = self.active() else {
            return;
        };
        let composer = shows_composer(key, self.app.read(cx).store())
            .then(|| self.new_composer(key, Some(timeline.clone()), cx));
        let recorded = self.follow_echoes(&timeline, cx);
        self.swap_timeline(Some((timeline, recorded)), cx);
        if let Some(open) = self.open.as_mut() {
            open.composer = composer;
        }
        self.show_echoes(cx);
    }
}
