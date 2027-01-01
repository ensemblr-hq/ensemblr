//! The Diagnostics pane of Settings: the daemon, Claude Code, Codex and Pi,
//! the login shell's `PATH` they get, what this machine supports, where
//! Concierge keeps its data and logs, and "Copy diagnostics" (ADR 0040).

use concierge_client::report::{human_bytes, human_duration};
use concierge_client::{Diagnostics, HarnessCheck, LogSink, StorageKind};
use concierge_core::Harness;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::{Dense as _, command_chip};
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::InteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::clipboard::Clipboard;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::parts::sections;
use super::parts::{alert, code, fact, group, harness_section, note, section, status};
use crate::model::diagnostics::status::{self as found, Status, Tone};
use crate::model::diagnostics::{
    APP_LOG, APP_LOG_COMMAND, data_directory, hotkey_row, journal_command, path_entries,
    restart_text,
};
use crate::model::service::restarts_through;
use crate::model::skew::Restart;
use crate::model::status::Connection;
use crate::state::app::AppState;
use crate::state::diagnostics::DiagnosticsModel;
use crate::ui::fix::{Look, fix_view};
use crate::ui::parts::now_ms;
use crate::words::{msg, tr, tr_with};

/// The pane.
pub(crate) struct DiagnosticsPane {
    model: Entity<DiagnosticsModel>,
    _subscriptions: Vec<Subscription>,
}

impl DiagnosticsPane {
    pub(crate) fn new(model: Entity<DiagnosticsModel>, cx: &mut Context<'_, Self>) -> Self {
        // The fixes it offers follow the Setup check, which the app keeps
        // current while one runs.
        let app = model.read(cx).app().clone();
        let subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&app, |_, _, cx| cx.notify()),
        ];
        Self {
            model,
            _subscriptions: subscriptions,
        }
    }

    fn app<'a>(&self, cx: &'a App) -> &'a AppState {
        self.model.read(cx).app().read(cx)
    }

    /// Refresh, and why the last read failed.
    fn top(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let connected = *self.app(cx).connection() == Connection::Ready;
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .px_4()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(note(tr("diagnostics-intro"), cx)),
                    )
                    .child(
                        Refresh::new("refresh-diagnostics", model.is_loading())
                            .map(|button| {
                                button
                                    .dense()
                                    .outline()
                                    .label(msg("diagnostics-refresh"))
                                    .disabled(!connected)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.update(cx, DiagnosticsModel::load);
                            })),
                    ),
            )
            .children(model.failed().map(|failed| {
                alert(
                    IconName::CircleAlert,
                    cx.theme().danger,
                    tr_with("diagnostics-read-failed", &[("reason", failed.into())]),
                    cx,
                )
            }))
    }

    /// The daemon: whether it runs, its version, uptime and socket, and the
    /// button that restarts it.
    fn concierge_section(
        &self,
        diagnostics: Option<&Diagnostics>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let app = self.app(cx);
        let connection = app.connection();
        let running = *connection == Connection::Ready;
        let mut rows = vec![fact(
            msg("diagnostics-row-daemon"),
            status(&found::daemon(connection), cx),
            cx,
        )];
        if let Some(diagnostics) = diagnostics.filter(|_| running) {
            rows.extend([
                fact(
                    msg("diagnostics-row-version"),
                    diagnostics.version.clone(),
                    cx,
                ),
                fact(
                    msg("diagnostics-row-running-for"),
                    human_duration(now_ms(cx).saturating_sub(diagnostics.started)),
                    cx,
                ),
                fact(
                    msg("diagnostics-row-process"),
                    tr_with(
                        "diagnostics-process-pid",
                        &[("pid", diagnostics.pid.to_string().into())],
                    ),
                    cx,
                ),
                fact(
                    msg("diagnostics-row-socket"),
                    code(diagnostics.socket.display().to_string(), cx),
                    cx,
                ),
            ]);
        }
        rows.push(self.restart_row(running, cx));
        section("Concierge", None, group(rows, cx), cx)
    }

    /// Restart daemon, and how a restart the user asked for is going.
    fn restart_row(&self, running: bool, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app(cx);
        let restart = app.restart().clone();
        let busy = app.busy_tasks();
        let restarting =
            app.is_restarting() || matches!(restart, Restart::Asking | Restart::Restarting);
        let waiting = restart == Restart::Waiting;
        let app_entity = self.model.read(cx).app().clone();
        let cancel = app_entity.clone();
        v_flex()
            .gap_1()
            .px_4()
            .py_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("restart-daemon")
                            .dense()
                            .outline()
                            .icon(IconName::RotateCw)
                            .label(msg("diagnostics-restart-service"))
                            .loading(restarting)
                            .disabled(restarting || waiting)
                            .on_click(move |_, _, cx| {
                                app_entity.update(cx, |app, cx| {
                                    if running {
                                        app.restart_daemon(false, cx);
                                    } else {
                                        app.restart_service(cx);
                                    }
                                });
                            }),
                    )
                    .when(waiting, |row| {
                        row.child(
                            Button::new("cancel-restart")
                                .dense()
                                .ghost()
                                .label(msg("diagnostics-cancel"))
                                .on_click(move |_, _, cx| {
                                    cancel.update(cx, AppState::cancel_restart);
                                }),
                        )
                    }),
            )
            .child(match restart_text(&restart, busy) {
                Some(text) => note(text, cx).into_any_element(),
                None if running => v_flex()
                    .gap_1()
                    .child(note(tr("diagnostics-restart-note"), cx))
                    .child(command_chip(
                        "restart-command",
                        "concierge daemon restart",
                        cx,
                    ))
                    .into_any_element(),
                None => note(restarts_through(), cx).into_any_element(),
            })
            .into_any_element()
    }

    /// What `harness` offers to fix, as its Setup card offers it: Install,
    /// Sign in, and how the ones the daemon started stand (ADR 0199).
    fn fix(&self, harness: Harness, cx: &App) -> Option<AnyElement> {
        let app = self.app(cx);
        let fix = app.fix_for(harness)?;
        let entity = self.model.read(cx).app();
        let look = Look {
            primary: false,
            small: true,
        };
        Some(
            div()
                .px_4()
                .child(fix_view(
                    &fix,
                    app.details_open(harness),
                    app.is_fixing(harness),
                    look,
                    entity,
                    cx,
                ))
                .into_any_element(),
        )
    }

    /// The `claude` the daemon runs: where it is, its version, whether it
    /// is signed in and how, and a sign-in the daemon started. The same
    /// check the Setup screen shows.
    fn claude_section(
        diagnostics: &Diagnostics,
        fix: Option<AnyElement>,
        cx: &App,
    ) -> impl IntoElement {
        let claude = &diagnostics.claude;
        let program = match &claude.program {
            Some(program) => code(program.display().to_string(), cx).into_any_element(),
            None => status(
                &Status {
                    tone: Tone::Warning,
                    word: tr("diagnostics-not-found").to_owned(),
                    reason: Some(tr("diagnostics-not-found-reason").to_owned()),
                    command: None,
                },
                cx,
            ),
        };
        let version = match found::outdated(claude) {
            Some(outdated) => status(&outdated, cx),
            None => found::version(claude).into_any_element(),
        };
        let mut rows = vec![
            fact(msg("diagnostics-row-program"), program, cx),
            fact(msg("diagnostics-row-version"), version, cx),
            fact(
                msg("diagnostics-row-signed-in"),
                status(&found::signed_in(claude), cx),
                cx,
            ),
        ];
        rows.extend(claude.sign_in.as_ref().map(|progress| {
            fact(
                msg("diagnostics-row-sign-in"),
                status(&found::sign_in(progress), cx),
                cx,
            )
        }));
        harness_section(
            Harness::ClaudeCode,
            None,
            v_flex().gap_3().child(group(rows, cx)).children(fix),
            cx,
        )
    }

    /// The `codex` or `pi` the daemon runs, with the rows Claude Code gets.
    /// A Machine without it shows one row: one Harness is enough.
    fn optional_harness_section(
        check: &HarnessCheck,
        fix: Option<AnyElement>,
        cx: &App,
    ) -> impl IntoElement {
        let rows = match &check.program {
            None => vec![fact(
                msg("diagnostics-row-program"),
                status(&found::not_installed(check.harness), cx),
                cx,
            )],
            Some(program) => {
                let version = match found::harness_outdated(check) {
                    Some(outdated) => status(&outdated, cx),
                    None => found::harness_version(check).into_any_element(),
                };
                vec![
                    fact(
                        msg("diagnostics-row-program"),
                        code(program.display().to_string(), cx),
                        cx,
                    ),
                    fact(msg("diagnostics-row-version"), version, cx),
                    fact(
                        msg("diagnostics-row-signed-in"),
                        status(&found::harness_signed_in(check), cx),
                        cx,
                    ),
                ]
            }
        };
        harness_section(
            check.harness,
            None,
            v_flex().gap_3().child(group(rows, cx)).children(fix),
            cx,
        )
    }

    /// What this machine supports: the sandbox and each Grant, once the
    /// daemon said, then the global hotkey and, on Linux, the layer shell and
    /// the display server.
    fn machine_section(&self, diagnostics: Option<&Diagnostics>, cx: &App) -> impl IntoElement {
        let mut rows: Vec<AnyElement> = Vec::new();
        if let Some(diagnostics) = diagnostics {
            rows.push(fact(
                msg("diagnostics-row-sandbox"),
                status(&found::support(&diagnostics.sandbox), cx),
                cx,
            ));
            rows.extend(diagnostics.grants.iter().map(|grant| {
                fact(
                    ensemblr_ui::labels::grant(grant.grant).to_owned(),
                    status(&found::grant(&grant.availability), cx),
                    cx,
                )
            }));
        }
        let model = self.model.read(cx);
        rows.push(fact(
            hotkey_row(),
            status(&found::portal(self.app(cx).hotkey()), cx),
            cx,
        ));
        // A layer shell and a display server are Wayland's and X11's: macOS
        // has neither to report.
        if cfg!(target_os = "linux") {
            rows.extend([
                fact(
                    msg("diagnostics-row-layer-shell"),
                    status(&found::layer_shell(model.layer_shell()), cx),
                    cx,
                ),
                fact(
                    msg("diagnostics-row-display-server"),
                    status(&found::display(cx.compositor_name()), cx),
                    cx,
                ),
            ]);
        }
        section(tr("diagnostics-section-machine"), None, group(rows, cx), cx)
    }

    /// The login shell's `PATH` the Harnesses get, an entry a line.
    fn environment_section(diagnostics: &Diagnostics, cx: &App) -> impl IntoElement {
        let value: AnyElement = match &diagnostics.path {
            Some(path) => v_flex()
                .gap_1()
                .children(
                    path_entries(path)
                        .into_iter()
                        .map(|entry| code(entry.to_owned(), cx)),
                )
                .into_any_element(),
            None => note(tr("diagnostics-path-none"), cx).into_any_element(),
        };
        section(
            tr("diagnostics-section-environment"),
            Some(tr("diagnostics-environment-line")),
            group(vec![fact("PATH", value, cx)], cx),
            cx,
        )
    }

    /// Where the database, the Projects and the Scratch live, how much
    /// space each takes, and the button that opens the data folder.
    fn storage_section(diagnostics: &Diagnostics, cx: &App) -> impl IntoElement {
        let mut rows: Vec<AnyElement> = diagnostics
            .storage
            .iter()
            .map(|usage| {
                let size = usage.bytes.map_or_else(
                    || tr("diagnostics-storage-unmeasured").to_owned(),
                    human_bytes,
                );
                fact(
                    storage_label(usage.kind),
                    v_flex()
                        .gap_1()
                        .child(code(usage.path.display().to_string(), cx))
                        .child(note(size, cx)),
                    cx,
                )
            })
            .collect();
        if let Some(folder) = data_directory(diagnostics) {
            rows.push(
                h_flex()
                    .px_4()
                    .py_3()
                    .child(
                        Button::new("open-data-folder")
                            .dense()
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label(msg("diagnostics-open-data-folder"))
                            .tip(Tip::code(folder.display().to_string()))
                            .on_click(move |_, _, cx| cx.open_with_system(&folder)),
                    )
                    .into_any_element(),
            );
        }
        section(tr("diagnostics-section-storage"), None, group(rows, cx), cx)
    }

    /// Where the daemon's log and the app's go.
    fn logs_section(log: Option<&LogSink>, cx: &App) -> impl IntoElement {
        let copyable = |text: String, id: &'static str, tooltip: Msg| {
            h_flex()
                .gap_1()
                .child(code(text.clone(), cx).flex_1().min_w_0())
                .child(
                    div()
                        .id(id)
                        .flex_none()
                        .child(Clipboard::new(id).value(text))
                        .tip(tooltip),
                )
                .into_any_element()
        };
        let daemon: AnyElement = match log.map(|log| (log, journal_command(log))) {
            Some((_, Some(command))) => command_chip("journal-command", command, cx),
            Some((LogSink::File { path }, None)) => copyable(
                path.display().to_string(),
                "copy-daemon-log-path",
                msg("diagnostics-copy-path"),
            ),
            Some((LogSink::Stderr | LogSink::Journal { .. }, None)) => {
                SharedString::from(tr("diagnostics-log-stderr")).into_any_element()
            }
            None => note(tr("diagnostics-log-pending"), cx).into_any_element(),
        };
        section(
            tr("diagnostics-section-logs"),
            None,
            group(
                vec![
                    fact(msg("diagnostics-row-daemon"), daemon, cx),
                    fact(
                        msg("diagnostics-row-this-app"),
                        v_flex().gap_1().child(APP_LOG).child(command_chip(
                            "app-log-command",
                            APP_LOG_COMMAND,
                            cx,
                        )),
                        cx,
                    ),
                ],
                cx,
            ),
            cx,
        )
    }

    /// "Copy diagnostics", and a word that it worked.
    fn footer(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let copied = self.model.read(cx).copied();
        h_flex()
            .flex_wrap()
            .gap_x_3()
            .gap_y_2()
            .pt_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("copy-diagnostics")
                    .dense()
                    .outline()
                    .icon(if copied {
                        IconName::Check
                    } else {
                        IconName::Copy
                    })
                    .label(msg("diagnostics-copy-diagnostics"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model
                            .update(cx, |model, cx| model.copy_report(now_ms(cx), cx));
                    })),
            )
            .child(
                // Drops under the button when it doesn't fit beside it on
                // one line.
                div().flex_grow_1().min_w_0().child(note(
                    if copied {
                        tr("diagnostics-copied-note")
                    } else {
                        tr("diagnostics-copy-note")
                    },
                    cx,
                )),
            )
    }
}

impl Render for DiagnosticsPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let diagnostics = self.model.read(cx).diagnostics().cloned();
        sections()
            .text_color(cx.theme().foreground)
            .child(self.top(cx))
            .child(self.concierge_section(diagnostics.as_ref(), cx))
            .when_some(diagnostics.as_ref(), |pane, diagnostics| {
                pane.child(Self::claude_section(
                    diagnostics,
                    self.fix(Harness::ClaudeCode, cx),
                    cx,
                ))
                .children(self.model.read(cx).harnesses(cx).iter().map(|check| {
                    Self::optional_harness_section(check, self.fix(check.harness, cx), cx)
                }))
                .child(Self::environment_section(diagnostics, cx))
            })
            .child(self.machine_section(diagnostics.as_ref(), cx))
            .when_some(diagnostics.as_ref(), |pane, diagnostics| {
                pane.child(Self::storage_section(diagnostics, cx))
            })
            .child(Self::logs_section(
                diagnostics.as_ref().map(|diagnostics| &diagnostics.log),
                cx,
            ))
            .child(self.footer(cx))
    }
}

fn storage_label(kind: StorageKind) -> &'static str {
    match kind {
        StorageKind::Database => tr("diagnostics-storage-database"),
        StorageKind::Projects => tr("diagnostics-storage-projects"),
        StorageKind::Scratch => tr("diagnostics-storage-scratch"),
    }
}
