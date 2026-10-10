//! The Diagnostics pane of Settings: the daemon, Claude Code, the `PATH`
//! `claude` gets, what this machine supports, where Concierge keeps its
//! data and logs, and "Copy diagnostics" (ADR 0040).

use concierge_client::report::{Section, daemon_sections, human_bytes, human_duration};
use concierge_client::{Diagnostics, LogSink, StorageKind};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::parts::{alert, code, fact, group, note, section};
use crate::model::diagnostics::{
    APP_LOG, connection_text, data_directory, journal_command, path_entries, restart_text,
};
use crate::model::skew::Restart;
use crate::model::status::Connection;
use crate::state::app::AppState;
use crate::state::diagnostics::DiagnosticsModel;
use crate::ui::parts::now_ms;

/// The pane.
pub(crate) struct DiagnosticsPane {
    model: Entity<DiagnosticsModel>,
    _subscriptions: Vec<Subscription>,
}

impl DiagnosticsPane {
    pub(crate) fn new(model: Entity<DiagnosticsModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify())];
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
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(note(
                        "What Concierge, Claude Code and this machine report right now.",
                        cx,
                    )))
                    .child(
                        Button::new("refresh-diagnostics")
                            .small()
                            .outline()
                            .icon(IconName::RefreshCw)
                            .label("Refresh")
                            .loading(model.is_loading())
                            .disabled(!connected)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.update(cx, DiagnosticsModel::load);
                            })),
                    ),
            )
            .children(model.failed().map(|failed| {
                alert(
                    IconName::CircleAlert,
                    cx.theme().danger,
                    format!("Couldn't read the diagnostics: {failed}"),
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
        let state = if running {
            status_line(cx.theme().success, "Running".to_owned())
        } else {
            status_line(
                cx.theme().danger,
                format!("Not reachable: {}", connection_text(connection)),
            )
        };
        let mut rows = vec![fact("Daemon", state, cx)];
        if let Some(diagnostics) = diagnostics.filter(|_| running) {
            rows.extend([
                fact("Version", diagnostics.version.clone(), cx),
                fact(
                    "Running for",
                    human_duration(now_ms().saturating_sub(diagnostics.started)),
                    cx,
                ),
                fact("Process", format!("pid {}", diagnostics.pid), cx),
                fact(
                    "Socket",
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
            .gap_1p5()
            .px_3()
            .py_2p5()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("restart-daemon")
                            .small()
                            .outline()
                            .icon(IconName::RotateCw)
                            .label("Restart daemon")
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
                                .small()
                                .ghost()
                                .label("Cancel")
                                .on_click(move |_, _, cx| {
                                    cancel.update(cx, AppState::cancel_restart);
                                }),
                        )
                    }),
            )
            .child(note(
                restart_text(&restart, busy).unwrap_or_else(|| {
                    if running {
                        "Waits for working Tasks to finish, as concierge daemon restart does."
                            .to_owned()
                    } else {
                        "Restarts the daemon's systemd user unit.".to_owned()
                    }
                }),
                cx,
            ))
            .into_any_element()
    }

    /// The daemon's own rows for `title`, as the report has them.
    fn report_section(
        title: &'static str,
        sections: &[Section],
        extra: Vec<AnyElement>,
        cx: &App,
    ) -> impl IntoElement {
        let mut rows: Vec<AnyElement> = sections
            .iter()
            .filter(|section| section.title == title)
            .flat_map(|section| section.rows.iter())
            .map(|row| fact(row.label.clone(), row.value.clone(), cx))
            .collect();
        rows.extend(extra);
        section(title, None, group(rows, cx), cx)
    }

    /// The `PATH` `claude` gets, an entry a line.
    fn environment_section(diagnostics: &Diagnostics, cx: &App) -> impl IntoElement {
        let value: AnyElement = match &diagnostics.path {
            Some(path) => v_flex()
                .gap_0p5()
                .children(
                    path_entries(path)
                        .into_iter()
                        .map(|entry| code(entry.to_owned(), cx)),
                )
                .into_any_element(),
            None => note("The daemon's own: it found no login shell PATH.", cx).into_any_element(),
        };
        section(
            "Environment",
            Some("Concierge hands claude your login shell's PATH and no other variable."),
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
                let size = usage
                    .bytes
                    .map_or_else(|| "couldn't measure".to_owned(), human_bytes);
                fact(
                    storage_label(usage.kind),
                    v_flex()
                        .gap_0p5()
                        .child(code(usage.path.display().to_string(), cx))
                        .child(note(size, cx)),
                    cx,
                )
            })
            .collect();
        if let Some(folder) = data_directory(diagnostics) {
            rows.push(
                h_flex()
                    .px_3()
                    .py_2p5()
                    .child(
                        Button::new("open-data-folder")
                            .small()
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label("Open folder")
                            .tooltip(folder.display().to_string())
                            .on_click(move |_, _, cx| cx.open_with_system(&folder)),
                    )
                    .into_any_element(),
            );
        }
        section("Storage", None, group(rows, cx), cx)
    }

    /// Where the daemon's log and the app's go.
    fn logs_section(log: Option<&LogSink>, cx: &App) -> impl IntoElement {
        let daemon: AnyElement = match log.map(|log| (log, journal_command(log))) {
            Some((_, Some(command))) => h_flex()
                .gap_1()
                .child(code(command.clone(), cx))
                .child(
                    Button::new("copy-journal-command")
                        .xsmall()
                        .ghost()
                        .icon(IconName::Copy)
                        .tooltip("Copy the command")
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(command.clone()));
                        }),
                )
                .into_any_element(),
            Some((LogSink::Stderr | LogSink::Journal { .. }, None)) => {
                SharedString::from("Standard error of whoever started it.").into_any_element()
            }
            None => note("Shown once the daemon answers.", cx).into_any_element(),
        };
        section(
            "Logs",
            None,
            group(
                vec![fact("Daemon", daemon, cx), fact("This app", APP_LOG, cx)],
                cx,
            ),
            cx,
        )
    }

    /// "Copy diagnostics", and a word that it worked.
    fn footer(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let copied = self.model.read(cx).copied();
        h_flex()
            .gap_3()
            .pt_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("copy-diagnostics")
                    .small()
                    .outline()
                    .icon(IconName::Copy)
                    .label("Copy diagnostics")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model
                            .update(cx, |model, cx| model.copy_report(now_ms(), cx));
                    })),
            )
            .child(note(
                if copied {
                    "Copied. Secrets and environment values other than PATH are left out."
                } else {
                    "For a bug report. Secrets and environment values other than PATH are left out."
                },
                cx,
            ))
    }
}

impl Render for DiagnosticsPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let diagnostics = model.diagnostics().cloned();
        let facts = model.app_facts(cx);
        let sections = diagnostics
            .as_ref()
            .map(|diagnostics| daemon_sections(diagnostics, now_ms()))
            .unwrap_or_default();
        let machine_extra = vec![
            fact("GlobalShortcuts portal", facts.portal, cx),
            fact("Layer shell", facts.layer_shell, cx),
            fact("Display server", facts.display, cx),
        ];
        v_flex()
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .child(self.top(cx))
            .child(self.concierge_section(diagnostics.as_ref(), cx))
            .when_some(diagnostics.as_ref(), |pane, diagnostics| {
                pane.child(Self::report_section(
                    "Claude Code",
                    &sections,
                    Vec::new(),
                    cx,
                ))
                .child(Self::environment_section(diagnostics, cx))
            })
            .child(Self::report_section(
                "This machine",
                &sections,
                machine_extra,
                cx,
            ))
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

/// A coloured dot and `text`.
fn status_line(color: gpui::Hsla, text: String) -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(div().size(px(7.)).flex_none().rounded_full().bg(color))
        .child(text)
}

const fn storage_label(kind: StorageKind) -> &'static str {
    match kind {
        StorageKind::Database => "Database",
        StorageKind::Projects => "Projects",
        StorageKind::Scratch => "Scratch",
    }
}
