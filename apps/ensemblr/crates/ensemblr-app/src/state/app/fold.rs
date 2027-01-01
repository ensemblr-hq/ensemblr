//! Folding the daemon's feeds into the state, one Environment at a time,
//! and keeping the models of what has gone.

use super::*;

impl AppState {
    /// Rebuilds the merged Store after the list of Environments or their
    /// connections changed, forgets what is gone, and drops the Backlogs of
    /// Environments that no longer follow their daemons.
    pub(in crate::state) fn environments_changed(&mut self) {
        self.sync_merged(None);
        self.forget_the_gone();
        crate::state::trackers::settle(self, None);
        self.drop_forge_environments();
        self.changed = Some(Changed::Structure);
    }

    /// Runs the pump of each Environment.
    pub(super) fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let slots: Vec<Slot> = self.environments.all().map(|(slot, _)| slot).collect();
        for slot in slots {
            self.follow_slot(slot, cx);
        }
    }

    /// Runs the pump that follows every summary of `slot`'s Environment, in
    /// place of one already running: dropping its task drops the channel,
    /// and the pump stops.
    pub(in crate::state) fn follow_slot(&mut self, slot: Slot, cx: &mut Context<'_, Self>) {
        let (Some(io), Some(places)) = (&self.io, &self.places) else {
            return;
        };
        let route = match slot {
            Slot::Own => Route::Own(places.clone()),
            Slot::Other(_) => match self
                .environments
                .slot(slot)
                .and_then(|conn| conn.dial.clone())
            {
                Some(dial) => Route::Dialed(dial),
                None => return,
            },
        };
        let mut feed = io.forward(move |sender| follow_summaries(sender, route));
        self.environments.pumps += 1;
        let number = self.environments.pumps;
        let task = cx.spawn(async move |this, cx| {
            while let Some(feed) = feed.recv().await {
                if this
                    .update(cx, |app, cx| app.receive_pumped(number, feed, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        if let Some(conn) = self.environments.slot_mut(slot) {
            conn.pump = Some((number, task));
        }
    }

    /// Folds `feed` of pump `number` into the entry it follows, wherever that
    /// entry stands now, notifying through `cx`. A feed of a pump no entry
    /// holds any more is dropped.
    pub(in crate::state) fn receive_pumped(
        &mut self,
        number: u64,
        feed: Feed,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(slot) = self.environments.slot_of_pump(number) {
            self.receive_from(slot, feed, cx);
        }
    }

    /// Folds `feed` into `slot` and notifies the views through `cx`.
    /// Saves a newly adopted Environment id and refreshes the browser host after a connection.
    /// An open Workspace closes when its Environment stays away ([`Self::watch_away`]).
    pub(crate) fn receive_from(&mut self, slot: Slot, feed: Feed, cx: &mut Context<'_, Self>) {
        if slot == Slot::Own {
            self.receive(feed, cx);
            return;
        }
        let connected = matches!(&feed, Feed::Connected { .. });
        let resubscribed = matches!(&feed, Feed::Event(WorkspacesEvent::Resubscribed { .. }));
        let id_before = self.environments.slot(slot).and_then(|conn| conn.id);
        let changed = self.fold_slot(slot, feed);
        if id_before != self.environments.slot(slot).and_then(|conn| conn.id) {
            self.persist_environments();
        }
        if changed != Changed::Nothing || self.changed.is_none() {
            self.changed = Some(changed);
        }
        if connected {
            self.compare_on_connect(slot, cx);
            self.reopen_over(slot, cx);
        }
        if connected || resubscribed {
            self.read_automation_host(slot, cx);
            self.forget_declared(slot);
            self.refresh_web_host(slot, cx);
            self.finish_pending_moves(cx);
            self.ask_takes_again(cx);
        }
        let reconnected = self
            .environments
            .slot(slot)
            .and_then(|conn| conn.id)
            .filter(|_| connected);
        crate::state::trackers::settle(self, reconnected);
        self.sync_forge_environments(cx);
        self.watch_away(cx);
        cx.notify();
    }

    /// Follows the open Workspace's detail again, through `cx`, when `slot`'s
    /// Environment holds it and has connected anew: the follow would go on
    /// over the replaced client, whose route the user may have edited away.
    fn reopen_over(&self, slot: Slot, cx: &mut Context<'_, Self>) {
        let env = self
            .environments
            .slot(slot)
            .filter(|conn| conn.is_ready())
            .and_then(|conn| conn.id);
        if let Some(open) = self.selected.filter(|open| Some(open.env) == env) {
            self.close(open.id, cx);
            self.open_if_shown(open.id, cx);
        }
    }

    /// Folds a request's answer about a Session into the Store of the
    /// Environment that holds its Workspace, as that Environment's
    /// subscription would, so a remote Session never lands in the own Store.
    /// An answer from an Environment that has since gone is dropped.
    pub(crate) fn session_changed(
        &mut self,
        summary: ensemblr_client::SessionSummary,
        cx: &mut Context<'_, Self>,
    ) {
        let env = self.key(summary.workspace).env;
        if let Some(slot) = self.environments.slot_of(env) {
            let feed = Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary]));
            self.receive_from(slot, feed, cx);
        }
    }

    /// Folds a local `feed`, then updates subscriptions and notifies views through `cx`.
    ///
    /// Reconnection settles pending moves and refreshes integrations that could
    /// have changed while the subscription was down. A feed that [`quits`]
    /// ends the app: `main` then drops its single-instance claim, so the
    /// user's next launch starts a fresh app rather than forwarding to this one.
    pub(crate) fn receive(&mut self, feed: Feed, cx: &mut Context<'_, Self>) {
        if quits(&feed) {
            tracing::error!(
                "the daemon refused this app because an agent started it (ADR 0237); \
                 quitting, so the next launch starts a fresh app instead of forwarding here"
            );
            cx.defer(|cx| cx.quit());
        }
        let connected = matches!(&feed, Feed::Connected { .. });
        let fleet_stale = matches!(
            &feed,
            Feed::Event(WorkspacesEvent::FleetChanged | WorkspacesEvent::Resubscribed { .. })
        );
        let resubscribed = matches!(&feed, Feed::Event(WorkspacesEvent::Resubscribed { .. }));
        let before = self.selected();
        let arrival = self.arrival(&feed);
        let changed = self.fold(feed);
        if let Some(status) = &self.environments.own.status {
            crate::state::blobs::Blobs::place(cx, &status.places);
        }
        if let Some(left) = before.filter(|_| self.selected.is_none()) {
            self.close(left, cx);
        }
        if connected {
            self.follow_integrations(cx);
        }
        if connected || resubscribed {
            self.read_automation_host(Slot::Own, cx);
            self.forget_declared(Slot::Own);
            self.follow_updates(cx);
            self.finish_pending_moves(cx);
            self.ask_takes_again(cx);
        } else if self.environments.own.connection != Connection::Ready {
            self.disconnect_updates(cx);
        }
        if connected || fleet_stale {
            self.refresh_fleet(cx);
        }
        if let Some(selected) = self.selected()
            && self.environments.own.connection == Connection::Ready
        {
            self.open_if_shown(selected, cx);
        }
        if changed != Changed::Nothing || self.changed.is_none() {
            self.changed = Some(changed);
        }
        if let Some((arrival, afar)) = arrival {
            self.arrived(arrival, afar, cx);
        }
        crate::state::trackers::follow(self, cx);
        self.sync_forge_environments(cx);
        cx.notify();
    }

    /// The feed folded in, without a GPUI context: fixtures use it.
    pub(crate) fn fold(&mut self, feed: Feed) -> Changed {
        self.fold_slot(Slot::Own, feed)
    }

    /// Folds `feed` into `slot`'s connection, the merged Store and the chat
    /// tabs: a draft tab whose Session arrived becomes its tab, which may be
    /// before the daemon's answer to it, and an untouched automatic draft
    /// gives way to a root Session.
    ///
    /// An Environment that is another's folds nothing. A failed start reads
    /// a few KB of its log, once, and starts back off to one every 30 s.
    /// Only versions that differ make it Incompatible: a refusal on the same
    /// version means the hello arrived garbled, which no update fixes, so it
    /// reads as a route that didn't work. An event that folded in place goes
    /// into the merged Store the same way.
    ///
    /// # Arguments
    ///
    /// * `slot` - the connection the feed is of.
    /// * `feed` - what it said.
    ///
    /// # Returns
    ///
    /// What of the slot's Store changed.
    pub(super) fn fold_slot(&mut self, slot: Slot, feed: Feed) -> Changed {
        if let Feed::Status(status) = feed {
            self.environments.identify(slot, status);
            return Changed::Nothing;
        }
        let Some(conn) = self.environments.slot_mut(slot) else {
            return Changed::Nothing;
        };
        let duplicate = conn.duplicate_of.is_some();
        let tells_models = matches!(
            feed,
            Feed::Connected { .. }
                | Feed::Event(
                    WorkspacesEvent::HarnessesChanged(_) | WorkspacesEvent::Resubscribed { .. }
                )
        );
        if tells_models && !duplicate {
            self.models_revision += 1;
        }
        let mut incremental = None;
        let changed = match feed {
            Feed::Status(_) => Changed::Nothing,
            Feed::Connected { .. } | Feed::Event(_) if duplicate => Changed::Nothing,
            Feed::Connected { client, everything } => {
                conn.client = Some(client);
                conn.connection = Connection::Ready;
                conn.older = None;
                conn.failure = None;
                conn.store.reset(everything)
            }
            Feed::Event(event) => {
                match &event {
                    WorkspacesEvent::Disconnected => conn.connection = Connection::Connecting,
                    WorkspacesEvent::Resubscribed { .. } => conn.connection = Connection::Ready,
                    _ => incremental = Some(event.clone()),
                }
                conn.store.apply(event)
            }
            Feed::Failed(error) => {
                conn.down = DaemonDown::of(&error);
                conn.down_log = conn.down.log().map_or_else(
                    || crate::model::environment_picker::dial_details(&error),
                    crate::model::daemon_down::log_tail,
                );
                conn.older = error.older();
                conn.failure = Some(Failure::of(
                    conn.name
                        .as_deref()
                        .unwrap_or(crate::strings::environments::THIS_MACHINE.get()),
                    &error,
                ));
                conn.connection = if conn.older.is_some() {
                    Connection::Incompatible
                } else {
                    Connection::Unreachable
                };
                Changed::Nothing
            }
        };
        self.sync_merged(incremental);
        self.forget_the_gone();
        let store = self.merged.as_ref().unwrap_or(&self.environments.own.store);
        self.chat.adopt(store);
        self.replace_auto_drafts();
        changed
    }

    /// Takes away each untouched automatic draft tab whose Workspace holds a
    /// root Session (`ChatTabs::replace_auto_drafts`).
    pub(crate) fn replace_auto_drafts(&mut self) {
        let store = self.merged.as_ref().unwrap_or(&self.environments.own.store);
        self.chat.replace_auto_drafts(store);
    }

    /// Keeps `merged` equal to the Ready Environments' Stores together:
    /// `event`, when it folded in place, goes in as the merged Store shows
    /// it; anything else (an Environment arriving, leaving, or starting
    /// over) rebuilds it.
    pub(super) fn sync_merged(&mut self, event: Option<WorkspacesEvent>) {
        let event = event.map(|event| self.as_shown(event));
        let ready: Vec<ensemblr_core::EnvironmentId> =
            self.environments.stores().map(|(env, _)| env).collect();
        if ready.is_empty() || ready == [self.environments.own_key()] {
            self.merged = None;
            self.merged_from.clear();
            return;
        }
        if let (Some(merged), Some(event), true) =
            (self.merged.as_mut(), event, ready == self.merged_from)
        {
            merged.apply(event);
            return;
        }
        let revision = self
            .merged
            .as_ref()
            .map_or(0, Store::revision)
            .max(self.environments.own.store.revision());
        self.merged = Some(Store::merged(
            self.environments.stores().map(|(_, store)| store),
            revision + 1,
        ));
        self.merged_from = ready;
    }

    /// `event`, which one Ready Environment's Store folded, as the merged
    /// Store shows it: a Workspace's summary and its Sessions' from the
    /// Store `holder` picks, so a Move's source, which keeps a copy of
    /// them, overwrites none of the target's.
    fn as_shown(&self, event: WorkspacesEvent) -> WorkspacesEvent {
        let stores = || self.environments.stores().map(|(_, store)| store);
        let held = |workspace| {
            crate::model::workspaces::holder(stores(), workspace).and_then(|at| stores().nth(at))
        };
        match event {
            WorkspacesEvent::WorkspaceChanged(WorkspaceSummary { id, .. })
            | WorkspacesEvent::WorkspaceRemoved(id) => held(id)
                .and_then(|store| store.workspace(id))
                .cloned()
                .map_or(
                    WorkspacesEvent::WorkspaceRemoved(id),
                    WorkspacesEvent::WorkspaceChanged,
                ),
            WorkspacesEvent::SessionsChanged(sessions) => WorkspacesEvent::SessionsChanged(
                sessions
                    .into_iter()
                    .filter_map(|session| match held(session.workspace) {
                        Some(store) => store.sessions.get(&session.id).cloned(),
                        None => Some(session),
                    })
                    .collect(),
            ),
            other => other,
        }
    }

    /// Follows `workspace`'s detail again if it is on screen and its
    /// follow ended with the old client.
    pub(super) fn open_if_shown(&self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let following = self
            .models
            .get(&self.key(workspace))
            .is_some_and(|model| model.read(cx).is_following());
        if self.view == View::Workspace && !following {
            self.open(workspace, cx);
        }
    }

    /// Drops the selection, the Board's and the cache of Workspaces that
    /// are no longer there; an archived one leaves the selection too.
    pub(super) fn forget_the_gone(&mut self) {
        let environments = &self.environments;
        let gone = |key: &WsKey| {
            environments
                .get(key.env)
                .is_none_or(|conn| conn.store.workspace(key.id).is_none())
        };
        let live = |key: &WsKey| {
            environments
                .get(key.env)
                .is_some_and(|conn| conn.store.live().any(|workspace| workspace.id == key.id))
        };
        if self.selected.as_ref().is_some_and(|key| !live(key)) {
            self.selected = None;
            self.selected_model = None;
        }
        if self.cursor.as_ref().is_some_and(gone) {
            self.cursor = None;
        }
        let dropped: Vec<WsKey> = self
            .models
            .keys()
            .copied()
            .filter(|key| gone(key))
            .collect();
        for id in dropped {
            self.models.remove(&id);
            self.recent.forget(id);
        }
    }
}

/// Whether `feed` ends the app: the own daemon refused it because an agent
/// started it (ADR 0237), which no retry fixes.
///
/// # Arguments
///
/// * `feed` - What the own Environment's pump sent.
///
/// # Returns
///
/// `true` for that refusal alone.
pub(super) fn quits(feed: &Feed) -> bool {
    matches!(feed, Feed::Failed(ClientError::AgentProcess))
}
