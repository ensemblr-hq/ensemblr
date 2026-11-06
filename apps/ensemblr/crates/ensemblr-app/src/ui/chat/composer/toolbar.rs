//! The row under the field: attach, the model and thinking picker (ghost
//! buttons with a chevron, DL §4.1), the send key's hint, the context
//! gauge and its popover, the preview toggle, Stop while a turn runs, and
//! Send, whose tooltip says what a plain click does now.

use ensemblr_core::ThinkingLevel;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::followup::SendHow;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, Context, DismissEvent, Div, Entity, Focusable as _, FontFeatures, FontWeight,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::Selectable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::popover::Popover;
use gpui_component::progress::ProgressCircle;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::{ComposerView, Gauge};
use crate::command::chat::AttachFile;
use crate::model::chat::composer::{fullness, pickable};
use crate::state::chat::composer::ComposerState;
use crate::strings::chat::composer as words;

/// The gauge's ring.
const RING: f32 = 15.;

/// The gauge's popover's width.
const GAUGE_WIDTH: f32 = 260.;

/// The picker's menu's width.
const PICKER_WIDTH: f32 = 260.;

/// How much of the secondary grey a model another Harness runs keeps.
const DISABLED: f32 = 0.6;

impl ComposerView {
    /// The row of buttons.
    pub(super) fn toolbar(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let _ = window;
        let state = self.state.read(cx);
        let empty = self.input.read(cx).value().trim().is_empty() && state.tray().is_empty();
        let locked = state.plan_waits(cx);
        let can_send = !empty && !locked && !state.is_sending() && !state.any_storing();
        let disposition = self
            .facts
            .disposition
            .unwrap_or(ensemblr_core::followup::Disposition::Start);
        h_flex()
            .w_full()
            .flex_wrap()
            .gap_x_1()
            .gap_y_1()
            // Three groups apart: what goes in (attachments), how it runs
            // (model and modes), and sending.
            .child(
                h_flex()
                    .min_w_0()
                    .gap_3()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                        Button::new("composer-attach")
                            .ghost()
                            .dense()
                            .icon(Icon::new(gpui::assets::IconName::Paperclip))
                            .tip(words::ATTACH)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(AttachFile), cx);
                            }),
                    )
                    .children(crate::ui::agent::files::attach_button(&self.state, cx)),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(self.picker_button(cx))
                            .children(crate::ui::agent::modes::toggles(&self.state, cx)),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .ml_auto()
                    .gap_1()
                    .when_some(self.facts.gauge.clone(), |row, gauge| {
                        row.child(self.gauge(gauge, cx))
                    })
                    .child(
                        Button::new("composer-preview-toggle")
                            .ghost()
                            .dense()
                            .icon(IconName::Eye)
                            .label(words::PREVIEW_LABEL)
                            .selected(self.preview.is_some())
                            .tip(if self.preview.is_some() {
                                words::PREVIEW_OFF
                            } else {
                                words::PREVIEW
                            })
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_preview(window, cx)),
                            ),
                    )
                    .when(self.facts.running, |row| {
                        let stopping = self.state.clone();
                        row.child(
                            Button::new("composer-stop")
                                .ml_2()
                                .dense()
                                .outline()
                                .icon(IconName::Square)
                                .label(words::STOP)
                                .tip(words::STOP_TOOLTIP)
                                .on_click(move |_, _, cx| stopping.update(cx, ComposerState::stop)),
                        )
                    })
                    .child(
                        Button::new("composer-send")
                            // Sending sits apart from the utilities.
                            .when(!self.facts.running, gpui::Styled::ml_2)
                            .dense()
                            .primary()
                            .icon(IconName::ArrowUp)
                            .label(words::SEND)
                            // The keys live here, not in the toolbar's own line.
                            .tip(if locked {
                                crate::strings::agent::modes::LOCKED.to_owned()
                            } else {
                                format!(
                                    "{} · {}",
                                    words::send_does(disposition),
                                    words::send_hint(self.facts.send_with)
                                )
                            })
                            .loading(state.is_sending())
                            .disabled(!can_send)
                            .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                                // Shift-click is Send now (the plan's §1.5).
                                let how = if event.modifiers().shift {
                                    SendHow::Steer
                                } else {
                                    SendHow::Auto
                                };
                                this.send(how, window, cx);
                            })),
                    ),
            )
    }

    /// The model and level the tab runs on, which opens the picker.
    fn picker_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let (model, level) = state.model(cx);
        let label = picker_label(state.catalogue(), model.as_deref(), level);
        let open = self.picker.clone();
        Popover::new("composer-picker")
            .appearance(false)
            .overlay_closable(false)
            .anchor(Anchor::BottomLeft)
            .trigger(
                Button::new("composer-picker-button")
                    .ghost()
                    .dense()
                    .label(label)
                    .dropdown_caret(true)
                    .tip(words::PICK_MODEL)
                    .probe("composer-picker-button"),
            )
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_picker(window, cx);
                } else if this.picker.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(open, |popover, menu| {
                popover
                    .content(move |_, _, _| div().probe("composer-picker-menu").child(menu.clone()))
            })
    }

    /// Opens the model picker: the catalogue by provider, each model's
    /// levels in a submenu, other Harnesses' models disabled once the
    /// Session has sent.
    pub(super) fn open_picker(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.state.clone();
        let pinned = self.facts.pinned;
        let catalogue = state.read(cx).catalogue().cloned().unwrap_or_default();
        let (current, level) = state.read(cx).model(cx);
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            picker_menu(
                menu,
                &catalogue,
                pinned,
                current.as_deref(),
                level,
                &state,
                window,
                cx,
            )
        });
        cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
            this.picker = None;
            this.focus(window, cx);
            cx.notify();
        })
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        self.picker = Some(menu);
        cx.notify();
    }

    /// The gauge: a ring that fills with the context window, an outline
    /// when it was never measured, and its popover.
    fn gauge(&self, gauge: Gauge, cx: &Context<'_, Self>) -> impl IntoElement {
        let share = gauge.usage.map(fullness);
        let percent = share.map(percent);
        let muted = cx.theme().muted_foreground;
        let ring = div()
            .relative()
            .size(px(RING))
            .child(
                ProgressCircle::new("composer-gauge-track")
                    .value(100.)
                    .color(muted.opacity(if share.is_some() { 0.18 } else { 0.45 }))
                    .absolute()
                    .size(px(RING)),
            )
            .when_some(share, |ring, share| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a share from 0 to 1, as a percent"
                )]
                let value = (share * 100.) as f32;
                ring.child(
                    ProgressCircle::new("composer-gauge-fill")
                        .value(value)
                        .color(cx.theme().foreground)
                        .accessibility_label(words::gauge(percent))
                        .absolute()
                        .size(px(RING)),
                )
            });
        Popover::new("composer-gauge")
            .anchor(Anchor::BottomRight)
            .trigger(
                Button::new("composer-gauge-button")
                    .ghost()
                    .dense()
                    .compact()
                    .tip(words::gauge(percent))
                    .child(ring),
            )
            .open(self.gauge_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.gauge_open = *open;
                cx.notify();
            }))
            .content(move |_, _, cx| gauge_panel(&gauge, cx))
    }
}

/// The picker's label: the model's name and level.
fn picker_label(
    catalogue: Option<&Catalogue>,
    model: Option<&str>,
    level: Option<ThinkingLevel>,
) -> SharedString {
    let entry = catalogue.and_then(|catalogue| find(catalogue, model));
    let name = entry.map_or_else(
        || model.map_or(words::DEFAULT_MODEL, |model| model).to_owned(),
        |entry| entry.display_name.clone(),
    );
    let level = level.or_else(|| entry.and_then(|entry| entry.default_level));
    match level {
        Some(level) => format!("{name} · {}", words::level(level)).into(),
        None => name.into(),
    }
}

/// The catalogue's entry for `model`, or its default for `None`.
fn find<'a>(catalogue: &'a Catalogue, model: Option<&str>) -> Option<&'a ModelEntry> {
    catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .find(|entry| model.map_or(entry.is_default, |model| entry.id == model))
}

/// The picker's menu.
#[expect(
    clippy::too_many_arguments,
    reason = "the menu's builder takes what the picker shows"
)]
fn picker_menu(
    menu: PopupMenu,
    catalogue: &Catalogue,
    pinned: Option<ensemblr_core::HarnessId>,
    current: Option<&str>,
    level: Option<ThinkingLevel>,
    state: &Entity<ComposerState>,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let mut menu = menu
        .min_w(px(PICKER_WIDTH))
        .max_w(px(PICKER_WIDTH))
        .scrollable(true);
    if catalogue.groups.is_empty() {
        return menu.item(PopupMenuItem::label(words::NO_MODELS));
    }
    let current = find(catalogue, current).map(|entry| entry.id.clone());
    for (at, group) in catalogue.groups.iter().enumerate() {
        if at > 0 {
            menu = menu.separator();
        }
        menu = menu.label(group.provider.clone());
        for entry in &group.models {
            let checked = current.as_deref() == Some(entry.id.as_str());
            menu = model_row(
                menu,
                entry,
                checked,
                level,
                pickable(entry, pinned),
                state,
                window,
                cx,
            );
        }
        if group.models.iter().any(|entry| !pickable(entry, pinned)) {
            let why = SharedString::from(words::other_harness(&group.provider));
            menu = menu.item(
                PopupMenuItem::element(move |_, cx| {
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(why.clone())
                })
                .icon(Icon::empty())
                .disabled(true),
            );
        }
    }
    menu
}

/// One model: a submenu of its levels, or the model itself when it has
/// none; disabled when another Harness runs it than the Session's.
#[expect(clippy::too_many_arguments, reason = "one row of the picker's menu")]
fn model_row(
    menu: PopupMenu,
    entry: &ModelEntry,
    checked: bool,
    level: Option<ThinkingLevel>,
    pickable: bool,
    state: &Entity<ComposerState>,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let check = if checked {
        Icon::new(IconName::Check)
    } else {
        Icon::empty()
    };
    if !pickable {
        // The menu's own disabled grey is the secondary text's, too close
        // to ink to read as unavailable.
        let name = SharedString::from(entry.display_name.clone());
        return menu.item(
            PopupMenuItem::element(move |_, cx| {
                div()
                    .text_color(cx.theme().muted_foreground.opacity(DISABLED))
                    .child(name.clone())
            })
            .icon(Icon::empty())
            .disabled(true),
        );
    }
    if entry.levels.is_empty() {
        let (entry, state) = (entry.clone(), state.clone());
        return menu.item(
            PopupMenuItem::new(entry.display_name.clone())
                .icon(check)
                .on_click(move |_, _, cx| {
                    state.update(cx, |state, cx| state.pick_model(&entry, None, cx));
                }),
        );
    }
    let (entry, state) = (entry.clone(), state.clone());
    let name = entry.display_name.clone();
    menu.submenu_with_icon(Some(check), name, window, cx, move |menu, _, _| {
        let running = checked.then_some(level.or(entry.default_level)).flatten();
        let menu = menu.min_w(px(180.)).label(words::THINKING);
        entry.levels.iter().fold(menu, |menu, offered| {
            let (entry, state, offered) = (entry.clone(), state.clone(), *offered);
            let mut label = words::level(offered).to_owned();
            if entry.default_level == Some(offered) {
                label = format!("{label} ({})", words::DEFAULT_LEVEL.to_lowercase());
            }
            menu.item(
                PopupMenuItem::new(label)
                    .checked(running == Some(offered))
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| state.pick_model(&entry, Some(offered), cx));
                    }),
            )
        })
    })
}

/// The gauge's popover: tokens used of the window, the share, each plan
/// window, the cost so far.
fn gauge_panel(gauge: &Gauge, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let share = gauge.usage.map(fullness);
    let header = h_flex()
        .justify_between()
        .gap_3()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(words::CONTEXT),
        )
        .child(
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(muted)
                .child(gauge.usage.map_or_else(
                    || words::NOT_MEASURED.to_owned(),
                    |usage| words::tokens(usage.used, usage.window),
                )),
        );
    let plan = gauge.plan.as_ref().map(|plan| {
        v_flex()
            .gap_1()
            .pt_1()
            .child(
                div()
                    .text_small()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child(words::PLAN),
            )
            .children(plan.windows.iter().map(|window| {
                h_flex()
                    .justify_between()
                    .text_small()
                    .text_color(cx.theme().foreground)
                    .child(window.window.clone())
                    .child(
                        div()
                            .font_features(FontFeatures(std::sync::Arc::new(vec![(
                                "tnum".into(),
                                1,
                            )])))
                            .child(words::plan_percent(window.percent)),
                    )
            }))
    });
    v_flex()
        .w(px(GAUGE_WIDTH))
        .gap_2()
        .child(header)
        .when_some(share, |panel, share| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a share from 0 to 1, as a percent"
            )]
            let value = (share * 100.) as f32;
            panel
                .child(
                    gpui_component::progress::Progress::new("composer-gauge-bar")
                        .value(value)
                        .color(cx.theme().foreground),
                )
                .child(
                    div()
                        .text_small()
                        .text_color(muted)
                        .child(words::percent_used(percent(share))),
                )
        })
        .children(plan)
        .when_some(gauge.cost, |panel, cost| {
            panel.child(
                div()
                    .text_small()
                    .text_color(muted)
                    .child(words::cost(cost)),
            )
        })
}

/// A share from 0 to 1 as a whole percent.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share from 0 to 1, as a whole percent"
)]
fn percent(share: f64) -> u8 {
    (share * 100.).round().clamp(0., 100.) as u8
}
