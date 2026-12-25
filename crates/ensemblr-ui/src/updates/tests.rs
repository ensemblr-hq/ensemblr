//! Update controls only act on the local daemon's current snapshot.

mod round2;
mod round3;

use ensemblr_base::build::{PackageManager, UpdatePolicy};
use ensemblr_base::update::{
    UpdateBlocked, UpdateProgress, UpdateRestart, UpdateSnapshot, UpdateState,
};

use super::copy::{feedback, status};
use ensemblr_update_client::{Model, NoticeKey};

/// A local release with automatic updates enabled and the given state.
fn release(state: UpdateState) -> UpdateSnapshot {
    UpdateSnapshot {
        policy: UpdatePolicy::SelfUpdating,
        automatic_updates: true,
        state,
        last_install_error: None,
    }
}

/// The snapshot of a release that can restart into `version`.
fn ready(version: &str) -> UpdateSnapshot {
    release(UpdateState::Ready {
        version: version.to_owned(),
    })
}

/// An unfocused notice can be dismissed without removing Restart from Settings.
#[gpui::test]
fn dismissal_lasts_for_that_version_only() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let (_, key) = model.notice().unwrap();
    model.dismiss(key);
    assert!(model.notice().is_none());
    assert_eq!(model.ready(), Some("4.0"));
    model.replace(ready("4.1"));
    assert_eq!(model.notice().unwrap().1, NoticeKey::Version("4.1".into()));
    model.replace(ready("4.0"));
    assert!(model.notice().is_none());
}

/// A refused restart reappears in the main window even when its ready notice was dismissed.
#[gpui::test]
fn refused_restart_result_survives_a_dismissed_offer_and_snapshot_change() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let (_, key) = model.notice().unwrap();
    model.dismiss(key);
    let request = model.begin_restart("4.0", None).unwrap();
    model.replace(release(UpdateState::Failed {
        reason: "staged daemon self-check failed: version was never reported".into(),
    }));
    assert!(
        model
            .restart_answer(
                request,
                "4.0",
                Ok(UpdateRestart::Failed {
                    reason: "staged daemon self-check failed: version was never reported".into(),
                })
            )
            .is_none()
    );
    let (_, result) = model.notice().unwrap();
    assert!(feedback(&model).unwrap().contains("can't be retried"));
    assert!(!status(&model).contains("self-check"));
    model.replace(release(UpdateState::Checking));
    assert!(model.notice().is_some());
    assert!(status(&model).contains("Checking for updates"));
    assert!(feedback(&model).unwrap().contains("couldn't be installed"));
    model.replace(ready("4.1"));
    assert!(feedback(&model).unwrap().contains("4.0"));
    assert!(!feedback(&model).unwrap().contains("retried"));
    model.dismiss(result);
    assert_eq!(model.notice().unwrap().1, NoticeKey::Version("4.1".into()));
}

/// Ensemblr names the kinds of work behind singular and plural restart counts.
#[gpui::test]
fn restart_confirmation_names_the_work_each_app_interrupts() {
    use super::RunningWork;
    use super::copy::busy;
    assert_eq!(
        busy(1, RunningWork::TurnsScriptsAndJobs),
        "Restarting will stop 1 item. The count includes turns, scripts, programs running in terminals, and compute jobs."
    );
    assert_eq!(
        busy(3, RunningWork::TurnsScriptsAndJobs),
        "Restarting will stop 3 items. The count includes turns, scripts, programs running in terminals, and compute jobs."
    );
}

/// Concierge's confirmation also describes counts made up of waiting messages alone.
#[gpui::test]
fn concierge_restart_confirmation_names_turns_and_waiting_messages() {
    use super::RunningWork::TurnsAndWaitingMessages;
    use super::copy::busy;

    assert_eq!(
        busy(1, TurnsAndWaitingMessages),
        "Restarting will interrupt 1 item. The count includes turns and messages waiting to be delivered."
    );
    assert_eq!(
        busy(3, TurnsAndWaitingMessages),
        "Restarting will interrupt 3 items. The count includes turns and messages waiting to be delivered."
    );
}

/// An unfinished restart is single-flight and only a matching question can force it.
#[gpui::test]
fn restart_confirmation_is_bound_to_the_version_and_request() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let first = model.begin_restart("4.0", None).unwrap();
    assert!(model.begin_restart("4.0", None).is_none());
    let approval = model
        .restart_answer(first, "4.0", Ok(UpdateRestart::TurnsRunning { count: 3 }))
        .unwrap();
    assert_eq!(approval.count(), 3);
    assert!(model.begin_restart("4.0", None).is_none());
    let sent = model.begin_restart("4.0", Some(approval.id())).unwrap();

    model.disconnect();
    model.restart_answer(sent, "4.0", Ok(UpdateRestart::Unavailable));
    model.replace(ready("4.0"));
    let second = model.begin_restart("4.0", None).unwrap();
    let approval = model
        .restart_answer(second, "4.0", Ok(UpdateRestart::TurnsRunning { count: 1 }))
        .unwrap();
    model.replace(ready("4.1"));
    assert!(model.begin_restart("4.0", Some(approval.id())).is_none());
    assert!(model.begin_restart("4.1", Some(approval.id())).is_none());
    assert!(model.begin_restart("4.1", None).is_some());
}

/// A stale reply and a reply from before a reconnect cannot approve any restart.
#[gpui::test]
fn stale_restarts_yield_to_the_new_snapshot() {
    let mut model = Model::default();
    model.replace(ready("4.0"));
    let old = model.begin_restart("4.0", None).unwrap();
    model.disconnect();
    assert!(model.begin_restart("4.0", None).is_none());
    model.replace(ready("4.1"));
    assert!(
        model
            .restart_answer(old, "4.0", Ok(UpdateRestart::TurnsRunning { count: 1 }))
            .is_none()
    );
    let current = model.begin_restart("4.1", None).unwrap();
    model.replace(ready("4.2"));
    assert!(
        model
            .restart_answer(current, "4.1", Ok(UpdateRestart::Stale))
            .is_none()
    );
    assert_eq!(model.ready(), Some("4.2"));
    assert!(model.begin_restart("4.1", None).is_none());
}

/// Every update snapshot has a user-facing status, including managed and developer copies.
#[gpui::test]
fn statuses_cover_every_state_and_policy() {
    use UpdateState as S;
    for (state, words) in [
        (S::Idle, "Checks for updates automatically"),
        (S::Checking, "Checking"),
        (
            S::Downloading {
                progress: UpdateProgress {
                    downloaded: 3,
                    total: Some(4),
                },
            },
            "75",
        ),
        (
            S::Downloading {
                progress: UpdateProgress {
                    downloaded: 1024,
                    total: None,
                },
            },
            "Downloading",
        ),
        (
            S::Ready {
                version: "4.0".into(),
            },
            "4.0",
        ),
        (S::Installing, "Installing"),
        (
            S::Failed {
                reason: "The application update failed. See the daemon log for details.".into(),
            },
            "last update attempt failed",
        ),
        (
            S::Blocked {
                reason: UpdateBlocked::Translocated,
                version: None,
                release_url: None,
            },
            "Applications",
        ),
        (
            S::RolledBack {
                version: "4.0".into(),
            },
            "current version",
        ),
        (S::Unsupported, "this build"),
    ] {
        let mut model = Model::default();
        model.replace(release(state));
        assert!(status(&model).contains(words), "{}", status(&model));
    }
    for (policy, words) in [
        (UpdatePolicy::Developer, "developer"),
        (
            UpdatePolicy::ManagedExternally(PackageManager::Homebrew),
            "Homebrew",
        ),
        (UpdatePolicy::ManagedExternally(PackageManager::Nix), "Nix"),
    ] {
        let mut model = Model::default();
        model.replace(UpdateSnapshot {
            policy,
            ..ready("4.0")
        });
        assert!(status(&model).contains(words));
        assert!(model.automatic().is_none());
        assert!(model.ready().is_none());
    }

    let mut model = Model::default();
    model.replace(UpdateSnapshot {
        automatic_updates: false,
        ..ready("4.0")
    });
    assert_eq!(model.automatic(), Some(false));
    assert!(status(&model).contains("won't check"));
    assert!(model.ready().is_none());
}

/// A blocked copy offers only the exact download link, or Applications instructions.
#[gpui::test]
fn blocked_recovery_matches_what_the_daemon_reports() {
    let mut model = Model::default();
    for (reason, words) in [
        (UpdateBlocked::Translocated, "Applications"),
        (UpdateBlocked::NotWritable, "current location"),
        (UpdateBlocked::OtherVolume, "another volume"),
        (UpdateBlocked::SwapUnsupported, "file system"),
        (UpdateBlocked::ExtractedAppImage, "unpacked"),
    ] {
        let url = "https://example.invalid/download?asset=release";
        model.replace(release(UpdateState::Blocked {
            reason,
            version: Some("4.0".to_owned()),
            release_url: Some(url.to_owned()),
        }));
        assert!(status(&model).contains(words));
        assert_eq!(
            model.download(),
            (reason != UpdateBlocked::Translocated).then_some(url)
        );
    }
    model.replace(release(UpdateState::Blocked {
        reason: UpdateBlocked::NotWritable,
        version: None,
        release_url: None,
    }));
    assert!(!status(&model).contains("Download"));
}

/// An install failure can leave the same exact version ready to retry.
#[gpui::test]
fn an_install_failure_preserves_a_retryable_version() {
    let mut model = Model::default();
    model.replace(UpdateSnapshot {
        last_install_error: Some(
            "The application update failed. See the daemon log for details.".into(),
        ),
        ..ready("4.0")
    });
    let retry = status(&model);
    assert!(retry.contains("Version 4.0 couldn't be installed."));
    assert!(retry.contains("You can try installing the update again."));
    assert!(!retry.contains("daemon log"));
    assert!(feedback(&model).is_none());
    let request = model.begin_restart("4.0", None).unwrap();
    model.restart_answer(
        request,
        "4.0",
        Ok(UpdateRestart::Failed {
            reason: "self-check".into(),
        }),
    );
    assert!(
        feedback(&model)
            .unwrap()
            .contains("try installing the update again")
    );
    assert!(status(&model).contains("ready to install"));
    model.dismiss(model.notice().unwrap().1);
    assert_eq!(status(&model), retry);
    assert_eq!(model.ready(), Some("4.0"));
}

/// Actions against a local fixture, in call order.
#[derive(Debug, PartialEq, Eq)]
enum Call {
    Mode(bool),
    Check,
    Install(String, u32),
    Defer(String),
}

/// How the fixture answers a preference write.
#[derive(Debug, Clone, Copy)]
enum PreferenceSave {
    Saved,
    Refused,
    Disconnected,
}

/// A local endpoint with its own fresh snapshot and fixture dispositions.
#[derive(Debug, Clone)]
struct Fake {
    snapshot: tokio::sync::watch::Sender<UpdateSnapshot>,
    calls: std::sync::mpsc::Sender<Call>,
    defer_waits: bool,
    delayed_install: Option<std::sync::Arc<tokio::sync::Notify>>,
    watch_error: Option<std::sync::Arc<tokio::sync::Notify>>,
    watch_gate: Option<round3::WatchGate>,
    restart_disconnects: bool,
    save: PreferenceSave,
    running: std::sync::Arc<std::sync::atomic::AtomicU32>,
    refused: Option<UpdateRestart>,
}

struct FakeSubscription {
    initial: UpdateSnapshot,
    changes: tokio::sync::watch::Receiver<UpdateSnapshot>,
    watch_error: Option<std::sync::Arc<tokio::sync::Notify>>,
}

impl super::UpdateSubscription for FakeSubscription {
    /// Returns the snapshot recorded at subscription time.
    fn snapshot(&self) -> &UpdateSnapshot {
        &self.initial
    }

    /// Waits for the next update snapshot on this fixture connection.
    async fn next(&mut self) -> Result<UpdateSnapshot, super::RequestFailure> {
        let change = self.changes.changed();
        if let Some(watch_error) = &self.watch_error {
            tokio::select! {
                result = change => result,
                () = watch_error.notified() => return Err(super::RequestFailure::Failed("watch refused".into())),
            }
        } else {
            change.await
        }
        .map_err(|_| super::RequestFailure::Disconnected)?;
        Ok(self.changes.borrow_and_update().clone())
    }
}

impl super::UpdateEndpoint for Fake {
    /// Opens a fixture feed seeded with the current snapshot.
    async fn subscribe(&self) -> Result<impl super::UpdateSubscription, super::RequestFailure> {
        if let Some(gate) = &self.watch_gate {
            gate.wait().await?;
        }
        Ok(FakeSubscription {
            initial: self.snapshot.borrow().clone(),
            changes: self.snapshot.subscribe(),
            watch_error: self.watch_error.clone(),
        })
    }

    /// Records and saves the fixture's preference.
    fn set_automatic(
        &self,
        enabled: bool,
    ) -> impl Future<Output = Result<(), super::RequestFailure>> {
        self.calls.send(Call::Mode(enabled)).unwrap();
        std::future::ready(match self.save {
            PreferenceSave::Saved => {
                self.snapshot
                    .send_modify(|snapshot| snapshot.automatic_updates = enabled);
                Ok(())
            }
            PreferenceSave::Refused => Err(super::RequestFailure::Failed("Try again.".into())),
            PreferenceSave::Disconnected => Err(super::RequestFailure::Disconnected),
        })
    }

    /// Records a check and answers with the fixture's current snapshot.
    fn check(&self) -> impl Future<Output = Result<UpdateSnapshot, super::RequestFailure>> {
        self.calls.send(Call::Check).unwrap();
        std::future::ready(Ok(self.snapshot.borrow().clone()))
    }

    /// Records a request, requiring explicit approval on the second call.
    async fn restart(
        &self,
        version: String,
        approved: u32,
    ) -> Result<UpdateRestart, super::RequestFailure> {
        if self.restart_disconnects && self.delayed_install.is_none() {
            return Err(super::RequestFailure::Failed(String::new()));
        }
        self.calls.send(Call::Install(version, approved)).unwrap();
        let count = self.running.load(std::sync::atomic::Ordering::Relaxed);
        if let Some(allow) = &self.delayed_install {
            allow.notified().await;
        }
        if self.restart_disconnects {
            return Err(super::RequestFailure::Disconnected);
        }
        if let Some(refused) = &self.refused {
            Ok(refused.clone())
        } else if approved >= count {
            Ok(UpdateRestart::Accepted)
        } else {
            Ok(UpdateRestart::TurnsRunning {
                count: usize::try_from(count).unwrap(),
            })
        }
    }

    /// Records a deferral and optionally leaves the answer pending.
    async fn defer(&self, version: String) -> Result<UpdateRestart, super::RequestFailure> {
        self.calls.send(Call::Defer(version)).unwrap();
        if self.defer_waits {
            std::future::pending().await
        } else {
            Ok(UpdateRestart::Accepted)
        }
    }
}

struct ExitCount(usize);
impl gpui::Global for ExitCount {}

/// Records an exit in the fixture instead of quitting the test app.
fn record_exit(cx: &mut gpui::App) {
    cx.global_mut::<ExitCount>().0 += 1;
}

/// Connects a fresh GPUI controller to a fake endpoint and returns its request log.
fn connected(
    defer_waits: bool,
    cx: &mut gpui::TestAppContext,
) -> (
    gpui::Entity<super::Updates<Fake>>,
    std::sync::mpsc::Receiver<Call>,
    tokio::runtime::Runtime,
    Fake,
) {
    use gpui::AppContext as _;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()
        .unwrap();
    let io = ensemblr_runtime::Io::new(runtime.handle().clone());
    let (calls, seen) = std::sync::mpsc::channel();
    let endpoint = Fake {
        snapshot: tokio::sync::watch::Sender::new(ready("4.0")),
        calls,
        defer_waits,
        delayed_install: None,
        watch_error: None,
        watch_gate: None,
        restart_disconnects: false,
        save: PreferenceSave::Saved,
        running: std::sync::atomic::AtomicU32::new(3).into(),
        refused: None,
    };
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::theme::init(cx);
        cx.set_global(ExitCount(0));
    });
    let model = cx.new(|_| {
        super::Updates::new(
            super::RunningWork::TurnsScriptsAndJobs,
            record_exit,
            super::confirm,
        )
    });
    model.update(cx, |updates, cx| updates.connect(endpoint.clone(), io, cx));
    wait(cx, |cx| {
        model.read_with(cx, |model, _| model.available_restart() == Some("4.0"))
    });
    (model, seen, runtime, endpoint)
}

/// Gives the fake's executor a bounded wait to satisfy `done`.
#[track_caller]
fn wait(cx: &mut gpui::TestAppContext, mut done: impl FnMut(&mut gpui::TestAppContext) -> bool) {
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(
            std::time::Instant::now() < limit,
            "update fixture did not settle"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Explicit Quit defers once and exits whether the daemon answers or times out.
#[gpui::test]
fn quit_waits_for_deferral_and_exits_after_its_deadline(cx: &mut gpui::TestAppContext) {
    for slow in [false, true] {
        let (model, seen, _runtime, _endpoint) = connected(slow, cx);
        let started = std::time::Instant::now();
        cx.update(|cx| {
            super::Updates::quit(Some(&model), record_exit, cx);
            super::Updates::quit(Some(&model), record_exit, cx);
        });
        assert_eq!(
            seen.recv_timeout(std::time::Duration::from_secs(1))
                .unwrap(),
            Call::Defer("4.0".into())
        );
        if slow {
            assert_eq!(cx.read(|cx| cx.global::<ExitCount>().0), 0);
        }
        wait(cx, |cx| cx.read(|cx| cx.global::<ExitCount>().0 == 1));
        if slow {
            assert!(started.elapsed() >= std::time::Duration::from_millis(500));
        }
        assert!(seen.try_recv().is_err());
    }
}

struct Settings(gpui::Entity<super::Updates<Fake>>);

impl gpui::Render for Settings {
    /// Draws both entry points to the same fixture controller.
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        gpui_component::v_flex()
            .size_full()
            .children(super::toast(&self.0, cx))
            .child(super::settings(Some(&self.0), cx))
    }
}

/// Switching the preference saves it through the daemon and removes the ready notice.
#[gpui::test]
fn the_settings_switch_waits_for_the_daemons_saved_value(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let (model, seen, _runtime, _endpoint) = connected(false, cx);
    let view = model.clone();
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(view));
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    assert!(window.debug_bounds("updates-notice").is_some());
    let bounds = window.debug_bounds("updates-switch").unwrap();
    window.simulate_click(bounds.center(), gpui::Modifiers::none());
    assert_eq!(
        seen.recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Mode(false)
    );
    wait(window, |cx| {
        model.read_with(cx, |model, _| model.model().automatic() == Some(false))
    });
    assert!(window.debug_bounds("updates-notice").is_none());
}

/// The toast's close button dismisses the notice in the model, so it stays closed.
#[gpui::test]
fn closing_the_toast_dismisses_its_notice(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let (model, _seen, _runtime, _endpoint) = connected(false, cx);
    let view = model.clone();
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(view));
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    let close = window.debug_bounds("updates-notice-close").unwrap();
    window.simulate_click(close.center(), gpui::Modifiers::none());
    window.run_until_parked();
    assert!(model.read_with(window, |model, _| model.model().notice().is_none()));
    assert!(window.debug_bounds("updates-notice").is_none());
}

/// A restart begun at its real notice sends the version once and waits for a deliberate answer.
#[gpui::test]
fn the_notice_only_forces_restart_from_its_confirmation(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let (model, seen, _runtime, _endpoint) = connected(false, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(model.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    let trigger = window
        .debug_bounds("updates-notice-restart")
        .unwrap()
        .center();
    window.simulate_click(trigger, gpui::Modifiers::none());
    window.update(|window, cx| {
        model.update(cx, |model, cx| {
            model.restart("4.0".into(), window.window_handle(), cx);
        });
    });
    assert_eq!(
        seen.recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.0".into(), 0)
    );
    wait_for_confirmation(window);
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(seen.try_recv().is_err());
    window.simulate_keystrokes("enter");
    assert!(
        seen.recv_timeout(std::time::Duration::from_millis(100))
            .is_err()
    );
    approve(window, "updates-restart-question-3");
    assert_eq!(
        seen.recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.0".into(), 3)
    );
    wait(window, |cx| cx.read(|cx| cx.global::<ExitCount>().0 == 1));
}

/// Losing the daemon while a counted question is open removes that question.
#[gpui::test]
fn disconnect_closes_the_counted_question(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    use gpui_component::WindowExt;
    let (model, seen, _runtime, _endpoint) = connected(false, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(model.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    let trigger = window
        .debug_bounds("updates-notice-restart")
        .unwrap()
        .center();
    window.simulate_click(trigger, gpui::Modifiers::none());
    assert_eq!(
        seen.recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.0".into(), 0)
    );
    wait_for_confirmation(window);
    window.update(|window, cx| window.draw(cx).clear(cx));
    model.update(window, super::Updates::disconnect);
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.run_until_parked();
    assert!(!window.update(WindowExt::has_active_dialog));
    assert!(seen.try_recv().is_err());
}

/// Waits until the restart question opens in the test window.
fn wait_for_confirmation(window: &mut gpui::VisualTestContext) {
    use gpui_component::WindowExt;
    let started = std::time::Instant::now();
    while !window.update(WindowExt::has_active_dialog) {
        window.run_until_parked();
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Opens the real notice and sends an initial restart request for the visible release.
fn ask_to_install(
    window: &mut gpui::VisualTestContext,
    calls: &std::sync::mpsc::Receiver<Call>,
    version: &str,
) {
    window.update(|window, cx| window.draw(cx).clear(cx));
    let trigger = window
        .debug_bounds("updates-notice-restart")
        .unwrap()
        .center();
    window.simulate_click(trigger, gpui::Modifiers::none());
    assert_eq!(
        calls
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install(version.into(), 0)
    );
}

/// Clicks Restart once the counted question identified by its `question` shows.
fn approve(window: &mut gpui::VisualTestContext, question: &'static str) {
    wait_for_confirmation(window);
    window.update(|window, cx| window.draw(cx).clear(cx));
    window
        .executor()
        .advance_clock(std::time::Duration::from_secs(1));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.debug_bounds(question).is_some(), "{question}");
    let trigger = window.debug_bounds("dialog-ok").unwrap().center();
    window.simulate_click(trigger, gpui::Modifiers::none());
}

/// Reaches Restart through the dialog's Tab trap and activates it with Enter.
fn approve_with_keyboard(window: &mut gpui::VisualTestContext) {
    let keystroke = gpui::Keystroke::parse("enter").unwrap();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.simulate_keystrokes("tab");
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.simulate_event(gpui::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    window.simulate_event(gpui::KeyUpEvent { keystroke });
}

/// The app asks again when the count grows and sends only the last count clicked.
#[gpui::test]
fn more_work_requires_a_new_explicit_approval(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let (model, calls, _runtime, endpoint) = connected(false, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(model.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    ask_to_install(window, &calls, "4.0");
    wait_for_confirmation(window);
    endpoint
        .running
        .store(5, std::sync::atomic::Ordering::Relaxed);
    approve_with_keyboard(window);
    assert_eq!(
        calls
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.0".into(), 3)
    );
    wait(window, |cx| {
        model.read_with(cx, |model, _| model.model().approves("4.0", 2))
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.run_until_parked();
    window.simulate_keystrokes("enter");
    assert!(
        calls
            .recv_timeout(std::time::Duration::from_millis(100))
            .is_err()
    );
    approve(window, "updates-restart-question-5");
    assert_eq!(
        calls
            .recv_timeout(std::time::Duration::from_secs(1))
            .unwrap(),
        Call::Install("4.0".into(), 5)
    );
    wait(window, |cx| cx.read(|cx| cx.global::<ExitCount>().0 == 1));
}

/// A new release invalidates the visible question before either a click or a redial can reuse it.
#[gpui::test]
fn a_new_snapshot_closes_the_old_release_question(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    use gpui_component::WindowExt;
    let (model, calls, _runtime, endpoint) = connected(false, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| Settings(model.clone()));
        gpui::base::Root::new(body, window, cx)
    });
    ask_to_install(window, &calls, "4.0");
    wait_for_confirmation(window);
    endpoint.snapshot.send_replace(ready("4.1"));
    wait(window, |cx| {
        model.read_with(cx, |model, _| model.available_restart() == Some("4.1"))
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.run_until_parked();
    assert!(!window.update(WindowExt::has_active_dialog));
    assert!(calls.try_recv().is_err());
}

/// Neither a daemon refusal nor a failed install on its live connection releases this app.
#[gpui::test]
fn refused_or_failed_installs_keep_the_app_open(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    for refused in [
        UpdateRestart::Unavailable,
        UpdateRestart::Failed {
            reason: "staged daemon self-check failed: retired build".into(),
        },
    ] {
        let (model, calls, runtime, mut endpoint) = connected(false, cx);
        endpoint.refused = Some(refused);
        let io = ensemblr_runtime::Io::new(runtime.handle().clone());
        model.update(cx, |updates, cx| updates.connect(endpoint, io, cx));
        wait(cx, |cx| {
            model.read_with(cx, |model, _| model.available_restart() == Some("4.0"))
        });
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| Settings(model.clone()));
            gpui::base::Root::new(body, window, cx)
        });
        ask_to_install(window, &calls, "4.0");
        wait(window, |cx| {
            model.read_with(cx, |model, _| model.model().restart_feedback().is_some())
        });
        assert_eq!(window.read(|cx| cx.global::<ExitCount>().0), 0);
    }
}

/// Installing on a connection where this app made no restart request cannot make it quit.
#[gpui::test]
fn a_restart_from_elsewhere_keeps_this_instance(cx: &mut gpui::TestAppContext) {
    let (model, calls, _runtime, endpoint) = connected(false, cx);
    endpoint
        .snapshot
        .send_replace(release(UpdateState::Installing));
    wait(cx, |cx| {
        model.read_with(cx, |model, _| {
            model
                .model()
                .snapshot()
                .is_some_and(|snapshot| snapshot.state == UpdateState::Installing)
        })
    });
    model.update(cx, super::Updates::disconnect);
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| cx.global::<ExitCount>().0), 0);
    assert!(calls.try_recv().is_err());
}
