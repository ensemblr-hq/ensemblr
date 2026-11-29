//! [`ConnectorList`]: the Connectors a Project, an Automation or a Task
//! chooses from. Each row follows the default or has its own setting,
//! and says what the default comes to; Other Connectors, under them,
//! turns off every Connector the list doesn't set, so a Run or a Task can
//! be limited to a few.

use concierge_client::{ConnectorInfo, ConnectorsReport};
use concierge_core::ConnectorSetting;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::{Choice, empty, kind_icon, not_shown, switch, tone_color, warning_line};
use crate::model::connectors::{
    ConnectorRow, EMPTY, NO_CLAUDE_CODE, OTHERS, SETTINGS, followed, listed, others_choice, own,
    setting_hint, warning,
};
use crate::model::diagnostics::status::Tone;
use crate::model::grants::HELD_BACK;
use crate::model::names;
use crate::state::connectors::ConnectorsModel;
use crate::ui::settings::parts::{alert, group, note, rules};
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;
use ensemblr_ui::settings_parts::choices::{Pick, picker};

/// Where the list shows, which names its element ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Project,
    Automation,
    Task,
}

impl Place {
    const fn key(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Automation => "automation",
            Self::Task => "task",
        }
    }

    /// The list sits in `scrolling_list`'s box: the Project's dialog and
    /// the Task's panel.
    const fn scrolls(self) -> bool {
        matches!(self, Self::Project | Self::Task)
    }
}

/// What the Other Connectors row says.
const OTHERS_LINE: Msg = msg("connectors-others-line");

/// What "Default" is called among a row's choices.
const DEFAULT: Msg = msg("connectors-default");

/// The list, following its model.
pub(crate) struct ConnectorList {
    model: Entity<ConnectorsModel>,
    place: Place,
    /// It draws Other Connectors alone: the Task panel's footer, outside
    /// its scrolling list, so it always shows.
    others_only: bool,
    _following: Vec<Subscription>,
}

/// One picker naming what `info` comes to in the scope `report` came
/// from: its own setting, or the default it follows and what that is now,
/// with Default, Allowed, Ask first and Off to pick from. A pick goes to
/// `model` at once.
pub(crate) fn setting_picker(
    model: &Entity<ConnectorsModel>,
    report: &ConnectorsReport,
    info: &ConnectorInfo,
    id: SharedString,
    locked: bool,
) -> impl IntoElement + use<> {
    let chosen = own(report, &info.name);
    let followed_now = followed(report, info);
    let shown = match chosen {
        Some(setting) => ensemblr_ui::labels::connector_setting(setting).to_owned(),
        None => tr_with(
            "connectors-default-shown",
            &[(
                "setting",
                ensemblr_ui::labels::connector_setting(followed_now).into(),
            )],
        ),
    };
    let picks: Vec<Pick> = std::iter::once(Pick {
        label: DEFAULT.into(),
        detail: tr_with(
            "connectors-default-detail",
            &[(
                "setting",
                ensemblr_ui::labels::connector_setting(followed_now).into(),
            )],
        )
        .into(),
        checked: chosen.is_none(),
    })
    .chain(SETTINGS.iter().map(|setting| Pick {
        label: ensemblr_ui::labels::connector_setting(*setting).into(),
        detail: setting_hint(*setting).into(),
        checked: chosen == Some(*setting),
    }))
    .collect();
    let model = model.downgrade();
    let name = info.name.clone();
    picker(id, shown, locked, picks, move |picked, _, cx| {
        let setting = picked
            .checked_sub(1)
            .and_then(|index| SETTINGS.get(index).copied());
        let name = name.clone();
        let _gone = model.update(cx, |model, cx| model.set(Some(name), setting, cx));
    })
}

impl ConnectorList {
    pub(crate) fn new(
        model: Entity<ConnectorsModel>,
        place: Place,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            _following: vec![cx.observe(&model, |_, _, cx| cx.notify())],
            model,
            place,
            others_only: false,
        }
    }

    /// Other Connectors alone, for the Task panel's footer.
    pub(crate) fn others(
        model: Entity<ConnectorsModel>,
        place: Place,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            others_only: true,
            ..Self::new(model, place, cx)
        }
    }

    /// The Task's panel keeps Other Connectors in its footer.
    const fn footer_holds_others(&self) -> bool {
        matches!(self.place, Place::Task)
    }

    /// The row for `info`: its icon, title and kind, what the default comes
    /// to while it follows it, and under them Default / Allowed / Ask first
    /// / Off.
    fn row(
        &self,
        report: &ConnectorsReport,
        info: &ConnectorInfo,
        locked: bool,
        cx: &App,
    ) -> AnyElement {
        let row = ConnectorRow::of(info);
        // The kind is the icon's, named in its tooltip; the line under the
        // title is for a Connector that needs the user.
        let kind = SharedString::from(names::connector_kind(row.kind));
        let id = SharedString::from(format!("{}-connector-{}", self.place.key(), info.name));
        let control = setting_picker(&self.model, report, info, id.clone(), locked);
        let status = (row.status.tone != Tone::Good).then(|| {
            (
                tone_color(row.status.tone, cx),
                row.status.word.clone().into(),
            )
        });
        let under = warning(info, info.effective).map(|text| warning_line(text, cx));
        ensemblr_ui::connectors::row(
            ensemblr_ui::connectors::Row {
                id,
                icon: kind_icon(row.kind),
                kind,
                title: row.title.clone().into(),
                origin: row.origin.clone().map(Into::into),
                // The line under the title is for a Connector that needs
                // the user.
                status,
                control: control.into_any_element(),
                warning: under,
            },
            cx,
        )
    }

    /// The row for every Connector the list doesn't set: follow the
    /// default, or Off. Allowed or Ask first, which only the CLI sets,
    /// shows as a third choice while it holds, so it reads true and stays.
    fn others_row(&self, report: &ConnectorsReport, locked: bool, cx: &App) -> AnyElement {
        let mut options: Vec<Choice> = vec![
            (
                tr("connectors-follow-default").to_owned(),
                tr("connectors-follow-default-detail"),
            ),
            (
                ensemblr_ui::labels::connector_setting(ConnectorSetting::Off).to_owned(),
                tr("connectors-off-others-detail"),
            ),
        ];
        let (index, other) = others_choice(report.others);
        if let Some(setting) = other {
            options.push((
                ensemblr_ui::labels::connector_setting(setting).to_owned(),
                setting_hint(setting),
            ));
        }
        let model = self.model.downgrade();
        let id = SharedString::from(format!("{}-connectors-others", self.place.key()));
        let control = switch(
            id,
            options,
            Some(index),
            locked,
            move |picked, cx| {
                let setting = match picked {
                    0 => None,
                    1 => Some(ConnectorSetting::Off),
                    _ => other,
                };
                let _gone = model.update(cx, |model, cx| model.set(None, setting, cx));
            },
            cx,
        );
        h_flex()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(OTHERS),
                    )
                    .child(note(OTHERS_LINE, cx)),
            )
            .child(control)
            .into_any_element()
    }
}

impl Render for ConnectorList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        // The list says why nothing shows; the footer says nothing.
        if self.others_only && model.shown().is_none() {
            return v_flex();
        }
        let refusal = model.refusal().map(|refusal| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                refusal.to_owned(),
                cx,
            )
        });
        let Some(report) = model.shown() else {
            let list = v_flex().w_full();
            // Inside the scrolling box, off its border.
            let list = if self.place.scrolls() {
                list.p_2()
            } else {
                list
            };
            return list.child(not_shown(&self.model, cx));
        };
        let locked = model.is_locked(cx);
        if self.others_only {
            return v_flex()
                .w_full()
                .child(self.others_row(&report, locked, cx));
        }
        let held_back = model
            .is_held_back(cx)
            .then(|| alert(IconName::Info, cx.theme().muted_foreground, HELD_BACK, cx));
        let mut rows: Vec<AnyElement> = listed(&report)
            .map(|info| self.row(&report, info, locked, cx))
            .collect();
        if model.app().read(cx).lacks_claude_code() {
            rows.push(empty(NO_CLAUDE_CODE.get(), cx));
        } else if rows.is_empty() {
            rows.push(empty(EMPTY.get(), cx));
        }
        if !self.footer_holds_others() {
            rows.push(self.others_row(&report, locked, cx));
        }
        if self.place.scrolls() {
            // The scrolling box draws the border; the alerts lead its rows.
            let alerts = refusal
                .into_iter()
                .chain(held_back)
                .map(|alert| div().p_2().child(alert).into_any_element());
            return v_flex()
                .w_full()
                .child(rules(alerts.chain(rows).collect(), cx));
        }
        v_flex()
            .w_full()
            .gap_3()
            .children(refusal)
            .children(held_back)
            .child(group(rows, cx))
    }
}
