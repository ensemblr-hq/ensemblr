//! The Issues view's toolbar: its title, the strip of filters, Reset and
//! Refresh.

use ensemblr_client::integrations::IssueScope;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::IssueAccountId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex};

use super::{IssuesView, TOOLBAR, keep_filters, pickers};
use crate::model::issues::origin::{IssueContainerPick, IssueOrigin, short_path};
use crate::model::issues::{AssigneeFilter, IssuesModel};
use crate::state::app::AppState;
use crate::strings::integrations::forge_issues as forge_words;
use crate::strings::integrations::linear as words;

/// Returns the mark of `origin`: its icon's path and its name, or none for
/// every source.
pub(super) fn origin_mark(origin: IssueOrigin) -> pickers::TrackerMark {
    match origin {
        IssueOrigin::All => None,
        IssueOrigin::Account(IssueAccountId::Linear(_)) => {
            Some(("icons/linear.svg", crate::strings::onboarding::LINEAR))
        }
        IssueOrigin::Account(IssueAccountId::Kaneo(_)) => {
            Some(("icons/kaneo.svg", crate::strings::integrations::kaneo::NAME))
        }
        IssueOrigin::Forge(Forge::Github) => Some(("icons/github.svg", forge_words::GITHUB)),
        IssueOrigin::Forge(Forge::Gitlab) => {
            Some((crate::ui::forge_mark::GITLAB_MARK, forge_words::GITLAB))
        }
    }
}

impl IssuesView {
    /// Returns the filters and the two actions for `model`; `compact` drops
    /// Reset's words so the actions stay in reach in a narrow window, and `cx`
    /// gives the theme. With `bare`, which the view asks when there is nothing
    /// to list, the filters are left out.
    ///
    /// The filters sit in a strip that scrolls sideways, so a language whose
    /// filter words run long never pushes the actions off the window. With a
    /// repository listed, the repository filter gives way before that.
    pub(super) fn toolbar(
        &self,
        model: &IssuesModel,
        compact: bool,
        bare: bool,
        cx: &App,
    ) -> AnyElement {
        let app = self.app.clone();
        let reload = self.app.clone();
        let reset_layout = self.layout.clone();
        let filters = if bare {
            [None, None, None, None, None]
        } else {
            [
                model
                    .offers_origin_filter()
                    .then(|| self.source_filter(model).into_any_element()),
                self.container_filter(model),
                model
                    .offers_scope()
                    .then(|| self.scope_filter(model).into_any_element()),
                Some(self.state_filter(model).into_any_element()),
                model
                    .offers_in_view(|capabilities| capabilities.assignee_filter)
                    .then(|| self.assignee_filter(model).into_any_element()),
            ]
        };
        let yields = !model.forges.repositories().is_empty();
        h_flex()
            .h(px(TOOLBAR))
            .flex_none()
            .px_3()
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_none()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::ISSUES),
            )
            .child(self.strip.render(filters, yields, cx))
            .when(!bare, |row| {
                row.child(
                    Button::new("linear-reset")
                        .ghost()
                        .dense()
                        .when(compact, |button| {
                            button.icon(IconName::Undo2).tip(words::RESET_FILTERS)
                        })
                        .when(!compact, |button| button.label(words::RESET_FILTERS))
                        .disabled(!model.filtered())
                        .on_click(move |_, _, cx| {
                            app.update(cx, |app, cx| {
                                app.reset_issues_filters(cx);
                            });
                            keep_filters(&app, &reset_layout, cx);
                        }),
                )
            })
            .child(
                Refresh::new("linear-refresh", {
                    let forges = self.app.read(cx).has_forge_projects();
                    model.reads.is_shown() || (forges && model.forges.shown_reading())
                })
                .map(|button| button.ghost().dense().tip(words::REFRESH))
                .on_click(move |_, _, cx| {
                    reload.update(cx, AppState::reload_issues);
                }),
            )
            .into_any_element()
    }

    /// Returns a callback that runs `set` on the app, then keeps the filters in
    /// the layout.
    fn setter<T: 'static>(
        &self,
        set: fn(&mut AppState, T, &mut Context<'_, AppState>),
    ) -> impl Fn(T, &mut App) + 'static {
        let (app, layout) = (self.app.clone(), self.layout.clone());
        move |value, cx| {
            app.update(cx, |app, cx| set(app, value, cx));
            keep_filters(&app, &layout, cx);
        }
    }

    /// Returns the source filter of `model`: everything, one account or one
    /// forge, each named after its mark. Picking the one chosen writes nothing.
    fn source_filter(&self, model: &IssuesModel) -> impl IntoElement {
        let choices = model.origin_options();
        let current = model.origin();
        let label = choices
            .iter()
            .find(|(origin, _)| *origin == current)
            .map(|(_, label)| label.clone())
            .unwrap_or_default();
        div()
            .probe("issues-account-filter")
            .debug_selector(|| "issues-account-filter".to_owned())
            .child(pickers::marked_picker(
                "issues-account-filter",
                &label,
                false,
                choices,
                |origin| origin_mark(*origin),
                current,
                self.setter(AppState::set_issues_origin),
            ))
    }

    /// Returns the team and repository filter of `model`, when it has anything
    /// to choose. Each row draws its source's mark while the menu mixes
    /// sources. A long repository path reads as its last part on the button and
    /// whole in the tooltip.
    fn container_filter(&self, model: &IssuesModel) -> Option<AnyElement> {
        let choices = model.container_menu()?;
        let current = model.container();
        let label = choices
            .iter()
            .find(|(pick, _)| *pick == current)
            .map_or_else(|| words::TEAM.to_string(), |(_, label)| label.clone());
        let shown = match &current {
            Some(IssueContainerPick::Repository(_)) => short_path(&label),
            _ => label.clone(),
        };
        let marks: Vec<_> = choices
            .iter()
            .filter_map(|(pick, _)| pick.as_ref())
            .filter_map(|pick| Some((pick.clone(), model.container_source(pick)?)))
            .collect();
        let mixed = model.origin() == IssueOrigin::All && !model.forges.repositories().is_empty();
        let current_is_all = current.is_none();
        let picker = self.setter(AppState::set_issues_container);
        let element = if mixed {
            pickers::marked_picker(
                "linear-team-filter",
                &shown,
                false,
                choices,
                move |pick: &Option<IssueContainerPick>| {
                    let (_, origin) = marks.iter().find(|(held, _)| Some(held) == pick.as_ref())?;
                    origin_mark(*origin)
                },
                current,
                picker,
            )
            .into_any_element()
        } else {
            pickers::picker("linear-team-filter", shown, choices, current, picker)
                .into_any_element()
        };
        let full = (!mixed || current_is_all).then_some(label);
        Some(
            div()
                .id("issues-container-slot")
                .when_some(full, ensemblr_ui::tooltip::Tipped::tip)
                .probe("issues-container-filter")
                .debug_selector(|| "issues-container-filter".to_owned())
                .child(element)
                .into_any_element(),
        )
    }

    /// Returns the window picker of `model`.
    fn scope_filter(&self, model: &IssuesModel) -> impl IntoElement {
        let scopes = [
            IssueScope::Window,
            IssueScope::Started,
            IssueScope::Unstarted,
        ];
        pickers::picker(
            "linear-scope-filter",
            model.scope_label(),
            scopes
                .into_iter()
                .map(|scope| (scope, words::scope(scope).to_owned()))
                .collect(),
            model.filter.scope,
            self.setter(AppState::set_issues_scope),
        )
    }

    /// Returns the state picker of `model`.
    fn state_filter(&self, model: &IssuesModel) -> impl IntoElement {
        pickers::picker(
            "linear-state-filter",
            model.state_label().to_owned(),
            model.state_options(),
            model.state.clone(),
            self.setter(AppState::set_issues_state),
        )
    }

    /// Returns the assignee picker of `model`.
    fn assignee_filter(&self, model: &IssuesModel) -> impl IntoElement {
        pickers::picker(
            "linear-assignee",
            model.assignee.label(),
            AssigneeFilter::ALL
                .into_iter()
                .map(|filter| (filter, filter.label().to_owned()))
                .collect(),
            model.assignee,
            self.setter(AppState::set_issues_assignee),
        )
    }
}
