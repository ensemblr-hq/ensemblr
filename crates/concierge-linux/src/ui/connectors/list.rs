//! [`ConnectorList`]: the Connectors a Project, an Automation or a Task
//! chooses from. Each row follows the default or has its own setting,
//! and says what the default comes to; Other Connectors, under them,
//! turns off every Connector the list doesn't set, so a Run or a Task can
//! be limited to a few.

use concierge_client::{ConnectorInfo, ConnectorsReport};
use concierge_core::ConnectorSetting;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use super::{
    Choice, empty, kind_icon, not_shown, program_warning, setting_index, setting_options,
    status_dot, switch,
};
use crate::model::connectors::{ConnectorRow, EMPTY, OTHERS, SETTINGS, followed, own, warns};
use crate::model::diagnostics::status::Tone;
use crate::model::status::Connection;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::ui::settings::parts::{alert, group, note};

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
    /// to while it follows it, and Default / Allowed / Ask first / Off.
    fn row(
        &self,
        report: &ConnectorsReport,
        info: &ConnectorInfo,
        locked: bool,
        cx: &App,
    ) -> AnyElement {
        let row = ConnectorRow::of(info);
        let chosen = own(report, &info.name);
        let mut details = vec![row.kind.to_string()];
        if row.status.tone != Tone::Good {
            details.push(row.status.word.clone());
        }
        if chosen.is_none() {
            details.push(format!("{DEFAULT}: {}", followed(report, info)));
        }
        let options: Vec<Choice> = std::iter::once((DEFAULT.to_owned(), "Follow the default"))
            .chain(setting_options())
            .collect();
        let index = chosen.map_or(Some(0), |setting| setting_index(setting).map(|i| i + 1));
        let model = self.model.downgrade();
        let name = info.name.clone();
        let id = SharedString::from(format!("{}-connector-{}", self.place.key(), info.name));
        let control = switch(
            id,
            options,
            index,
            locked,
            move |picked, cx| {
                let setting = picked
                    .checked_sub(1)
                    .and_then(|index| SETTINGS.get(index).copied());
                let name = name.clone();
                let _gone = model.update(cx, |model, cx| model.set(Some(name), setting, cx));
            },
            cx,
        );
        let tone = row.status.tone;
        v_flex()
            .gap_1()
            .px_3()
            .py_2()
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        kind_icon(row.kind)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(title_line(&row, cx))
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .children((tone != Tone::Good).then(|| status_dot(tone, cx)))
                                    .child(note(details.join(" · "), cx).truncate()),
                            ),
                    )
                    .child(control),
            )
            // Under the title, past the icon.
            .children(
                warns(row.kind, info.effective)
                    .then(|| div().pl(px(WARNING_INDENT)).child(program_warning(cx))),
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
                "Only the Connectors set above, and Claude gets none added later",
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
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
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
        .gap_1p5()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_sm()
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
            return v_flex().w_full().child(not_shown(&self.model, cx));
        };
        // A new Automation keeps its choices here until it is saved.
        let unsaved = model.target() == Target::Unsaved;
        let locked = !unsaved && *model.app().read(cx).connection() != Connection::Ready;
        let mut rows: Vec<AnyElement> = report
            .connectors
            .iter()
            .map(|info| self.row(&report, info, locked, cx))
            .collect();
        if rows.is_empty() {
            rows.push(empty(EMPTY, cx));
        }
        rows.push(self.others_row(&report, locked, cx));
        v_flex()
            .w_full()
            .gap_3()
            .children(refusal)
            .child(group(rows, cx))
    }
}
