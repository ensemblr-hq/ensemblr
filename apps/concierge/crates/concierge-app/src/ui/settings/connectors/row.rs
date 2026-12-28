//! One Connector in Settings' Connectors section: a row that shows or hides
//! its tools on a click, with its icon, its title and where it comes from,
//! its kind, its status and its tools, and the switch for its default. A
//! Program on this computer that isn't Off carries the warning under it.
//! The Ensemblr Connector's row says how Ensemblr is, and where its agents'
//! messages go.

use crate::words::{msg, tr_with};
use concierge_client::{ConnectorInfo, ConnectorTool};
use ensemblr_lang::Msg;
use ensemblr_ui::connectors::title_line;
use ensemblr_ui::settings_parts::disclosure;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::super::parts::{code, note, note_with_code};
use crate::model::connectors::{ConnectorRow, SETTINGS, empty_tools_note, tool_hints, warning};
use crate::model::diagnostics::status::Tone;
use crate::state::connectors::ConnectorsModel;
use crate::ui::connectors::{
    kind_icon, setting_index, setting_options, status_dot, switch, warning_line,
};
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::no_text_selection;

/// The disclosure that holds how a Connector starts and its tools' names.
const TECHNICAL: Msg = msg("settings-connectors-technical");

/// How far what is under a row's title is indented: past the chevron and
/// the icon.
const INDENT: f32 = 52.;

/// The room a row's title and facts ask for before its switch drops under
/// them.
const TEXT_ROOM: f32 = 150.;

/// What a row needs besides its Connector.
pub(super) struct RowState<'a> {
    pub(super) model: &'a Entity<ConnectorsModel>,
    /// Whether its switch can't be used now.
    pub(super) locked: bool,
    /// Whether a Task's notice pointed it out.
    pub(super) pointed: bool,
}

/// `info`'s row, and its tools under it while they show. `state` says what the
/// row needs besides its Connector, and `cx` gives the theme and whether the
/// row is open.
///
/// Where the Connector comes from is a detail of the open row.
pub(super) fn connector_row(info: &ConnectorInfo, state: &RowState<'_>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let row = ConnectorRow::of(info);
    let expanded = state.model.read(cx).is_expanded(&info.name);
    let toggled = state.model.downgrade();
    let name = info.name.clone();
    let header = no_text_selection(
        h_flex()
            .id(SharedString::from(format!("connector-{}", info.name)))
            .reachable()
            .flex_wrap()
            .gap_x_2()
            .gap_y_1()
            .px_4()
            .py_2()
            .cursor_pointer()
            .hover(|row| row.bg(Fill::Quiet.color(cx)))
            .on_click(move |_, _, cx| {
                let _gone = toggled.update(cx, |model, cx| model.toggle(&name, cx));
            }),
    )
    .child(
        h_flex()
            .flex_grow_1()
            .flex_basis(px(TEXT_ROOM))
            .min_w_0()
            .gap_2()
            .child(
                Icon::new(if expanded {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small()
                .text_color(theme.muted_foreground),
            )
            .child(
                kind_icon(row.kind)
                    .small()
                    .text_color(theme.muted_foreground),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(title_line(
                        row.title.clone().into(),
                        row.origin.clone().filter(|_| expanded).map(Into::into),
                        cx,
                    ))
                    .child(status_line(&row, info, expanded, cx)),
            ),
    )
    .child(default_switch(info, state, cx));
    v_flex()
        .when(state.pointed, |row| row.bg(theme.warning.opacity(0.08)))
        .child(header)
        .children(details(&row, info, expanded, state, cx))
        .into_any_element()
}

/// The dot and what the row's Connector is and how it did. One that didn't
/// start says so first, in its tone's colour: it outranks the setting
/// beside it.
fn status_line(row: &ConnectorRow, info: &ConnectorInfo, expanded: bool, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let trouble = match row.status.tone {
        Tone::Warning => Some(theme.warning),
        Tone::Danger => Some(theme.danger),
        Tone::Good | Tone::Muted => None,
    };
    let mut facts = match trouble {
        Some(_) => vec![crate::model::names::connector_kind(row.kind).to_owned()],
        None => vec![
            row.status.word.clone(),
            crate::model::names::connector_kind(row.kind).to_owned(),
        ],
    };
    // Folded, the line counts the tools; opened, "Tools · N" heads their
    // list under the row.
    if info.tools.is_empty() || !expanded {
        facts.extend(row.tools.clone());
    }
    let facts = note(facts.join(" · "), cx).truncate();
    let Some(color) = trouble else {
        return h_flex()
            .gap_2()
            .child(status_dot(row.status.tone, cx))
            .child(facts);
    };
    // Trouble takes a line of its own that wraps, so it is never cut
    // short beside the picker; what the Connector is goes under it.
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .items_start()
                .gap_2()
                .child(div().pt_1().child(status_dot(row.status.tone, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color)
                        .child(row.status.word.clone()),
                ),
        )
        .child(facts)
}

/// Allowed / Ask first / Off for the default, in a box that keeps its
/// clicks from folding the row.
fn default_switch(info: &ConnectorInfo, state: &RowState<'_>, cx: &App) -> AnyElement {
    let model = state.model.downgrade();
    let name = info.name.clone();
    let control = switch(
        SharedString::from(format!("connector-default-{}", info.name)),
        setting_options(),
        setting_index(info.default),
        state.locked,
        move |picked, cx| {
            let setting = SETTINGS.get(picked).copied();
            let name = name.clone();
            let _gone = model.update(cx, |model, cx| model.set(Some(name), setting, cx));
        },
        cx,
    );
    div()
        .id(SharedString::from(format!(
            "connector-switch-{}",
            info.name
        )))
        .flex_none()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(control)
        .into_any_element()
}

/// What shows under the row's title: why it didn't start, the warning,
/// and, while expanded, where it is and its tools.
///
/// What it answered when it didn't start shows raw, for whoever needs the
/// detail. Expanded, what it does comes first, then what it can reach, set
/// apart, then its tools.
///
/// `row` says where it is and `info` gives the raw error and tools. `expanded`
/// shows the rest, `state` controls the disclosures and `cx` supplies the theme.
fn details(
    row: &ConnectorRow,
    info: &ConnectorInfo,
    expanded: bool,
    state: &RowState<'_>,
    cx: &App,
) -> Option<AnyElement> {
    let reason = row.status.reason.as_deref().map(|reason| {
        let color = match row.status.tone {
            Tone::Warning => cx.theme().warning,
            Tone::Danger => cx.theme().danger,
            Tone::Good | Tone::Muted => cx.theme().muted_foreground,
        };
        let raw = info
            .error
            .as_deref()
            .map(str::trim)
            .filter(|error| !error.is_empty())
            .map(|error| SharedString::from(error.to_owned()));
        note_with_code(reason, cx)
            .text_color(color)
            .id(SharedString::from(format!(
                "connector-reason-{}",
                info.name
            )))
            .when_some(raw, |line, raw| line.tip(raw.clone()))
    });
    let warning = warning(info, info.default).map(|text| warning_line(text, cx));
    let toggle = (expanded && row.tools.is_some()).then(|| tools_toggle(info, state, cx));
    let tools = expanded.then(|| tools(row, info, state, cx));
    if reason.is_none() && warning.is_none() && tools.is_none() {
        return None;
    }
    Some(
        v_flex()
            .gap_1()
            .pl(px(INDENT))
            .pr_3()
            .pb_3()
            .children(reason)
            .children(warning)
            .children(toggle)
            .children(tools)
            .into_any_element(),
    )
}

/// Each tool it offered, by what it does and what it may change, then
/// "Technical details": how the Connector starts and each tool's own name,
/// which only someone setting it up needs. The tool list is reference, so it
/// is set in from the row's settings.
///
/// `row` supplies where the Connector starts and `info` lists its tools.
/// `state` and `cx` determine whether the technical details show. Returns the
/// block drawn under the opened row.
fn tools(row: &ConnectorRow, info: &ConnectorInfo, state: &RowState<'_>, cx: &App) -> AnyElement {
    let technical = state.model.read(cx).shows_technical(&info.name);
    let listed = match empty_tools_note(info) {
        Some(line) => vec![note(line.get(), cx).into_any_element()],
        None => info
            .tools
            .iter()
            .map(|tool| tool_row(tool, technical, cx))
            .collect(),
    };
    let has_details = row.location.is_some() || !info.tools.is_empty();
    v_flex()
        .gap_2()
        .pt_1()
        .child(
            v_flex()
                .gap_2()
                .p_3()
                .rounded(cx.theme().radius)
                .bg(cx.theme().muted.opacity(0.4))
                .children(listed),
        )
        .when(has_details, |tools| {
            tools.child(technical_toggle(info, technical, state, cx))
        })
        .children(
            row.location
                .as_deref()
                .filter(|_| technical)
                .map(|location| note_with_code(location, cx)),
        )
        .into_any_element()
}

/// "Technical details", which shows how the Connector `info` starts and its
/// tools' own names, or hides them, `open` saying which. A click reaches
/// `state`'s model. Drawn through `cx`.
fn technical_toggle(
    info: &ConnectorInfo,
    open: bool,
    state: &RowState<'_>,
    cx: &App,
) -> AnyElement {
    let model = state.model.downgrade();
    let name = info.name.clone();
    h_flex()
        .child(
            disclosure(
                SharedString::from(format!("connector-technical-{}", info.name)),
                open,
                TECHNICAL,
                cx,
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let _gone = model.update(cx, |model, cx| model.toggle_technical(&name, cx));
            }),
        )
        .into_any_element()
}

/// "Tools · N" for the Connector `info`, which the row shows while it is
/// expanded: a click hides the tools again through `state`'s model, and the
/// row's settings stay in view either way. Drawn through `cx`.
fn tools_toggle(info: &ConnectorInfo, state: &RowState<'_>, cx: &App) -> AnyElement {
    let model = state.model.downgrade();
    let name = info.name.clone();
    h_flex()
        .child(
            disclosure(
                SharedString::from(format!("connector-tools-{}", info.name)),
                true,
                tr_with(
                    "settings-connectors-tools-count",
                    &[("count", info.tools.len().into())],
                ),
                cx,
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                let _gone = model.update(cx, |model, cx| model.toggle(&name, cx));
            }),
        )
        .into_any_element()
}

/// A tool: what it does first, its name under it in the code font, small
/// and muted, while the technical details show, and what it says it does
/// to what it touches at the end. A tool with no description shows its
/// name alone, always.
fn tool_row(tool: &ConnectorTool, technical: bool, cx: &App) -> AnyElement {
    let description = tool
        .description
        .as_deref()
        .map(str::trim)
        .filter(|description| !description.is_empty())
        .map(first_paragraph);
    let name = code(tool.name.clone(), cx)
        .truncate()
        .text_color(cx.theme().muted_foreground);
    let described = description.is_some();
    let name = if described { name.text_small() } else { name };
    h_flex()
        .items_start()
        .gap_3()
        .min_w_0()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .children(
                    description
                        .map(|description| note(description, cx).text_color(cx.theme().foreground)),
                )
                .when(technical || !described, |text| text.child(name)),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_1()
                .children(tool_hints(tool).into_iter().map(|hint| hint_chip(hint, cx))),
        )
        .into_any_element()
}

/// The first paragraph of a tool's description: some run to pages.
fn first_paragraph(text: &str) -> String {
    text.split("\n\n").next().unwrap_or(text).trim().to_owned()
}

/// A small outlined word beside a tool's name.
fn hint_chip(text: &'static str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .px_1()
        .rounded(cx.theme().radius * 0.5)
        .border_1()
        .border_color(cx.theme().border)
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}
