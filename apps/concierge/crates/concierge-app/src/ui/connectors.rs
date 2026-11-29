//! The pieces every list of Connectors is drawn from (ADR 0056): the icon
//! for a Connector's kind, its status dot, the segmented switch that sets
//! it, the warning a Program on this computer or Ensemblr carries, and the
//! list a Project, an Automation or a Task chooses from ([`ConnectorList`]).

pub(crate) mod ensemblr_links;
mod list;
mod popover;
mod project;

use concierge_core::{ConnectorKind, ConnectorSetting};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::button::{Button, ButtonGroup};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, v_flex};

pub(crate) use self::list::{ConnectorList, Place, setting_picker};
pub(crate) use self::popover::connectors_popover;
pub(crate) use self::project::open_project_connectors;
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::project::show_project_connectors;
use crate::model::connectors::{SETTINGS, UNSUPPORTED, setting_hint};
use crate::model::diagnostics::status::Tone;
use crate::state::connectors::ConnectorsModel;
use crate::ui::parts::muted;
use crate::ui::settings::parts::{Waiting, alert, waiting};
use crate::words::tr;

pub(super) use ensemblr_ui::connectors::scrolling_list;

/// What a list says while it has nothing to show yet.
const WAITING: Waiting = Waiting {
    retry: "reload-connectors",
    failed: crate::words::msg("settings-connectors-waiting-failed"),
    loading: crate::words::msg("settings-connectors-waiting-loading"),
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
pub(crate) const CONNECTORS_GLYPH: Lucide = ensemblr_ui::connectors::GLYPH;

/// Ensemblr's symbolic e (ADR 0137), as `ensemblr_ui::assets::Assets`
/// serves it: the Ensemblr Bridge's icon wherever Concierge shows it.
pub(crate) const ENSEMBLR_MARK: &str = "icons/ensemblr.svg";

/// Ensemblr's e (ADR 0186): in Ensemblr's blue while `lit`, the Bridge
/// reaching linked Projects, and in `ink` otherwise.
pub(crate) fn ensemblr_mark(lit: bool, ink: gpui::Hsla, cx: &App) -> Icon {
    let color = if lit {
        ensemblr_ui::theme::ensemblr_mark(cx)
    } else {
        ink
    };
    Icon::empty().path(ENSEMBLR_MARK).text_color(color)
}

/// What `model` has to say before its controls: why the daemon refused
/// the last change, and that a Computer use session holds changes back.
pub(crate) fn alerts(model: &gpui::Entity<ConnectorsModel>, cx: &App) -> Vec<AnyElement> {
    let model = model.read(cx);
    let refusal = model.refusal().map(|refusal| {
        alert(
            IconName::CircleAlert,
            cx.theme().danger,
            refusal.to_owned(),
            cx,
        )
        .into_any_element()
    });
    let held_back = model.is_held_back(cx).then(|| {
        alert(
            IconName::Info,
            cx.theme().muted_foreground,
            crate::model::grants::HELD_BACK,
            cx,
        )
        .into_any_element()
    });
    refusal.into_iter().chain(held_back).collect()
}

/// `tone`'s colour, for a status.
pub(crate) fn tone_color(tone: Tone, cx: &App) -> gpui::Hsla {
    match tone {
        Tone::Good => cx.theme().success,
        Tone::Warning => cx.theme().warning,
        Tone::Danger => cx.theme().danger,
        Tone::Muted => cx.theme().muted_foreground,
    }
}

/// A dot in `tone`'s colour, for a status.
pub(crate) fn status_dot(tone: Tone, cx: &App) -> Div {
    ensemblr_ui::connectors::status_dot(tone_color(tone, cx))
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
        .map(|setting| {
            (
                ensemblr_ui::labels::connector_setting(*setting).to_owned(),
                setting_hint(*setting),
            )
        })
        .collect()
}

/// Where `setting` sits among [`SETTINGS`].
pub(crate) fn setting_index(setting: ConnectorSetting) -> Option<usize> {
    SETTINGS.iter().position(|known| *known == setting)
}

/// The line a Program on this computer, or the Ensemblr Connector, that
/// isn't Off carries.
pub(crate) fn warning_line(text: &'static str, cx: &App) -> AnyElement {
    ensemblr_ui::connectors::warning_line(text, cx)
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
                UNSUPPORTED.get(),
                cx,
            ))
            .child(
                Button::new("connectors-restart-service")
                    .outline()
                    .label(tr("connectors-restart-service"))
                    .tip(tr("connectors-restart-service-tip"))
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
