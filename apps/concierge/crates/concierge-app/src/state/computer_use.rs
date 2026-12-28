//! [`ComputerUseHost`]: this UI registered with the daemon as the host of
//! Computer use's consent prompts and overlays, for as long as it runs
//! (ADR 0008, ADR 0022).
//!
//! While no UI holds the registration, Computer use refuses to start, so the
//! host registers as soon as the daemon answers and again after every
//! reconnect. The windows that show what it holds live in
//! `ui::computer_use`.

use concierge_client::{Client, ComputerUseEvent, ComputerUseState, Update};
use concierge_core::{Harness, TaskId};
use gpui::{App, Context, Entity, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::computer_use::{ComputerUse, HostRequest};
use crate::model::tasks;
use crate::state::app::{AppState, NOT_CONNECTED, failed};
use crate::state::task::retrying;
use crate::words::tr;

/// What holding the registration reports.
#[derive(Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "feeds are read one at a time, so boxing the update would only add an allocation \
              to every change"
)]
pub(crate) enum HostFeed {
    /// Registered, starting from what the daemon already has. Comes first,
    /// and again after a reconnect.
    Registered(ComputerUseState),
    /// A consent question, or an overlay to show or hide.
    Update(Update),
    /// The connection dropped. The daemon closed every question and stopped
    /// every session meanwhile; the registration comes back by itself.
    Disconnected,
    /// The registration can't be held any more.
    Failed(String),
}

/// The consent questions and overlays this UI shows for the daemon.
pub(crate) struct ComputerUseHost {
    app: Entity<AppState>,
    model: ComputerUse,
    /// Holding the registration gave up; it starts again when the daemon
    /// next answers.
    stopped: bool,
    /// The app's connection generation when the registration last started.
    generation: u64,
    following: Option<Task<()>>,
    _watching: Subscription,
}

impl ComputerUseHost {
    /// The host, registering as soon as `app` reaches the daemon.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let watching = cx.observe(&app, |this, _, cx| this.register_if_needed(cx));
        let mut host = Self {
            app,
            model: ComputerUse::default(),
            stopped: false,
            generation: 0,
            following: None,
            _watching: watching,
        };
        host.register_if_needed(cx);
        host
    }

    /// Registers when there is a client and no registration held: the first
    /// time the daemon answers, and after one that gave up once the daemon
    /// answers again.
    fn register_if_needed(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            return;
        };
        let generation = app.generation();
        let held = self.following.is_some() && !self.stopped;
        if held || (self.stopped && generation == self.generation) {
            return;
        }
        self.generation = generation;
        self.stopped = false;
        let mut feed = app
            .io()
            .forward(move |sender| hold_registration(client, sender));
        self.following = Some(cx.spawn(async move |this, cx| {
            while let Some(message) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.receive(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// Takes in what holding the registration reported.
    pub(crate) fn receive(&mut self, feed: HostFeed, cx: &mut Context<'_, Self>) {
        match feed {
            HostFeed::Registered(state) => self.model.registered(state),
            HostFeed::Update(update) => self.model.apply(update),
            HostFeed::Disconnected => self.model.clear(),
            HostFeed::Failed(message) => {
                tracing::warn!(%message, "couldn't host Computer use; it can't start until this UI registers again");
                self.model.clear();
                self.stopped = true;
            }
        }
        // Every view greys out what Claude's pointer could widen while a
        // session runs, so the app state carries which Task holds it.
        let session = self.model.session();
        self.app
            .update(cx, |app, cx| app.set_computer_use_session(session, cx));
        cx.notify();
    }

    /// Answers the consent question `request` of `task`. Its prompt closes
    /// once the daemon has the answer; an answer already sent isn't sent
    /// again.
    pub(crate) fn answer(
        &mut self,
        task: TaskId,
        request: &str,
        allow: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(request) = self.model.answer(task, request, allow) {
            self.send(request, cx);
        }
    }

    /// Tells the daemon `task`'s overlay is drawn, once.
    pub(crate) fn shown(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        if let Some(request) = self.model.shown(task) {
            self.send(request, cx);
        }
    }

    /// Stops `task`'s Computer use session for the rest of its turn. The
    /// overlay stays until the daemon says the session ended.
    pub(crate) fn stop(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        if let Some(request) = self.model.stop(task) {
            self.send(request, cx);
        }
    }

    /// Sends `request` on the runtime and takes in how it went.
    fn send(&mut self, request: HostRequest, cx: &mut Context<'_, Self>) {
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.settle(request, Err(NOT_CONNECTED.to_string()));
            cx.notify();
            return;
        };
        let call = request.clone();
        let sent = self.app.read(cx).io().run(async move {
            match call {
                HostRequest::Answer {
                    task,
                    request,
                    allow,
                } => {
                    client
                        .answer_computer_use_consent(task, request, allow)
                        .await
                }
                HostRequest::OverlayShown { task } => client.overlay_shown(task).await,
                HostRequest::Stop { task } => client.stop_computer_use(task).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = match sent.await {
                Some(Ok(())) => Ok(()),
                Some(Err(error)) => Err(error.to_string()),
                // The runtime is shutting down with the app.
                None => return,
            };
            let _gone = this.update(cx, |this, cx| {
                this.settle(request, result);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn settle(&mut self, request: HostRequest, result: Result<(), String>) {
        match (request, result) {
            (HostRequest::Answer { request, .. }, Ok(())) => self.model.answered(&request),
            (HostRequest::Answer { task, request, .. }, Err(error)) => {
                self.model.answer_failed(
                    task,
                    &request,
                    failed(tr("app-couldnt-send-your-answer"), &error),
                );
            }
            (HostRequest::Stop { task }, Err(error)) => {
                self.model
                    .stop_failed(task, failed(tr("app-couldnt-stop-computer-use"), &error));
            }
            // The daemon doesn't start a session it wasn't told is shown,
            // so the overlay goes away by itself.
            (HostRequest::OverlayShown { task }, Err(error)) => {
                tracing::warn!(%error, "couldn't tell the daemon the overlay is shown");
                self.model
                    .failed(task, failed(tr("app-couldnt-start-computer-use"), &error));
            }
            (HostRequest::OverlayShown { .. } | HostRequest::Stop { .. }, Ok(())) => {}
        }
    }

    /// Says Computer use couldn't start for `task` because of `reason`, for
    /// the snapshots. `cx` redraws.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_failure(&mut self, task: TaskId, reason: &str, cx: &mut Context<'_, Self>) {
        self.model
            .failed(task, failed(tr("app-couldnt-start-computer-use"), &reason));
        cx.notify();
    }

    /// The consent questions and overlays.
    pub(crate) const fn model(&self) -> &ComputerUse {
        &self.model
    }

    /// The Harness `task` runs on: Claude Code until the list has it.
    pub(crate) fn task_harness(&self, task: TaskId, cx: &App) -> Harness {
        self.app
            .read(cx)
            .tasks()
            .get(task)
            .map_or(Harness::ClaudeCode, |info| info.harness)
    }

    /// `task`'s title, as the sidebar shows it.
    pub(crate) fn task_title(&self, task: TaskId, cx: &App) -> String {
        self.app
            .read(cx)
            .tasks()
            .get(task)
            .map_or(tasks::UNTITLED.get(), tasks::title)
            .to_owned()
    }
}

/// Registers with `client` and forwards every question and overlay change
/// until nobody listens.
async fn hold_registration(client: Client, sender: UnboundedSender<HostFeed>) {
    // Waiting on the daemon is cancel safe, so stop the moment nobody
    // listens rather than at the next thing to send.
    tokio::select! {
        () = sender.closed() => {}
        () = pump_registration(&client, &sender) => {}
    }
}

async fn pump_registration(client: &Client, sender: &UnboundedSender<HostFeed>) {
    let mut subscription = match retrying(|| client.subscribe_computer_use()).await {
        Ok(subscription) => subscription,
        Err(error) => {
            let _gone = sender.send(HostFeed::Failed(error.to_string()));
            return;
        }
    };
    if sender
        .send(HostFeed::Registered(subscription.state().clone()))
        .is_err()
    {
        return;
    }
    loop {
        let feed = match subscription.next().await {
            Ok(ComputerUseEvent::Update(update)) => HostFeed::Update(update),
            Ok(ComputerUseEvent::Disconnected) => HostFeed::Disconnected,
            Ok(ComputerUseEvent::Resubscribed(state)) => HostFeed::Registered(state),
            Err(error) => HostFeed::Failed(error.to_string()),
        };
        let failed = matches!(feed, HostFeed::Failed(_));
        if sender.send(feed).is_err() || failed {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;
    use gpui::{AppContext as _, Entity, TestAppContext};
    use serde_json::{Value, json};
    use tokio::runtime::Runtime;

    use super::ComputerUseHost;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn task() -> TaskId {
        TASK.parse().unwrap()
    }

    /// A daemon that takes every Computer use request, with one consent
    /// question waiting when `consent` holds.
    fn daemon(consent: bool) -> FakeDaemon {
        FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("subscribe_computer_use") => {
                let consents = if consent {
                    json!([{"task": TASK, "request": "c1"}])
                } else {
                    json!([])
                };
                json!({"ok": {
                    "type": "computer_use_subscribed",
                    "state": {"consents": consents, "overlays": []},
                }})
            }
            Some("answer_computer_use_consent" | "overlay_shown" | "stop_computer_use") => done(),
            _ => refused("unsupported", "not in this test"),
        })
    }

    /// The host, registered with `fake`.
    fn registered(
        fake: &FakeDaemon,
        cx: &mut TestAppContext,
    ) -> (Entity<ComputerUseHost>, Runtime) {
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|_| AppState::new(io));
        let host = cx.new(|cx| ComputerUseHost::new(app.clone(), cx));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: Vec::new(),
                },
                cx,
            );
        });
        wait_until(cx, |_| fake.id_of("subscribe_computer_use").is_some());
        (host, runtime)
    }

    fn consents(host: &Entity<ComputerUseHost>, cx: &TestAppContext) -> usize {
        host.read_with(cx, |host, _| host.model().consents().len())
    }

    fn push(fake: &FakeDaemon, update: &Value) {
        fake.push(fake.id_of("subscribe_computer_use").unwrap(), update);
    }

    #[gpui::test]
    fn a_question_waiting_when_the_ui_registers_is_asked(cx: &mut TestAppContext) {
        let fake = daemon(true);
        let (host, _runtime) = registered(&fake, cx);

        wait_until(cx, |cx| consents(&host, cx) == 1);
    }

    #[gpui::test]
    fn an_answer_reaches_the_daemon_once_and_closes_the_question(cx: &mut TestAppContext) {
        let fake = daemon(true);
        let (host, _runtime) = registered(&fake, cx);
        wait_until(cx, |cx| consents(&host, cx) == 1);

        host.update(cx, |host, cx| {
            host.answer(task(), "c1", true, cx);
            host.answer(task(), "c1", false, cx);
        });
        wait_until(cx, |cx| consents(&host, cx) == 0);

        assert_eq!(
            fake.requests("answer_computer_use_consent"),
            [json!({
                "type": "answer_computer_use_consent",
                "task": TASK,
                "request": "c1",
                "allow": true,
            })]
        );
    }

    #[gpui::test]
    fn a_question_closed_elsewhere_closes_here(cx: &mut TestAppContext) {
        let fake = daemon(true);
        let (host, _runtime) = registered(&fake, cx);
        wait_until(cx, |cx| consents(&host, cx) == 1);

        push(
            &fake,
            &json!({"type": "computer_use_consent_resolved", "task": TASK, "request": "c1"}),
        );

        wait_until(cx, |cx| consents(&host, cx) == 0);
        assert_eq!(
            fake.requests("answer_computer_use_consent"),
            Vec::<Value>::new()
        );
    }

    #[gpui::test]
    fn an_overlay_is_acknowledged_once_it_is_drawn(cx: &mut TestAppContext) {
        let fake = daemon(false);
        let (host, _runtime) = registered(&fake, cx);

        push(
            &fake,
            &json!({"type": "computer_use_overlay", "task": TASK, "visible": true}),
        );
        wait_until(cx, |cx| {
            host.read_with(cx, |host, _| host.model().session() == Some(task()))
        });
        assert_eq!(fake.requests("overlay_shown"), Vec::<Value>::new());

        host.update(cx, |host, cx| {
            host.shown(task(), cx);
            host.shown(task(), cx);
        });

        wait_until(cx, |_| !fake.requests("overlay_shown").is_empty());
        cx.run_until_parked();
        assert_eq!(
            fake.requests("overlay_shown"),
            [json!({"type": "overlay_shown", "task": TASK})]
        );
    }

    #[gpui::test]
    fn stop_reaches_the_daemon_and_the_overlay_stays_until_the_session_ends(
        cx: &mut TestAppContext,
    ) {
        let fake = daemon(false);
        let (host, _runtime) = registered(&fake, cx);
        push(
            &fake,
            &json!({"type": "computer_use_overlay", "task": TASK, "visible": true}),
        );
        wait_until(cx, |cx| {
            host.read_with(cx, |host, _| host.model().session().is_some())
        });

        host.update(cx, |host, cx| host.stop(task(), cx));
        wait_until(cx, |_| !fake.requests("stop_computer_use").is_empty());
        host.read_with(cx, |host, _| {
            assert!(host.model().is_stopping(task()));
            assert_eq!(host.model().session(), Some(task()));
        });

        push(
            &fake,
            &json!({"type": "computer_use_overlay", "task": TASK, "visible": false}),
        );
        wait_until(cx, |cx| {
            host.read_with(cx, |host, _| host.model().session().is_none())
        });
        assert_eq!(
            fake.requests("stop_computer_use"),
            [json!({"type": "stop_computer_use", "task": TASK})]
        );
    }
}
