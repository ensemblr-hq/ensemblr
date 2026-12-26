//! [`DiagnosticsModel`]: what the daemon reports about itself, `claude` and
//! this machine, what only the app knows, and the report "Copy
//! diagnostics" builds from both (ADR 0040).

use std::time::Duration;

use concierge_client::Diagnostics;
use concierge_client::report::Report;
use gpui::{App, ClipboardItem, Context, Entity, Subscription, Task};

use crate::app::APP_ID;
#[cfg(target_os = "linux")]
use crate::layer_shell;
use crate::model::about::{Build, VersionInfo, current_install};
use crate::model::diagnostics::{AppFacts, LayerShell, connection_text, portal_text, report};
use crate::model::status::Connection;
use crate::state::app::AppState;

/// How long "Copied" shows after a copy.
pub(crate) const COPIED_FOR: Duration = Duration::from_secs(2);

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

    /// Asks the daemon for its diagnostics again.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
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

    /// Puts the report on the clipboard and says so for a moment.
    pub(crate) fn copy_report(&mut self, now_ms: u64, cx: &mut Context<'_, Self>) {
        let text = self.report(now_ms, cx).to_text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = true;
        self.clearing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _gone = this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

/// This app's version facts, with the daemon's version while connected.
pub(crate) fn version_info(app: &AppState) -> VersionInfo {
    VersionInfo {
        build: Build::current(),
        install: current_install(),
        app_id: APP_ID,
        daemon: app.client().and(app.daemon_version()).map(str::to_owned),
    }
}
