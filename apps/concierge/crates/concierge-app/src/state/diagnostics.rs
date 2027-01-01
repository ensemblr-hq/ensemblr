//! [`DiagnosticsModel`]: what the daemon reports about itself, `claude` and
//! this machine, what only the app knows, and the report "Copy
//! diagnostics" builds from both (ADR 0040).

use concierge_client::report::Report;
use concierge_client::{Diagnostics, HarnessCheck};
use ensemblr_ui::copied;
use gpui::{App, Context, Entity, Subscription, Task};

use crate::app::APP_ID;
#[cfg(target_os = "linux")]
use crate::layer_shell;
use crate::model::about::{Build, VersionInfo, current_install};
use crate::model::diagnostics::{AppFacts, LayerShell, connection_text, portal_text, report};
use crate::model::status::Connection;
use crate::state::app::AppState;

/// The daemon's diagnostics, read when the pane opens and on Refresh.
pub(crate) struct DiagnosticsModel {
    app: Entity<AppState>,
    diagnostics: Option<Diagnostics>,
    /// Why the last read failed.
    failed: Option<String>,
    layer_shell: LayerShell,
    /// The connection the diagnostics were read on.
    generation: u64,
    /// The report was copied a moment ago.
    copied: bool,
    loading: Option<Task<()>>,
    probing: Option<Task<()>>,
    clearing: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl DiagnosticsModel {
    /// Reads the diagnostics now and whenever the daemon comes back, and
    /// asks the compositor about a layer shell.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, app, cx| {
            if app.read(cx).generation() != this.generation {
                this.load(cx);
            }
            cx.notify();
        })];
        // Only Wayland has a layer shell to ask about.
        #[cfg(target_os = "linux")]
        let probe = cx
            .background_executor()
            .spawn(async { layer_shell::probe() });
        #[cfg(not(target_os = "linux"))]
        let probe = Task::ready(LayerShell::NotWayland);
        let probing = cx.spawn(async move |this, cx| {
            let found = probe.await;
            let _gone = this.update(cx, |this, cx| {
                this.layer_shell = found;
                this.probing = None;
                cx.notify();
            });
        });
        let mut this = Self {
            app,
            diagnostics: None,
            failed: None,
            layer_shell: LayerShell::Checking,
            generation: 0,
            copied: false,
            loading: None,
            probing: Some(probing),
            clearing: None,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    /// Asks the daemon for its diagnostics again, and has the app check the
    /// Harnesses again too, which is where [`Self::harnesses`] come from.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.app.update(cx, AppState::check_setup);
        let app = self.app.read(cx);
        self.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app.io().run(async move { client.diagnostics().await });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.loading = None;
                match read {
                    Ok(diagnostics) => {
                        this.diagnostics = Some(diagnostics);
                        this.failed = None;
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read the daemon's diagnostics");
                        this.failed = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Takes in diagnostics read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(&mut self, diagnostics: Diagnostics, cx: &mut Context<'_, Self>) {
        self.diagnostics = Some(diagnostics);
        self.layer_shell = LayerShell::Available;
        cx.notify();
    }

    pub(crate) const fn diagnostics(&self) -> Option<&Diagnostics> {
        self.diagnostics.as_ref()
    }

    /// Codex, Pi and Muse Code as the app last checked them, or as the
    /// diagnostics say before it has. The fix under each one's rows comes from
    /// that same check, so a version and an update never come from two
    /// answers that disagree.
    pub(crate) fn harnesses<'a>(&'a self, cx: &'a App) -> &'a [HarnessCheck] {
        match self.app.read(cx).harnesses() {
            [] => self
                .diagnostics
                .as_ref()
                .map_or(&[], |diagnostics| &diagnostics.harnesses),
            checked => checked,
        }
    }

    pub(crate) fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    pub(crate) const fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    pub(crate) const fn copied(&self) -> bool {
        self.copied
    }

    /// Whether the compositor offers a layer shell, as far as the app found.
    pub(crate) const fn layer_shell(&self) -> &LayerShell {
        &self.layer_shell
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// What the app knows about itself and the desktop.
    pub(crate) fn app_facts(&self, cx: &App) -> AppFacts {
        AppFacts {
            version: version_info(self.app.read(cx)),
            display: cfg!(target_os = "linux").then(|| match cx.compositor_name() {
                "" => "unknown".to_owned(),
                name => name.to_owned(),
            }),
            portal: portal_text(self.app.read(cx).hotkey()),
            layer_shell: cfg!(target_os = "linux").then(|| self.layer_shell.text()),
        }
    }

    /// The report "Copy diagnostics" copies, `now_ms` being the time now.
    /// While the daemon can't be asked, it says where the connection
    /// stands instead.
    pub(crate) fn report(&self, now_ms: u64, cx: &App) -> Report {
        let app = self.app.read(cx);
        let state = connection_text(app.connection());
        let daemon = match &self.diagnostics {
            Some(diagnostics) if *app.connection() == Connection::Ready => Ok(diagnostics),
            _ => Err(state.as_str()),
        };
        report(&self.app_facts(cx), daemon, now_ms)
    }

    /// Puts the report, dated `now_ms`, on the clipboard through `cx` and says
    /// so for a moment.
    pub(crate) fn copy_report(&mut self, now_ms: u64, cx: &mut Context<'_, Self>) {
        let text = self.report(now_ms, cx).to_text();
        self.clearing = Some(copied::copy(self, text, |this| &mut this.copied, cx));
    }
}

/// This app's version facts, with the daemon's version while connected.
pub(crate) fn version_info(app: &AppState) -> VersionInfo {
    VersionInfo {
        build: Build::current(),
        install: current_install(),
        app_id: APP_ID,
        daemon: app
            .daemon_version()
            .filter(|_| app.connected())
            .map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use concierge_core::Harness;
    use gpui::{AppContext as _, Entity, TestAppContext};
    use serde_json::{Value, json};

    use super::{AppState, DiagnosticsModel};
    use crate::model::fix::Fix;
    use crate::state::app::tests::connected;
    use crate::state::fake_daemon::{FakeDaemon, refused, wait_until};

    /// A signed-in Claude Code, as the daemon says it.
    fn claude() -> Value {
        json!({
            "status": {"state": "ready"},
            "program": "/home/ada/.local/bin/claude",
            "version": "2.1.296",
            "oldest_supported": "2.1.290",
            "outdated": false,
            "account": null,
            "sign_in": null,
            "fixes": {"install_ways": [], "install": null},
            "restarting": false,
        })
    }

    /// A signed-in Codex at `version`, too old when `outdated`, with the
    /// `install` that runs, if any.
    fn codex(version: &str, outdated: bool, install: &Value) -> Value {
        json!({
            "harness": "codex",
            "status": {"state": "ready"},
            "program": "/home/ada/.local/bin/codex",
            "version": version,
            "oldest_supported": "0.166.0",
            "outdated": outdated,
            "sign_in": null,
            "fixes": {"install_ways": ["vendor"], "install": install},
            "restarting": false,
        })
    }

    /// A daemon whose diagnostics always say an old Codex that nothing
    /// updates, and whose Setup check says `codex`.
    fn daemon(codex_now: &Arc<Mutex<Value>>) -> FakeDaemon {
        let codex_now = Arc::clone(codex_now);
        FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("check_setup") => {
                let codex = codex_now.lock().unwrap().clone();
                let check = json!({"claude": claude(), "harnesses": [codex]});
                json!({"ok": {"type": "setup", "check": check}})
            }
            Some("diagnostics") => json!({"ok": {"type": "diagnostics", "diagnostics": {
                "version": "0.1.0",
                "pid": 4242,
                "started": 0,
                "socket": "/run/concierge/daemon.sock",
                "log": {"to": "stderr"},
                "claude": claude(),
                "harnesses": [codex("0.165.0", true, &Value::Null)],
                "path": null,
                "sandbox": {"state": "available", "detail": null},
                "grants": [],
                "storage": [],
            }}}),
            _ => refused("unsupported", "not in this test"),
        })
    }

    /// Refreshes `model`, waits until `app` and it have heard back, and
    /// returns the version Codex's rows show and the fix under them.
    fn refreshed(
        model: &Entity<DiagnosticsModel>,
        app: &Entity<AppState>,
        cx: &mut TestAppContext,
    ) -> (Option<String>, Option<Fix>) {
        model.update(cx, DiagnosticsModel::load);
        wait_until(cx, |cx| {
            model.read_with(cx, |model, _| !model.is_loading())
                && app.read_with(cx, |app, _| !app.is_checking_setup())
        });
        let version = model.read_with(cx, |model, cx| model.harnesses(cx)[0].version.clone());
        let fix = app.read_with(cx, |app, _| app.fix_for(Harness::Codex));
        (version, fix)
    }

    #[gpui::test]
    fn a_refresh_shows_a_codexs_version_and_its_fix_from_one_check(cx: &mut TestAppContext) {
        let codex_now = Arc::new(Mutex::new(codex("0.165.0", true, &Value::Null)));
        let fake = daemon(&codex_now);
        let (app, _runtime) = connected(&fake, cx);
        let model = cx.new(|cx| DiagnosticsModel::new(app.clone(), cx));

        let (version, fix) = refreshed(&model, &app, cx);
        assert_eq!(version.as_deref(), Some("0.165.0"));
        assert!(matches!(fix, Some(Fix::Install { update: true, .. })));

        let running = json!({"state": "running", "way": "vendor", "lines": []});
        *codex_now.lock().unwrap() = codex("0.165.0", true, &running);
        let (_, fix) = refreshed(&model, &app, cx);
        assert!(
            matches!(fix, Some(Fix::Installing { update: true, .. })),
            "diagnostics that know of no update don't hide the one that runs"
        );

        *codex_now.lock().unwrap() = codex("0.166.0", false, &Value::Null);
        let (version, fix) = refreshed(&model, &app, cx);
        assert_eq!(version.as_deref(), Some("0.166.0"));
        assert_eq!(fix, None);
    }
}
