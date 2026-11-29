//! A setting's row (phase 15 §1.1, §3.3, Builder C): Concierge's row from
//! `ensemblr_ui::settings_parts`, with the badge that says where its value
//! comes from, its control off and why (managed, inert, the file doesn't
//! parse), the failure under it, and a spinner after 300 ms while a change
//! is on its way. Every pane builds its rows with [`setting_row`], the
//! Repository panes (A) too. `form` lays a pane's groups out from the
//! config, one control per kind of setting.

pub(crate) mod form;

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, App, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};

use crate::model::settings::rows::RowModel;
pub(crate) use crate::model::settings::rows::{Badge, Off};
use crate::strings::settings_rows as words;

/// A row's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RowState {
    /// Its badge.
    pub(crate) badge: Option<Badge>,
    /// Why its control is off.
    pub(crate) off: Option<Off>,
    /// What went wrong with it: an ignored value, a refused change.
    pub(crate) problem: Option<SharedString>,
    /// A change is on its way.
    pub(crate) pending: bool,
    /// The value is another Environment's, so its `config.json` isn't this
    /// computer's to open.
    pub(crate) elsewhere: bool,
}

impl RowState {
    /// `row`'s state, with `refused`, why its last change was refused, or
    /// else what the file's value got wrong.
    pub(crate) fn of(row: &RowModel, refused: Option<&str>) -> Self {
        Self {
            badge: row.badge,
            off: row.off,
            problem: refused
                .map(|refused| SharedString::from(refused.to_owned()))
                .or_else(|| words::diagnostic(row).map(SharedString::from)),
            pending: row.pending,
            elsewhere: false,
        }
    }
}

/// One setting's row: `label` and `description` beside `control`, as
/// `state` says.
pub(crate) fn setting_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    state: &RowState,
    cx: &App,
) -> AnyElement {
    setting_row_over(label, description, control, state, None, cx)
}

/// [`setting_row`] with `extra` under its words, inside the row's own
/// padding, so the row keeps one rhythm whatever it says below.
pub(crate) fn setting_row_over(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    state: &RowState,
    extra: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let problem = state
        .problem
        .clone()
        .map(|problem| problem_line(problem, state.elsewhere, cx));
    let below = match (problem, extra) {
        (None, None) => None,
        (problem, extra) => Some(
            gpui_component::v_flex()
                .gap_1()
                .children(problem)
                .children(extra)
                .into_any_element(),
        ),
    };
    let control = side(control, state, cx);
    let label = label.into();
    // config.json is a fact about the value, not a control: a muted mark
    // after the label, named in its tooltip.
    let mark = (state.badge == Some(Badge::Config)).then(|| config_mark(&label, cx));
    settings_parts::marked_row(
        label,
        mark,
        description,
        control,
        below,
        state.off.is_none(),
        cx,
    )
}

/// The right of a row: its spinner and badge before `control`, which says
/// why it's off in a tooltip. An inert setting shows no control at all, only
/// that it isn't available: a switch that looks on but does nothing would
/// contradict the words beside it.
fn side(control: AnyElement, state: &RowState, cx: &App) -> AnyElement {
    let inert = state.off == Some(Off::Inert);
    let control = h_flex()
        .flex_none()
        .gap_2()
        .when(state.pending, |side| {
            side.child(Spinner::new().small().color(cx.theme().muted_foreground))
        })
        .when_some(
            state.badge.filter(|badge| *badge != Badge::Config),
            |side, badge| side.child(badge_pill(badge, cx)),
        )
        .map(|side| {
            if inert {
                side.child(
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::INERT),
                )
            } else {
                side.child(control)
            }
        });
    match state.off {
        Some(off) => div()
            .id(SharedString::from(format!("off-{}", words::off(off))))
            .tip(words::off(off))
            .child(control)
            .into_any_element(),
        None => control.into_any_element(),
    }
}

/// A heading over a setting's own box (radios): `title` set as a section's
/// title (`strong`) or a row's label, its line under it, and the row's
/// spinner, inert mark and badge on the right. The words line up with the
/// sections' titles.
pub(crate) fn heading(
    title: &'static str,
    line: Option<&'static str>,
    strong: bool,
    state: &RowState,
    cx: &App,
) -> AnyElement {
    let muted = state.off.is_some();
    // Inset as a section's heading is, to the rows' words.
    h_flex()
        .items_start()
        .px_4()
        .gap_4()
        .child(
            gpui_component::v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex()
                        .gap(px(ensemblr_ui::space::TIGHT))
                        .child(
                            div()
                                .map(|title| {
                                    if strong {
                                        title.text_section()
                                    } else {
                                        title.text_body().font_weight(FontWeight::MEDIUM)
                                    }
                                })
                                .when(muted, |title| title.text_color(cx.theme().muted_foreground))
                                .child(title),
                        )
                        .when(state.badge == Some(Badge::Config), |line| {
                            line.child(config_mark(&SharedString::from(title), cx))
                        }),
                )
                .children(line.map(|line| settings_parts::note(line, cx))),
        )
        .child(side(div().into_any_element(), state, cx))
        .into_any_element()
}

/// What went wrong with a row: the failed mark and one sentence, in the
/// failed colour, with Open config.json for a value this computer's file
/// got wrong. The mark stays with its sentence; only the button drops to a
/// line of its own when the sentence runs long.
fn problem_line(problem: SharedString, elsewhere: bool, cx: &App) -> AnyElement {
    let failed = ensemblr_ui::theme::hues(cx).failed_text;
    h_flex()
        .debug_selector(|| "row-problem".to_owned())
        .flex_wrap()
        .gap_x_2()
        .gap_y_1()
        .items_center()
        .child(
            h_flex()
                .min_w_0()
                .gap_2()
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .xsmall()
                        .flex_none()
                        .text_color(failed),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_small()
                        .text_color(failed)
                        .child(problem),
                ),
        )
        .when(!elsewhere, |line| {
            line.child(
                // The same small bordered button the unparseable file's
                // banner offers.
                Button::new("row-open-config")
                    .outline()
                    .dense()
                    .label(words::OPEN_CONFIG)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(
                            crate::command::settings::OpenConfigFile.boxed_clone(),
                            cx,
                        );
                    }),
            )
        })
        .into_any_element()
}

/// The mark after a label whose value config.json sets.
fn config_mark(label: &SharedString, cx: &App) -> AnyElement {
    settings_parts::file_mark(format!("config-mark-{label}"), words::SET_IN_CONFIG, cx)
}

/// Where a value comes from, as a 20 px pill on the neutral fill.
pub(crate) fn badge_pill(badge: Badge, cx: &App) -> AnyElement {
    let icon = (badge == Badge::Locked).then(|| Icon::default().data(super::nav::icons::LOCK));
    pill(icon, words::badge(badge), cx)
}

/// A neutral pill: `icon` then `text`.
fn pill(icon: Option<Icon>, text: &'static str, cx: &App) -> AnyElement {
    let ink = cx.theme().muted_foreground;
    ensemblr_ui::pill::frame(ensemblr_ui::pill::Tone::Neutral, cx)
        .children(icon.map(|icon| icon.size(px(12.)).text_color(ink)))
        .child(text)
        .into_any_element()
}

/// What the scenes reach inside Settings: a pane's starting state and the
/// root's confirmation.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod scenes {
    pub(crate) use super::super::confirm_root::open as open_root_confirm;
    pub(crate) use super::super::harnesses::StartTab;
    pub(crate) use super::super::models::{StartAdvanced, StartFilter};
}
