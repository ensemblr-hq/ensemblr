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
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use super::{Choice, empty, kind_icon, not_shown, status_dot, switch, warning_line};
use crate::model::connectors::{
    ConnectorRow, EMPTY, OTHERS, SETTINGS, followed, own, setting_hint, warning,
};
use crate::model::diagnostics::status::Tone;
use crate::model::grants::HELD_BACK;
use crate::state::connectors::ConnectorsModel;
use crate::ui::settings::parts::{alert, group, note, rules};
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

/// How far a row's warning is indented: past the kind's icon.
const WARNING_INDENT: f32 = 28.;

/// What the Other Connectors row says.
const OTHERS_LINE: &str = "Every Connector not set above, and any added later.";

/// What "Default" is called among a row's choices.
const DEFAULT: &str = "Default";

/// The list, following its model.
pub(crate) struct ConnectorList {
    model: Entity<ConnectorsModel>,
    place: Place,
    _following: Subscription,
}

impl ConnectorList {
    pub(crate) fn new(
        model: Entity<ConnectorsModel>,
        place: Place,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        Self {
            _following: cx.observe(&model, |_, _, cx| cx.notify()),
            model,
            place,
        }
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
        let chosen = own(report, &info.name);
        // The kind is the icon's, named in its tooltip; the line under the
        // title is for a Connector that needs the user.
        let kind = SharedString::from(row.kind.to_string());
        // One picker naming what the row comes to: its own setting, or the
        // default it follows and what that is now.
        let followed_now = followed(report, info);
        let shown = match chosen {
            Some(setting) => setting.to_string(),
            None => format!("{DEFAULT} · {followed_now}"),
        };
        let picks: Vec<Pick> = std::iter::once(Pick {
            label: DEFAULT.into(),
            detail: format!("Follow the default, {followed_now} now").into(),
            checked: chosen.is_none(),
        })
        .chain(SETTINGS.iter().map(|setting| Pick {
            label: setting.to_string().into(),
            detail: setting_hint(*setting).into(),
            checked: chosen == Some(*setting),
        }))
        .collect();
        let model = self.model.downgrade();
        let name = info.name.clone();
        let id = SharedString::from(format!("{}-connector-{}", self.place.key(), info.name));
        let control = picker(id.clone(), shown, locked, picks, move |picked, _, cx| {
            let setting = picked
                .checked_sub(1)
                .and_then(|index| SETTINGS.get(index).copied());
            let name = name.clone();
            let _gone = model.update(cx, |model, cx| model.set(Some(name), setting, cx));
        });
        let tone = row.status.tone;
        v_flex()
            .gap_1()
            .px_3()
            .py_2()
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .id(SharedString::from(format!("{id}-kind")))
                            .flex_none()
                            .tooltip(move |window, cx| Tooltip::new(kind.clone()).build(window, cx))
                            .child(
                                kind_icon(row.kind)
                                    .small()
                                    .text_color(cx.theme().muted_foreground),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(title_line(&row, cx))
                            .when(tone != Tone::Good, |text| {
                                text.child(
                                    h_flex()
                                        .gap_2()
                                        .child(status_dot(tone, cx))
                                        .child(note(row.status.word.clone(), cx)),
                                )
                            }),
                    )
                    // The choice at the row's end, as a Setting's picker is.
                    .child(div().flex_none().child(control)),
            )
            // Under the title, past the icon.
            .children(
                warning(info, info.effective)
                    .map(|text| div().pl(px(WARNING_INDENT)).child(warning_line(text, cx))),
            )
            .into_any_element()
    }

    /// The row for every Connector the list doesn't set: follow the
    /// default, or Off.
    fn others_row(&self, report: &ConnectorsReport, locked: bool, cx: &App) -> AnyElement {
        let options: Vec<Choice> = vec![
            (
                "Follow the default".to_owned(),
                "Each follows the default, as it would without this list",
            ),
            (
                ConnectorSetting::Off.to_string(),
                "Only the Connectors set above, and none added later",
            ),
        ];
        let index = match report.others {
            None => Some(0),
            Some(ConnectorSetting::Off) => Some(1),
            Some(_) => None,
        };
        let model = self.model.downgrade();
        let id = SharedString::from(format!("{}-connectors-others", self.place.key()));
        let control = switch(
            id,
            options,
            index,
            locked,
            move |picked, cx| {
                let setting = (picked == 1).then_some(ConnectorSetting::Off);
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

/// The title, and where it comes from after it in a quieter line.
fn title_line(row: &ConnectorRow, cx: &App) -> impl IntoElement {
    h_flex()
        .min_w_0()
        .gap_2()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(row.title.clone()),
        )
        .children(
            row.origin
                .clone()
                .map(|origin| note(origin, cx).flex_none()),
        )
}

impl Render for ConnectorList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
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
        let held_back = model
            .is_held_back(cx)
            .then(|| alert(IconName::Info, cx.theme().muted_foreground, HELD_BACK, cx));
        let mut rows: Vec<AnyElement> = report
            .connectors
            .iter()
            .map(|info| self.row(&report, info, locked, cx))
            .collect();
        if rows.is_empty() {
            rows.push(empty(EMPTY, cx));
        }
        rows.push(self.others_row(&report, locked, cx));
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
