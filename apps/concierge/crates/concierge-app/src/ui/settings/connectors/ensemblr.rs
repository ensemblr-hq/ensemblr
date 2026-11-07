//! What the Ensemblr Connector's row in Settings shows under its title
//! (ADR 0124), besides what every row does: that it is Off unless the user
//! turns it on, and the Bridge Task picker, with what it means.

use concierge_client::EnsemblrBridge;
use concierge_core::TaskId;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::choices::{Pick, picker};
use super::super::parts::note;
use super::row::RowState;
use crate::model::connectors::ensemblr::{
    BRIDGE_HINT, BRIDGE_LABEL, BRIDGE_PICKER_PROBE, NO_BRIDGE_HINT, NONE_DETAIL, OFF_UNLESS,
    bridge_choices, bridge_shown,
};
use crate::ui::connectors::warning_line;

/// The line that says the Connector is Off until the user turns it on.
pub(super) fn off_line(cx: &App) -> AnyElement {
    note(OFF_UNLESS, cx)
        .debug_selector(|| "ensemblr-off".to_owned())
        .into_any_element()
}

/// The Connector's warning, as a Program's is drawn.
pub(super) fn marked_warning(text: &'static str, cx: &App) -> AnyElement {
    div()
        .debug_selector(|| "ensemblr-warning".to_owned())
        .child(warning_line(text, cx))
        .into_any_element()
}

/// "Messages from Ensemblr go to" and the picker of Tasks, with what the
/// choice means under it.
/// Where Ensemblr's messages go, in one line, while the row is folded; the
/// picker that changes it is under the row's disclosure.
pub(super) fn bridge_summary(
    bridge: &EnsemblrBridge,
    state: &RowState<'_>,
    cx: &App,
) -> AnyElement {
    let app = state.model.read(cx).app().read(cx);
    let line = match bridge.task {
        Some(_) => format!("{BRIDGE_LABEL} {}", bridge_shown(app.tasks(), bridge.task)),
        None => NONE_DETAIL.to_owned(),
    };
    note(line, cx)
        .debug_selector(|| "ensemblr-bridge".to_owned())
        .into_any_element()
}

pub(super) fn bridge_task(bridge: &EnsemblrBridge, state: &RowState<'_>, cx: &App) -> AnyElement {
    let app = state.model.read(cx).app().read(cx);
    let current = bridge.task;
    let choices = bridge_choices(app.tasks(), app.projects(), ensemblr_ui::clock::now_ms(cx));
    let shown = bridge_shown(app.tasks(), current);
    let picks = choices
        .iter()
        .map(|choice| Pick {
            label: choice.label.clone().into(),
            detail: choice.detail.clone().into(),
            checked: choice.task == current,
        })
        .collect();
    let tasks: Vec<Option<TaskId>> = choices.iter().map(|choice| choice.task).collect();
    let model = state.model.downgrade();
    let control = picker(
        "ensemblr-bridge-task",
        shown,
        state.locked,
        picks,
        move |index, _, cx| {
            if let Some(task) = tasks.get(index).copied() {
                let _gone = model.update(cx, |model, cx| model.set_bridge_task(task, cx));
            }
        },
    );
    let hint = if current.is_some() {
        BRIDGE_HINT
    } else {
        NO_BRIDGE_HINT
    };
    // Its own subsection, ruled off from the permission and status above
    // and the tools under it.
    v_flex()
        .debug_selector(|| "ensemblr-bridge".to_owned())
        .mt_1()
        .pt_2()
        .border_t_1()
        .border_color(cx.theme().border)
        .gap_1()
        .child(
            div()
                .text_small()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(cx.theme().foreground)
                .child("Messages"),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_x_2()
                .gap_y_1()
                .child(note(BRIDGE_LABEL, cx).flex_none())
                .child(h_flex().min_w_0().child(control).probe(BRIDGE_PICKER_PROBE)),
        )
        .child(note(hint, cx))
        .into_any_element()
}
