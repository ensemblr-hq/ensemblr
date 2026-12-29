//! The Issues view's list column and the strips over the list that say what
//! did not load.

use ensemblr_client::integrations::{TrackerProblem, TrackerSource};
use ensemblr_ui::focus::ArrowKeys as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px, uniform_list,
};
use gpui_component::button::Button;
use gpui_component::input::InputState;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::rows::{id_slot, issue_row};
use super::{IssuesView, LIST_WIDTH, notice_text, quiet};
use crate::model::issues::IssuesModel;
use crate::state::app::AppState;
use crate::strings::integrations::forge_issues as forge_words;
use crate::strings::integrations::linear as words;

/// Returns what the strip says of the forge repositories that could not be
/// read: one line per kind of failure, then what each Environment said of a
/// request that failed.
pub(super) fn forge_failures(model: &IssuesModel) -> Vec<String> {
    let banners = crate::model::trackers::banners(&model.forges.sources(), |source| match source {
        TrackerSource::Github { repo, .. } | TrackerSource::Gitlab { repo, .. } => {
            repo.clone().unwrap_or_default()
        }
        TrackerSource::Kaneo { account } => account.to_string(),
        TrackerSource::Linear { account } => account.to_string(),
    });
    let mut lines: Vec<String> = banners
        .iter()
        .map(|banner| {
            let many = forge_words::repositories(banner.sources.len());
            crate::strings::integrations::trackers::banner_of(banner, many)
        })
        .collect();
    for (_, failure) in model.forges.failures() {
        if !lines.iter().any(|line| line == failure) {
            lines.push(failure.to_owned());
        }
    }
    lines
}

impl IssuesView {
    /// Returns what the list says when the search of `model` leaves nothing:
    /// Linear still answering, or that nothing matches, with the way to clear
    /// it. `cx` wires the button.
    fn no_match(model: &IssuesModel, cx: &mut Context<'_, Self>) -> AnyElement {
        if model.searching {
            return quiet(words::SEARCHING.get(), cx);
        }
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .p_6()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .text_center()
                    .child(words::no_match(model.search_text())),
            )
            .child(
                Button::new("linear-clear-search")
                    .outline()
                    .dense()
                    .label(words::CLEAR_SEARCH)
                    .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx))),
            )
            .into_any_element()
    }

    /// Returns the column of `model`: the search box `search` over the list,
    /// the line saying it is capped under it, and the rule between it and the
    /// detail. `cx` draws it.
    pub(super) fn list_column(
        &self,
        model: &IssuesModel,
        search: &Entity<InputState>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let capped = if model.search_text().is_empty() {
            forge_words::capped(&model.capped_repositories())
        } else {
            forge_words::search_capped(&model.capped_repositories())
        };
        div()
            .w(px(LIST_WIDTH))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .size_full()
                    .when(
                        model.offers_in_view(|capabilities| capabilities.search),
                        |column| {
                            let row = Self::search_row(search, cx);
                            column.child(self.search_top.measure(row, cx))
                        },
                    )
                    .child(div().flex_1().min_h_0().child(self.list(model, cx)))
                    .children(capped.map(|line| {
                        div()
                            .debug_selector(|| "issues-capped".to_owned())
                            .flex_none()
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(line)
                    })),
            )
            .into_any_element()
    }

    /// Renders `model`'s visible issues using `cx` and returns the list element.
    fn list(&self, model: &IssuesModel, cx: &mut Context<'_, Self>) -> AnyElement {
        let issues = model.shown_listed();
        let app = self.app.clone();
        let open = model.open.clone();
        let forges = self.app.read(cx).has_forge_projects();
        if (model.loading() || model.reads.is_shown() || (forges && model.forges.loading()))
            && issues.is_empty()
        {
            return quiet(words::LOADING.get(), cx);
        }
        if issues.is_empty() {
            return if model.search_text().is_empty() {
                quiet(words::EMPTY.get(), cx)
            } else {
                Self::no_match(model, cx)
            };
        }
        let slot = id_slot(&issues);
        uniform_list("linear-issues", issues.len(), move |range, _, cx| {
            range
                .filter_map(|index| {
                    let issue = issues.get(index)?;
                    let selected = open.as_ref().is_some_and(|open| open.is(issue));
                    Some(issue_row(issue, selected, slot, &app, cx))
                })
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.list_scroll)
        .size_full()
        .py_2()
        .arrow_keys()
        .into_any_element()
    }

    /// Returns the strip of `model` over the list, using `cx`: the accounts'
    /// notice with the actions that apply to its causes, then the forges' own
    /// line, which never replaces it. Returns none when everything loaded.
    pub(super) fn notices(&self, model: &IssuesModel, cx: &App) -> Option<AnyElement> {
        let reconnect = model.narrowed.iter().any(|failure| {
            matches!(
                failure.problem,
                TrackerProblem::ReconnectRequired | TrackerProblem::WaitingForFleet
            )
        });
        let retryable = model
            .narrowed
            .iter()
            .any(|failure| failure.problem != TrackerProblem::ReconnectRequired);
        let forges = if self.app.read(cx).has_forge_projects() {
            forge_failures(model)
        } else {
            Vec::new()
        };
        let account = notice_text(model).map(|notice| {
            h_flex()
                .gap_3()
                .child(div().flex_1().min_w_0().py_1().child(notice))
                .when(reconnect, |strip| {
                    strip.child(
                        Button::new("linear-open-integrations")
                            .outline()
                            .dense()
                            .label(words::OPEN_INTEGRATIONS)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(
                                    Box::new(crate::command::settings::OpenSettingsPane {
                                        pane: ensemblr_core::setup::SettingsPane::Integrations,
                                    }),
                                    cx,
                                );
                            }),
                    )
                })
                .when(retryable, |strip| strip.child(self.retry("linear-retry")))
        });
        let account_retries = retryable && account.is_some();
        let forge = (!forges.is_empty()).then(|| {
            h_flex()
                .gap_3()
                .debug_selector(|| "issues-forge-failures".to_owned())
                .child(v_flex().flex_1().min_w_0().py_1().gap_1().children(forges))
                .when(!account_retries, |strip| {
                    strip.child(self.retry("issues-forge-retry"))
                })
        });
        (account.is_some() || forge.is_some()).then(|| {
            v_flex()
                .px_3()
                .py_1()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().secondary.opacity(0.45))
                .text_body()
                .children(account)
                .children(forge)
                .into_any_element()
        })
    }

    /// Returns the Retry button named `id`, which reads every list again.
    fn retry(&self, id: &'static str) -> Button {
        let retry = self.app.clone();
        Button::new(id)
            .outline()
            .dense()
            .label(words::RETRY)
            .on_click(move |_, _, cx| {
                retry.update(cx, AppState::reload_issues);
            })
    }
}
