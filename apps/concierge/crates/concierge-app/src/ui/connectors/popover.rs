//! The Task's Connectors, in its context line under the composer: how many
//! this Task gets, a plug and the count on a quiet button that opens the
//! list upward, where each can follow the default or get its own setting
//! for this Task alone.

use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, App, Entity, FontWeight, IntoElement as _, ParentElement as _, Styled as _, Window,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{CONNECTORS_GLYPH, ConnectorList, scrolling_list};
use crate::model::connectors::{allowed_count, count_label, task_note};
use crate::model::harness::connectors_tooltip;
use crate::model::selection::SettingsSection;
use crate::state::connectors::ConnectorsModel;
use crate::ui::parts::quiet;
use crate::ui::settings::parts::note;

/// How wide the panel is.
const PANEL_WIDTH: f32 = 480.;

/// How tall the list gets before it scrolls, the window allowing.
const LIST_HEIGHT: f32 = 600.;

/// What the panel leaves free of the window besides the list: its own
/// heading and padding, the title band, and the composer the button sits
/// under.
const WINDOW_ROOM: f32 = 240.;

/// The button and its panel, once the daemon has said which Connectors
/// the Task gets. `open` is whether the panel shows; `on_open_change`
/// hears the user open or close it.
pub(crate) fn connectors_popover(
    model: &Entity<ConnectorsModel>,
    list: &Entity<ConnectorList>,
    harness: Harness,
    open: bool,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Option<Popover> {
    let report = model.read(cx).shown()?;
    // The count alone, beside the plug, so the line stays short; the
    // tooltip says what it counts.
    let count = allowed_count(&report);
    let (list, app) = (list.clone(), model.read(cx).app().clone());
    Some(
        Popover::new("task-connectors")
            .anchor(Anchor::BottomLeft)
            .open(open)
            .on_open_change(on_open_change)
            .trigger(
                quiet(Button::new("task-connectors-button"), cx)
                    .dense()
                    .icon(CONNECTORS_GLYPH)
                    .label(count.to_string())
                    .tip(connectors_tooltip(&count_label(count), harness)),
            )
            .content(move |_, window, cx| {
                let most = px(LIST_HEIGHT)
                    .min(window.viewport_size().height - px(WINDOW_ROOM))
                    .max(px(120.));
                let app = app.clone();
                v_flex()
                    .w(px(PANEL_WIDTH))
                    .gap_3()
                    // The title and Defaults on one line, the note wrapping
                    // under both, so nothing runs past the panel's edge.
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_body()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(cx.theme().foreground)
                                            .child("Connectors for this Task"),
                                    )
                                    .child(
                                        Button::new("task-connectors-defaults")
                                            .dense()
                                            .ghost()
                                            .label("Defaults…")
                                            .tip("Open Settings' Connectors section")
                                            .on_click(move |_, _, cx| {
                                                app.update(cx, |app, cx| {
                                                    app.show_settings_section(
                                                        SettingsSection::Connectors,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    ),
                            )
                            .child(note(task_note(harness), cx)),
                    )
                    .child(scrolling_list(
                        "task-connectors-list",
                        most,
                        list.clone().into_any_element(),
                        window,
                        cx,
                    ))
            }),
    )
}
