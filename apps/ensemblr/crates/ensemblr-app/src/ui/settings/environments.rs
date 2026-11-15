//! The Environments pane (phase 19 §7.1): this computer and each one the app
//! reaches over SSH, with how each stands, its version and addresses, and
//! Reconnect, Show log, Edit and Remove. "Add Environment…" opens the dialog.

use std::collections::BTreeMap;

use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, card, code, note, section_with_action, sections};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex, v_flex};

use super::pane::PaneContext;
use crate::state::app::AppState;
use crate::state::environments::Slot;
use crate::state::environments::list::{Row, RowState};
use crate::strings::environments as words;
use crate::ui::environments::add;

/// How many lines of an Environment's log Show log asks for.
const LOG_LINES: u16 = 40;

pub(super) fn pane(context: &PaneContext, _: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    cx.new(|cx| EnvironmentsPane::new(app, cx)).into()
}

/// A log the user opened.
enum Log {
    /// Asked for; nothing yet.
    Asking,
    /// The last lines.
    Lines(Vec<String>),
}

struct EnvironmentsPane {
    app: Entity<AppState>,
    logs: BTreeMap<Slot, Log>,
    _app: Subscription,
}

impl EnvironmentsPane {
    fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        Self {
            app,
            logs: BTreeMap::new(),
            _app: subscription,
        }
    }

    fn toggle_log(&mut self, row: &Row, cx: &mut Context<'_, Self>) {
        if self.logs.remove(&row.slot).is_some() {
            cx.notify();
            return;
        }
        // An Environment that doesn't answer has what its last dial said.
        let (client, ssh) = {
            let app = self.app.read(cx);
            (app.client_in(row.slot), app.ssh_places())
        };
        let (Some(client), Some(ssh)) = (client, ssh) else {
            self.logs.insert(row.slot, Log::Lines(row.log.clone()));
            cx.notify();
            return;
        };
        self.logs.insert(row.slot, Log::Asking);
        let slot = row.slot;
        let running = ssh.io.run(async move { client.log_tail(LOG_LINES).await });
        cx.spawn(async move |this, cx| {
            let lines = match running.await {
                Some(Ok((lines, _))) => lines,
                _ => Vec::new(),
            };
            let _gone = this.update(cx, |this, cx| {
                if let Some(log) = this.logs.get_mut(&slot) {
                    *log = Log::Lines(lines);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn chip(row: &Row, cx: &App) -> AnyElement {
        let hues = ensemblr_ui::theme::hues(cx);
        let (text, ink): (SharedString, Hsla) = match &row.state {
            RowState::Ready => (words::STATE_READY.into(), hues.finished_text),
            RowState::Connecting => (words::STATE_CONNECTING.into(), cx.theme().muted_foreground),
            RowState::Unreachable => (words::STATE_UNREACHABLE.into(), hues.failed_text),
            RowState::Incompatible => (words::STATE_UPDATE.into(), hues.attention_text),
            RowState::Duplicate(of) => (
                words::state_duplicate(of).into(),
                cx.theme().muted_foreground,
            ),
        };
        div()
            .flex_none()
            .px_2()
            .py_1()
            .rounded_full()
            .text_small()
            .bg(ink.opacity(0.12))
            .text_color(ink)
            .child(text)
            .into_any_element()
    }

    fn facts(row: &Row, cx: &App) -> Option<AnyElement> {
        let mut parts = Vec::new();
        if let Some(version) = &row.version {
            parts.push(format!("{} {version}", words::FACT_VERSION));
        }
        if !row.addresses.is_empty() {
            parts.push(format!(
                "{} {}",
                words::FACT_ADDRESSES,
                row.addresses.join(", ")
            ));
        }
        (!parts.is_empty()).then(|| note(parts.join(" · "), cx).into_any_element())
    }

    fn actions(&self, row: &Row, cx: &mut Context<'_, Self>) -> gpui::Div {
        let slot = row.slot;
        let id = |name: &str| SharedString::from(format!("environment-{name}-{slot:?}"));
        let log_open = self.logs.contains_key(&slot);
        let reconnect = Button::new(id("reconnect"))
            .dense()
            .outline()
            .label(words::RECONNECT)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app
                    .update(cx, |app, cx| app.reconnect_environment(slot, cx));
            }));
        let show_log = Button::new(id("log"))
            .dense()
            .ghost()
            .label(if log_open {
                words::HIDE_LOG
            } else {
                words::SHOW_LOG
            })
            .on_click({
                let row = row.clone();
                cx.listener(move |this, _, _, cx| this.toggle_log(&row, cx))
            });
        let saved = match slot {
            Slot::Own => None,
            Slot::Other(index) => Some(index),
        };
        h_flex()
            .gap_2()
            .flex_wrap()
            .child(reconnect)
            .child(show_log)
            .children(saved.map(|index| {
                Button::new(id("edit"))
                    .dense()
                    .ghost()
                    .label(words::EDIT)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let entry = this.app.read(cx).saved_environments().get(index).cloned();
                        if let Some(entry) = entry {
                            let _view = add::open(&this.app, Some((index, entry)), window, cx);
                        }
                    }))
            }))
            .children(saved.map(|index| {
                let name = row.name.clone();
                Button::new(id("remove"))
                    .dense()
                    .ghost()
                    .label(words::REMOVE)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        confirm_remove(&this.app, index, &name, window, cx);
                    }))
            }))
    }

    fn card(&self, row: &Row, cx: &mut Context<'_, Self>) -> AnyElement {
        let hues = ensemblr_ui::theme::hues(cx);
        let greyed = matches!(row.state, RowState::Unreachable | RowState::Duplicate(_));
        let name_ink = if greyed {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        };
        let problem = row
            .message
            .as_ref()
            .filter(|_| matches!(row.state, RowState::Unreachable | RowState::Incompatible));
        let ink = if row.state == RowState::Incompatible {
            hues.attention
        } else {
            hues.failed
        };
        let log = self.logs.get(&row.slot).map(|log| match log {
            Log::Asking => note(words::CONNECTING, cx).into_any_element(),
            Log::Lines(lines) if lines.is_empty() => note(words::LOG_EMPTY, cx).into_any_element(),
            Log::Lines(lines) => code(lines.join("\n"), cx)
                .p_3()
                .rounded_lg()
                .bg(cx.theme().muted)
                .into_any_element(),
        });
        card(
            v_flex()
                .debug_selector({
                    let slot = row.slot;
                    move || format!("environment-row-{slot:?}")
                })
                .gap_3()
                .p_4()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            Icon::new(if row.own {
                                IconName::HardDrive
                            } else {
                                IconName::Globe
                            })
                            .text_color(name_ink),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_section()
                                        .text_color(name_ink)
                                        .truncate()
                                        .child(row.name.clone()),
                                )
                                .child(
                                    code(row.route.clone(), cx)
                                        .text_color(cx.theme().muted_foreground)
                                        .truncate(),
                                ),
                        )
                        .child(Self::chip(row, cx)),
                )
                .children(problem.map(|text| alert(IconName::TriangleAlert, ink, text.clone(), cx)))
                .children(row.detail.as_ref().map(|detail| {
                    code(detail.clone(), cx)
                        .p_3()
                        .rounded_lg()
                        .bg(cx.theme().muted)
                        .text_color(cx.theme().muted_foreground)
                }))
                .children(Self::facts(row, cx))
                .child(self.actions(row, cx))
                .children(log),
            cx,
        )
        .into_any_element()
    }
}

/// Asks before removing the entry at `index`.
fn confirm_remove(
    app: &Entity<AppState>,
    index: usize,
    name: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let (app, title) = (app.clone(), words::remove_title(name));
    dialog::open(
        Kind::Confirm,
        Size::Small,
        window,
        cx,
        move |dialog, _, _| {
            let app = app.clone();
            let remove = Button::new("environment-remove-ok")
                .dense()
                .danger()
                .label(words::REMOVE_OK)
                .on_click(move |_, window, cx| {
                    app.update(cx, |app, cx| app.remove_environment(index, cx));
                    window.close_dialog(cx);
                });
            (
                title.clone().into(),
                dialog
                    .child(div().text_body().child(words::REMOVE_BODY))
                    .footer(dialog::footer(words::CANCEL, remove, false)),
            )
        },
    );
}

impl Render for EnvironmentsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let rows = self.app.read(cx).environment_rows();
        let alone = rows.len() == 1;
        let add = Button::new("environment-add")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(words::ADD)
            .tip(words::ADD_TIP)
            .on_click(cx.listener(|this, _, window, cx| {
                let _view = add::open(&this.app, None, window, cx);
            }));
        let cards: Vec<AnyElement> = rows.iter().map(|row| self.card(row, cx)).collect();
        sections().child(section_with_action(
            words::LIST_TITLE,
            None,
            add.into_any_element(),
            v_flex().gap_3().children(cards).when(alone, |column| {
                column.child(div().px(px(16.)).child(note(words::NONE_ADDED, cx)))
            }),
            cx,
        ))
    }
}
