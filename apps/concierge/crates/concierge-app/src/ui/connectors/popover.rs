//! The Task's Connectors, in its context line under the composer: how many
//! this Task gets, a plug and the count on a quiet button that opens the
//! list upward, where each can follow the default or get its own setting
//! for this Task alone.

use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{App, Entity, IntoElement as _, Window};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;

use super::{CONNECTORS_GLYPH, ConnectorList};
use crate::model::connectors::{allowed_count, count_label, task_note};
use crate::model::harness::connectors_tooltip;
use crate::model::selection::SettingsSection;
use crate::state::connectors::ConnectorsModel;
use crate::ui::parts::quiet;

/// The button and its panel, once the daemon has said which Connectors
/// the Task gets: its rows in `list`, and Other Connectors in `others`,
/// the panel's footer. `open` is whether the panel shows; `on_open_change`
/// hears the user open or close it. `rising` is the composer's lift: the
/// list takes the room above the composer, which the caller raises the
/// panel into, as Ensemblr's opens.
pub(crate) fn connectors_popover(
    model: &Entity<ConnectorsModel>,
    (list, others): (&Entity<ConnectorList>, &Entity<ConnectorList>),
    harness: Harness,
    open: bool,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    rising: &ensemblr_ui::model_picker::Lift,
    cx: &App,
) -> Option<Popover> {
    let report = model.read(cx).shown()?;
    // The count alone, beside the plug, so the line stays short; the
    // tooltip says what it counts.
    let count = allowed_count(&report);
    let (list, others, app) = (list.clone(), others.clone(), model.read(cx).app().clone());
    let rising = rising.clone();
    let trigger = quiet(Button::new("task-connectors-button"), cx)
        .dense()
        .icon(CONNECTORS_GLYPH)
        .label(count.to_string())
        .tip(connectors_tooltip(&count_label(count), harness));
    let popover = ensemblr_ui::connectors::popover(
        "task-connectors",
        trigger,
        open,
        on_open_change,
        move |window, cx| {
            let app = app.clone();
            let defaults = Button::new("task-connectors-defaults")
                .dense()
                .ghost()
                .label("Defaults…")
                .tip("Open Settings' Connectors section")
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| {
                        app.show_settings_section(SettingsSection::Connectors, cx);
                    });
                })
                .into_any_element();
            ensemblr_ui::connectors::panel(
                "Connectors for this Task",
                Some(defaults),
                task_note(harness),
                ensemblr_ui::connectors::List {
                    id: "task-connectors-list",
                    rows: list.clone().into_any_element(),
                    footer: Some(others.clone().into_any_element()),
                },
                // Clear of the Task's header actions too, now that it can
                // rise from a permission card's top.
                rising
                    .top()
                    .map(|top| top - gpui::px(ensemblr_ui::space::HERO)),
                window,
                cx,
            )
            .into_any_element()
        },
    );
    Some(ensemblr_ui::chrome::overlay(popover, cx))
}
