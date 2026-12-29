//! The Ensemblr Bridge pane of Settings (ADR 0124, ADR 0186): how Ensemblr
//! is, what every Task gets of the Bridge by default, and the Task that
//! takes the messages of Ensemblr's agents. It is the Ensemblr Connector's
//! own page, apart from the MCP Connectors; Settings leaves it out of its
//! list while Ensemblr was never run on this computer.

use concierge_client::{ConnectorInfo, EnsemblrBridge};
use concierge_core::TaskId;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::parts::{group, note, row, section, sections, status};
use crate::model::connectors::ensemblr::{
    BRIDGE_HINT, BRIDGE_LABEL, BRIDGE_OFF, BRIDGE_PICKER_PROBE, NO_BRIDGE_HINT, OFF_UNLESS, TITLE,
    bridge_choices, bridge_info, bridge_shown, state_status,
};
use crate::model::connectors::{SETTINGS, warning};
use crate::state::connectors::ConnectorsModel;
use crate::ui::connectors::{
    alerts, not_shown, setting_index, setting_options, switch, warning_line,
};
use crate::words::msg;
use ensemblr_lang::Msg;
use ensemblr_ui::settings_parts::choices::{Pick, picker};

/// The line under "Default for every Task".
const DEFAULT_LINE: Msg = msg("settings-ensemblr-default-line");

/// The line under "Messages".
const MESSAGES_LINE: Msg = msg("settings-ensemblr-messages-line");

/// The pane. It reads the Defaults scope's Connectors, which Settings keeps
/// for its list too, so the pane is never built from a second read.
pub(crate) struct EnsemblrPane {
    model: Entity<ConnectorsModel>,
    _subscription: Subscription,
}

impl EnsemblrPane {
    pub(crate) fn new(model: Entity<ConnectorsModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscription = cx.observe(&model, |_, _, cx| cx.notify());
        Self {
            model,
            _subscription: subscription,
        }
    }

    /// The three sections, or nothing before the first answer.
    fn body(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let report = model.shown()?;
        let bridge = report.ensemblr.as_ref()?;
        let info = bridge_info(&report)?;
        let locked = model.is_locked(cx);
        Some(
            sections()
                .child(state_section(bridge, cx))
                .child(default_section(&self.model, info, locked, cx))
                .child(messages_section(&self.model, bridge, locked, cx))
                .into_any_element(),
        )
    }
}

impl Render for EnsemblrPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let body = self.body(cx).unwrap_or_else(|| not_shown(&self.model, cx));
        sections()
            .text_color(cx.theme().foreground)
            .children(alerts(&self.model, cx))
            .child(body)
    }
}

/// How Ensemblr is, with why when it can't be used.
fn state_section(bridge: &EnsemblrBridge, cx: &App) -> AnyElement {
    let shown = div()
        .debug_selector(|| "ensemblr-state".to_owned())
        .px_4()
        .py_3()
        .child(status(&state_status(&bridge.state), cx))
        .into_any_element();
    section(
        msg("settings-ensemblr-status").get(),
        None,
        group(vec![shown], cx),
        cx,
    )
    .into_any_element()
}

/// The Defaults scope's setting for the Ensemblr Connector, and what it
/// means once it isn't Off.
fn default_section(
    model: &Entity<ConnectorsModel>,
    info: &ConnectorInfo,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let weak = model.downgrade();
    let name = info.name.clone();
    let control = switch(
        SharedString::from("ensemblr-default"),
        setting_options(),
        setting_index(info.default),
        locked,
        move |picked, cx| {
            let setting = SETTINGS.get(picked).copied();
            let name = name.clone();
            let _gone = weak.update(cx, |model, cx| model.set(Some(name), setting, cx));
        },
        cx,
    );
    let below = match warning(info, info.default) {
        Some(text) => div()
            .debug_selector(|| "ensemblr-warning".to_owned())
            .child(warning_line(text, cx))
            .into_any_element(),
        None => note(OFF_UNLESS, cx)
            .debug_selector(|| "ensemblr-off".to_owned())
            .into_any_element(),
    };
    let rows = vec![row(
        TITLE,
        None,
        control.into_any_element(),
        Some(below),
        cx,
    )];
    section(
        msg("settings-ensemblr-default-title").get(),
        Some(DEFAULT_LINE.get()),
        group(rows, cx),
        cx,
    )
    .into_any_element()
}

/// The Bridge Task picker, with what the choice means under it.
fn messages_section(
    model: &Entity<ConnectorsModel>,
    bridge: &EnsemblrBridge,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let app = model.read(cx).app().read(cx);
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
    let weak = model.downgrade();
    let control = picker(
        "ensemblr-bridge-task",
        shown,
        locked,
        picks,
        move |index, _, cx| {
            if let Some(task) = tasks.get(index).copied() {
                let _gone = weak.update(cx, |model, cx| model.set_bridge_task(task, cx));
            }
        },
    );
    let control = h_flex()
        .min_w_0()
        .child(control)
        .probe(BRIDGE_PICKER_PROBE)
        .into_any_element();
    let rows = vec![row(
        BRIDGE_LABEL,
        None,
        control,
        Some(below_the_picker(bridge, cx)),
        cx,
    )];
    v_flex()
        .debug_selector(|| "ensemblr-bridge".to_owned())
        .child(section(
            msg("settings-ensemblr-messages").get(),
            Some(MESSAGES_LINE.get()),
            group(rows, cx),
            cx,
        ))
        .into_any_element()
}

/// What stands under the Bridge Task picker, by `bridge`, the report's part
/// about the Bridge, in `cx`'s theme: that the Task's Ensemblr Connector is Off
/// while it is, else what the choice means.
fn below_the_picker(bridge: &EnsemblrBridge, cx: &App) -> AnyElement {
    if bridge.task.is_none() {
        return note(NO_BRIDGE_HINT, cx).into_any_element();
    }
    if bridge.task_off {
        return div()
            .debug_selector(|| "ensemblr-bridge-off".to_owned())
            .child(warning_line(BRIDGE_OFF.get(), cx))
            .into_any_element();
    }
    note(BRIDGE_HINT, cx).into_any_element()
}

#[cfg(test)]
mod tests;
