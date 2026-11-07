//! The composer's Connectors panel (ADR 0145): a plug and the count of
//! the Session's Connectors among the composer's controls, opening the
//! shared panel (`ensemblr_ui::connectors`) upward, grouped by where each
//! comes from, each with its status and its setting for this Session.
//! Every word through `strings::agent::connectors`.

use ensemblr_client::McpServerInfo;
use ensemblr_core::connector::{ConnectorKind, ConnectorSetting, ConnectorSource, ConnectorStatus};
use ensemblr_ui::connectors::{self as panel, GLYPH, Row};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::{note, rules};
use ensemblr_ui::status_mark::{Tone, tone_color};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use std::collections::HashSet;

use gpui::{
    AnyElement, App, Entity, Global, Hsla, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, v_flex};

use crate::model::agent::connectors::Connectors;
use crate::model::chat::TabKey;
use crate::state::agent::connectors as state;
use crate::state::chat::composer::ComposerState;
use crate::strings::agent::connectors as words;

/// The settings, in the picker's order.
const SETTINGS: [ConnectorSetting; 3] = ConnectorSetting::ALL;

/// The tabs whose panel is open, so a cached composer finds it again.
#[derive(Default)]
struct OpenPanels(HashSet<TabKey>);

impl Global for OpenPanels {}

/// The trigger and its panel, for every Session tab, its count once the
/// daemon lists the Connectors; nothing for a draft tab.
pub(crate) fn trigger(
    composer: &Entity<ComposerState>,
    lift: &ensemblr_ui::model_picker::Lift,
    probe: AnyElement,
    cx: &App,
) -> Option<AnyElement> {
    let facts = state::facts(composer, cx)?;
    let tab = composer.read(cx).tab();
    let count = facts.listed.then(|| facts.count());
    let button = Button::new("composer-connectors")
        .ghost()
        .icon(GLYPH)
        .when_some(count, |button, count| button.label(count.to_string()))
        .tip(ensemblr_ui::tooltip::Tip::new(words::count_tip(count)).rising())
        .probe("composer-connectors");
    let shown = is_open(tab, cx);
    let (opener, composer_for_content) = (composer.clone(), composer.clone());
    let rising = lift.clone();
    let popover = ensemblr_ui::chrome::overlay(
        panel::popover(
            "composer-connectors-popover",
            button,
            shown,
            move |now, _, cx| {
                let open = &mut cx.default_global::<OpenPanels>().0;
                if *now {
                    open.insert(tab);
                } else {
                    open.remove(&tab);
                }
                opener.update(cx, |_, cx| cx.notify());
            },
            move |window, cx| content(&composer_for_content, rising.top(), window, cx),
        )
        .offset(lift.offset())
        .child(probe),
        cx,
    );
    Some(
        div()
            .relative()
            .flex_none()
            .child(popover)
            .child(lift.trigger())
            .into_any_element(),
    )
}

/// Whether `tab`'s panel is open.
pub(crate) fn is_open(tab: TabKey, cx: &App) -> bool {
    cx.try_global::<OpenPanels>()
        .is_some_and(|open| open.0.contains(&tab))
}

/// Opens `tab`'s panel, for a scene.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn open_for(tab: TabKey, cx: &mut App) {
    cx.default_global::<OpenPanels>().0.insert(tab);
}

/// The panel: its heading and note, and the list.
fn content(
    composer: &Entity<ComposerState>,
    above: Option<gpui::Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(facts) = state::facts(composer, cx) else {
        return div().into_any_element();
    };
    let list = list(&facts, composer, cx);
    // A locked Session's note says why once, instead of what the settings do.
    let about = facts
        .servers
        .iter()
        .find_map(|server| server.lock)
        .map_or_else(
            || words::ABOUT.to_owned(),
            |lock| words::locked(lock, facts.harness),
        );
    panel::panel(
        words::HEADING,
        None,
        about,
        ("composer-connectors-list", list),
        above,
        window,
        cx,
    )
    .into_any_element()
}

/// Each group under its name, the rows ruled apart.
fn list(facts: &Connectors, composer: &Entity<ComposerState>, cx: &App) -> AnyElement {
    let groups: Vec<AnyElement> = facts
        .groups()
        .into_iter()
        .map(|(source, servers)| group(source, &servers, composer, cx))
        .collect();
    if !facts.listed {
        return div()
            .px_3()
            .py_3()
            .child(ensemblr_ui::parts::muted(words::LISTING, cx))
            .into_any_element();
    }
    if groups.is_empty() {
        return div()
            .px_3()
            .py_3()
            .child(ensemblr_ui::parts::muted(words::none(facts.harness), cx))
            .into_any_element();
    }
    // Read from the repository only: the Harness adds the user's own.
    let provisional = facts
        .servers
        .iter()
        .any(|server| server.state == ConnectorStatus::Unknown);
    v_flex()
        .w_full()
        .child(rules(groups, cx))
        .when(provisional, |list| {
            list.child(
                div()
                    .px_3()
                    .py_2()
                    .child(ensemblr_ui::parts::muted(words::REST_LATER, cx)),
            )
        })
        .into_any_element()
}

/// One group: its name, then its rows.
fn group(
    source: ConnectorSource,
    servers: &[&McpServerInfo],
    composer: &Entity<ComposerState>,
    cx: &App,
) -> AnyElement {
    let rows = servers
        .iter()
        .map(|server| row(server, composer, cx))
        .collect();
    v_flex()
        .child(div().px_3().pt_2().child(note(words::source(source), cx)))
        .child(rules(rows, cx))
        .into_any_element()
}

/// One Connector's row.
fn row(server: &McpServerInfo, composer: &Entity<ComposerState>, cx: &App) -> AnyElement {
    let id = SharedString::from(format!("composer-connector-{}", server.name));
    let status = words::status(server.state, server.error.as_deref())
        .map(|word| (status_color(server.state, cx), SharedString::from(word)));
    panel::row(
        Row {
            id: id.clone(),
            icon: kind_icon(server.kind),
            kind: words::kind(server.kind).into(),
            title: server.name.clone().into(),
            origin: server.tools.map(|count| words::tools(count).into()),
            status,
            control: control(&id, server, composer),
            warning: None,
        },
        cx,
    )
}

/// The setting's picker; disabled where the setting is locked.
fn control(
    id: &SharedString,
    server: &McpServerInfo,
    composer: &Entity<ComposerState>,
) -> AnyElement {
    let picks = SETTINGS
        .iter()
        .map(|setting| Pick {
            label: setting.to_string().into(),
            detail: does(*setting).into(),
            checked: server.setting == *setting,
        })
        .collect();
    let (composer, name) = (composer.clone(), server.name.clone());
    picker(
        SharedString::from(format!("{id}-setting")),
        server.setting.to_string(),
        server.lock.is_some(),
        picks,
        move |picked, window, cx| {
            if let Some(setting) = SETTINGS.get(picked) {
                state::set(
                    &composer,
                    name.clone(),
                    *setting,
                    window.window_handle(),
                    cx,
                );
            }
        },
    )
    .into_any_element()
}

/// What `setting` does, under it in the picker.
const fn does(setting: ConnectorSetting) -> &'static str {
    match setting {
        ConnectorSetting::Allowed => words::ALLOWED_DOES,
        ConnectorSetting::AskFirst => words::ASK_FIRST_DOES,
        ConnectorSetting::Off => words::OFF_DOES,
    }
}

/// The icon for a Connector of `kind`. Its SVG must be one the assets
/// serve, or the icon draws nothing.
fn kind_icon(kind: ConnectorKind) -> Icon {
    match kind {
        ConnectorKind::OnlineService => Icon::new(Lucide::Cloud),
        ConnectorKind::AppOnThisComputer => Icon::new(Lucide::AppWindow),
        ConnectorKind::ProgramOnThisComputer => Icon::new(IconName::SquareTerminal),
    }
}

/// A status's dot: red for one that failed, attention yellow for one that
/// needs the user to sign in, muted for the rest.
fn status_color(status: ConnectorStatus, cx: &App) -> Hsla {
    match status {
        ConnectorStatus::Failed => tone_color(Tone::Failed, cx),
        ConnectorStatus::NeedsAuth => tone_color(Tone::Needs, cx),
        ConnectorStatus::Connected
        | ConnectorStatus::Pending
        | ConnectorStatus::Disabled
        | ConnectorStatus::Unknown => cx.theme().muted_foreground,
    }
}
