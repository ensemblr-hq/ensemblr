//! The pieces every list of Connectors is drawn from (ADR 0056): the icon
//! for a Connector's kind, its status dot, the segmented switch that sets
//! it, the warning a Program on this computer or Ensemblr carries, and the
//! list a Project, an Automation or a Task chooses from ([`ConnectorList`]).

mod list;
mod popover;
mod project;

use concierge_core::{ConnectorKind, ConnectorSetting};
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonGroup};
use gpui_component::scroll::{Scrollbar, ScrollbarMode};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, h_flex,
    v_flex,
};

pub(crate) use self::list::{ConnectorList, Place};
pub(crate) use self::popover::connectors_popover;
pub(crate) use self::project::open_project_connectors;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::project::show_project_connectors;
use crate::model::connectors::{SETTINGS, UNSUPPORTED, setting_hint};
use crate::model::diagnostics::status::Tone;
use crate::state::connectors::ConnectorsModel;
use crate::ui::parts::muted;
use crate::ui::settings::parts::{Waiting, alert, waiting};

/// How wide a status dot is.
const DOT_SIZE: f32 = 6.;

/// `list` in a box at most `most` tall that scrolls with the wheel and a
/// scrollbar. The box can't be `overflow_y_scrollbar`: that wraps the
/// scrolled area in a `size_full` one, which an auto-height parent
/// doesn't bound, so the list was clipped at `most` and never scrolled.
/// The box draws the border, so its edges stay put while the rows move
/// under them; the list inside draws only the rules between its rows.
/// `id` keeps the scroll position across frames.
pub(super) fn scrolling_list(
    id: &'static str,
    most: Pixels,
    list: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let scroll = window.use_keyed_state(ElementId::from(id), cx, |_, _| ScrollHandle::new());
    let scroll = scroll.read(cx).clone();
    div()
        .relative()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .overflow_hidden()
        .child(
            div()
                .id(id)
                .max_h(most)
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(list),
        )
        // Shown while there is more, so a list cut by the panel's edge says
        // it goes on.
        .child(Scrollbar::vertical(&scroll).mode(ScrollbarMode::Always))
}

/// What a list says while it has nothing to show yet.
const WAITING: Waiting = Waiting {
    retry: "reload-connectors",
    failed: "Couldn't read the Connectors",
    loading: "Reading the Connectors…",
};

/// The icon for a Connector of `kind`. Its SVG must be one
/// `crate::ui::assets` serves, or the icon draws nothing.
pub(crate) fn kind_icon(kind: ConnectorKind) -> Icon {
    match kind {
        ConnectorKind::OnlineService => Icon::new(Lucide::Cloud),
        ConnectorKind::AppOnThisComputer => Icon::new(Lucide::AppWindow),
        ConnectorKind::ProgramOnThisComputer => Icon::new(IconName::SquareTerminal),
    }
}

/// The glyph of the Task header's Connectors button. Its SVG must be one
/// `crate::ui::assets` serves, or the icon draws nothing.
pub(crate) const CONNECTORS_GLYPH: Lucide = Lucide::Plug;

/// A dot in `tone`'s colour, for a status.
pub(crate) fn status_dot(tone: Tone, cx: &App) -> Div {
    let color = match tone {
        Tone::Good => cx.theme().success,
        Tone::Warning => cx.theme().warning,
        Tone::Danger => cx.theme().danger,
        Tone::Muted => cx.theme().muted_foreground,
    };
    div()
        .size(px(DOT_SIZE))
        .flex_none()
        .rounded_full()
        .bg(color)
}

/// One choice of a segmented switch: its label and its tooltip.
pub(crate) type Choice = (String, &'static str);

/// A segmented switch of `options`, `chosen` checked and raised as the
/// Automation editor's Trigger kinds are. `on_pick` gets the index
/// of the option the user clicked.
pub(crate) fn switch(
    id: SharedString,
    options: Vec<Choice>,
    chosen: Option<usize>,
    disabled: bool,
    on_pick: impl Fn(usize, &mut App) + 'static,
    cx: &App,
) -> ButtonGroup {
    let (tint, ink) = ensemblr_ui::parts::picked_segment(cx);
    ButtonGroup::new(id.clone())
        .outline()
        .disabled(disabled)
        .children(
            options
                .into_iter()
                .enumerate()
                .map(move |(index, (label, hint))| {
                    let picked = chosen == Some(index);
                    Button::new(SharedString::from(format!("{id}-{index}")))
                        .label(label)
                        .tip(hint)
                        .selected(picked)
                        // A check as well as the tint, so the choice
                        // doesn't rest on colour alone.
                        .when(picked, |button| {
                            button.icon(IconName::Check).bg(tint).text_color(ink)
                        })
                }),
        )
        .on_click(move |picked: &Vec<usize>, _, cx| {
            if let Some(index) = picked.first() {
                on_pick(*index, cx);
            }
        })
}

/// The options Allowed, Ask first and Off.
pub(crate) fn setting_options() -> Vec<Choice> {
    SETTINGS
        .iter()
        .map(|setting| (setting.to_string(), setting_hint(*setting)))
        .collect()
}

/// Where `setting` sits among [`SETTINGS`].
pub(crate) fn setting_index(setting: ConnectorSetting) -> Option<usize> {
    SETTINGS.iter().position(|known| *known == setting)
}

/// The line a Program on this computer, or the Ensemblr Connector, that
/// isn't Off carries: `text` after a warning sign, on a faint warning
/// tint, so what it can reach stands apart from the muted lines around it.
pub(crate) fn warning_line(text: &'static str, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .bg(cx.theme().warning.opacity(0.08))
        .text_small()
        // What a Connector can do to the user's files reads in the body's
        // ink, above the muted technical lines around it.
        .text_color(cx.theme().foreground)
        .child(
            div().pt_px().child(
                Icon::new(IconName::TriangleAlert)
                    .xsmall()
                    .text_color(cx.theme().warning),
            ),
        )
        .child(div().flex_1().min_w_0().child(text))
        .into_any_element()
}

/// What a list shows while `model` has no Connectors to show: that the
/// daemon doesn't know them yet, calmly, or what [`waiting`] says.
pub(crate) fn not_shown(model: &gpui::Entity<ConnectorsModel>, cx: &App) -> AnyElement {
    if model.read(cx).is_unsupported() {
        // The way to fix it next to what is wrong, as Diagnostics offers it.
        let app = model.read(cx).app().clone();
        return v_flex()
            .items_start()
            .gap_2()
            .child(alert(
                IconName::Info,
                cx.theme().muted_foreground,
                UNSUPPORTED,
                cx,
            ))
            .child(
                Button::new("connectors-restart-service")
                    .outline()
                    .label("Restart service")
                    .tip("Restarts Concierge's background service, after any running Task")
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| app.restart_daemon(false, cx));
                    }),
            )
            .into_any_element();
    }
    waiting(model, &WAITING, cx)
}

/// A line of muted text, for an empty list.
pub(crate) fn empty(text: &'static str, cx: &App) -> AnyElement {
    div()
        .px_3()
        .py_3()
        .child(muted(text, cx))
        .into_any_element()
}
