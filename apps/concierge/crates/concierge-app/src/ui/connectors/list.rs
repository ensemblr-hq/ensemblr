//! [`ConnectorList`]: the Connectors a Project, an Automation or a Task
//! chooses from. Each row follows the default or has its own setting,
//! and says what the default comes to; Other Connectors, under them,
//! turns off every Connector the list doesn't set, so a Run or a Task can
//! be limited to a few.

use concierge_client::{ConnectorInfo, ConnectorsReport};
use concierge_core::{ConnectorSetting, TaskId};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, Hsla, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::ensemblr_links::{Frame, link_picker};
use super::{Choice, empty, kind_icon, not_shown, switch, tone_color, warning_line};
use crate::model::connectors::ensemblr::is_ensemblr;
use crate::model::connectors::ensemblr::links::NO_LINKS;
use crate::model::connectors::{
    ConnectorRow, EMPTY, OTHERS, SETTINGS, followed, own, setting_hint, warning,
};
use crate::model::diagnostics::status::{Status, Tone};
use crate::model::grants::HELD_BACK;
use crate::state::connectors::ConnectorsModel;
use crate::state::ensemblr_links::{EnsemblrLinksModel, Owner};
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

/// What the Other Connectors row says.
const OTHERS_LINE: &str = "Every Connector not set above, and any added later.";

/// What "Default" is called among a row's choices.
const DEFAULT: &str = "Default";

/// The list, following its model.
pub(crate) struct ConnectorList {
    model: Entity<ConnectorsModel>,
    place: Place,
    /// It draws Other Connectors alone: the Task panel's footer, outside
    /// its scrolling list, so it always shows.
    others_only: bool,
    /// A Task's links to Ensemblr Projects, picked under the Ensemblr
    /// Bridge's row.
    links: Option<Entity<EnsemblrLinksModel>>,
    _following: Vec<Subscription>,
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
            links: None,
        }
    }

    /// The Task `task`'s list, with its Ensemblr Projects picked under the
    /// Ensemblr Bridge's row.
    pub(crate) fn for_task(
        model: Entity<ConnectorsModel>,
        task: TaskId,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let app = model.read(cx).app().clone();
        let links = cx.new(|cx| EnsemblrLinksModel::new(app, Owner::Task(task), cx));
        Self {
            _following: vec![
                cx.observe(&model, |_, _, cx| cx.notify()),
                cx.observe(&links, |_, _, cx| cx.notify()),
            ],
            model,
            place: Place::Task,
            others_only: false,
            links: Some(links),
        }
    }

    /// The Task's links, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn links(&self) -> Option<&Entity<EnsemblrLinksModel>> {
        self.links.as_ref()
    }

    /// The Ensemblr Bridge's links, when `info` is its row and the list
    /// picks them.
    fn links_for(&self, info: &ConnectorInfo) -> Option<&Entity<EnsemblrLinksModel>> {
        self.links.as_ref().filter(|_| is_ensemblr(&info.name))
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
        let (status, under) = self.status_and_under(info, &row.status, cx);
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

    /// The line under a row's title, for a Connector that needs the user,
    /// and what goes under it: the warning a Connector that reaches more
    /// than its name says carries, and on a Task the Ensemblr Bridge's
    /// picker of Ensemblr Projects. A Task that links none can't use the
    /// Bridge, so its row says so first.
    fn status_and_under(
        &self,
        info: &ConnectorInfo,
        status: &Status,
        cx: &App,
    ) -> (Option<(Hsla, SharedString)>, Option<AnyElement>) {
        let links = self
            .links_for(info)
            .filter(|links| !links.read(cx).is_hidden(cx));
        let line = if links.is_some_and(|links| !links.read(cx).has_links(cx)) {
            Some((tone_color(Tone::Muted, cx), NO_LINKS.into()))
        } else {
            (status.tone != Tone::Good)
                .then(|| (tone_color(status.tone, cx), status.word.clone().into()))
        };
        let warned = warning(info, info.effective).map(|text| warning_line(text, cx));
        let picker = links.and_then(|links| link_picker(links, Frame::Bare, cx));
        let under = (warned.is_some() || picker.is_some()).then(|| {
            v_flex()
                .gap_2()
                .children(warned)
                .children(picker)
                .into_any_element()
        });
        (line, under)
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
        let mut rows: Vec<AnyElement> = report
            .connectors
            .iter()
            .map(|info| self.row(&report, info, locked, cx))
            .collect();
        if rows.is_empty() {
            rows.push(empty(EMPTY, cx));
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
