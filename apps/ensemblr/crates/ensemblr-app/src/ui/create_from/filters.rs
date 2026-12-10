//! The Issues toolbar and organization labels in Create from…

use std::collections::BTreeSet;

use ensemblr_client::integrations::{LinearAccountInfo, LinearAccountState};
use ensemblr_core::integrations::{LinearOrganizationId, TrackerIssue, TrackerKey};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::h_flex;
use gpui_component::menu::DropdownMenu as _;

use super::CreateFrom;
use crate::state::app::AppState;
use crate::strings::create_from as words;

/// How much room either filter can take for a long organization or project name.
const FILTER_LABEL_WIDTH: f32 = 160.;

/// A choice in one of the Issues toolbar's menus.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum IssueFilter {
    /// An organization, or every connected organization.
    Organization(Option<LinearOrganizationId>),
    /// A Linear project name, or every project.
    Project(Option<String>),
}

impl CreateFrom {
    /// Builds both filter menus for the Issues toolbar from the accounts and rows
    /// available in `cx`, followed by Refresh.
    pub(super) fn issue_toolbar(&self, cx: &Context<'_, Self>) -> AnyElement {
        let accounts = organizations(self.app.read(cx)).collect::<Vec<_>>();
        let projects = self.linear_project_names(cx);
        let linear_project = self.linear_project(cx);
        let all_organizations = crate::strings::integrations::linear::ALL_ORGANIZATIONS;
        let mut toolbar = h_flex().w_full().justify_end().gap_1();
        if accounts.len() >= 2 {
            let choices = std::iter::once((
                IssueFilter::Organization(None),
                all_organizations.to_string(),
            ))
            .chain(accounts.into_iter().map(|account| {
                (
                    IssueFilter::Organization(Some(account.organization.clone())),
                    account.organization_name.clone(),
                )
            }))
            .collect();
            toolbar = toolbar.child(Self::filter_menu(
                "create-from-organization",
                IssueFilter::Organization(self.made_at.3.clone()),
                choices,
                all_organizations.get(),
                cx,
            ));
        }
        let choices = std::iter::once((
            IssueFilter::Project(None),
            words::ALL_LINEAR_PROJECTS.to_string(),
        ))
        .chain(
            projects
                .into_iter()
                .map(|name| (IssueFilter::Project(Some(name.clone())), name)),
        )
        .collect();
        toolbar
            .child(Self::filter_menu(
                "create-from-linear-project",
                IssueFilter::Project(linear_project),
                choices,
                words::ALL_LINEAR_PROJECTS.get(),
                cx,
            ))
            .child(self.refresh_issues(cx))
            .into_any_element()
    }

    /// The Linear project names the Issues toolbar offers: those of the
    /// issues this repository takes, within the chosen organization.
    pub(super) fn linear_project_names(&self, cx: &App) -> BTreeSet<String> {
        let organization = &self.made_at.3;
        self.app
            .read(cx)
            .trackers
            .backlog
            .issues()
            .iter()
            .filter(|issue| issue.takers.contains(&self.project))
            .filter(|issue| {
                organization.as_ref().is_none_or(|selected| {
                    matches!(&issue.key, TrackerKey::Linear { organization, .. } if organization == selected)
                })
            })
            .filter_map(|issue| issue.project_name.clone())
            .collect()
    }

    /// The remembered Linear project filter, or none when it is not among
    /// the choices the toolbar offers for this repository and organization.
    pub(super) fn linear_project(&self, cx: &App) -> Option<String> {
        let remembered = self.app.read(cx).create_from.linear_project.clone()?;
        self.linear_project_names(cx)
            .contains(&remembered)
            .then_some(remembered)
    }

    /// Builds the Issues Refresh button using the Backlog's state in `cx`.
    fn refresh_issues(&self, cx: &App) -> AnyElement {
        let app = self.app.clone();
        let refreshing = app.read(cx).trackers.backlog.refreshing;
        Refresh::new("create-from-refresh", refreshing)
            .map(|button| {
                button
                    .ghost()
                    .dense()
                    .tip(crate::strings::integrations::trackers::REFRESH)
            })
            .on_click(move |_, window, cx| {
                crate::state::trackers::refresh(&app, Some(window.window_handle()), cx);
            })
            .into_any_element()
    }

    /// A menu of labeled `choices` with `selected` checked, under a button
    /// identified by `id`. Uses `fallback` when the selected value has no row,
    /// and `cx` to route choices back to the dialog.
    fn filter_menu(
        id: &'static str,
        selected: IssueFilter,
        choices: Vec<(IssueFilter, String)>,
        fallback: &str,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let label = choices
            .iter()
            .find(|(choice, _)| *choice == selected)
            .map_or(fallback, |(_, label)| label)
            .to_owned();
        let button_label = label.clone();
        let picker = cx.entity().downgrade();
        Button::new(id)
            .ghost()
            .dense()
            .child(
                div()
                    .max_w(px(FILTER_LABEL_WIDTH))
                    .min_w_0()
                    .truncate()
                    .child(button_label),
            )
            .tip(label)
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                choices
                    .iter()
                    .fold(Menu::new(), |rows, (choice, label)| {
                        let checked = *choice == selected;
                        let (choice, picker) = (choice.clone(), picker.clone());
                        rows.row(Row::new(label.clone()).checked(checked).on_click(
                            move |_, _, cx| {
                                let _gone = picker
                                    .update(cx, |picker, cx| picker.filter(choice.clone(), cx));
                            },
                        ))
                    })
                    .build(menu, window, cx)
            })
            .into_any_element()
    }

    /// Remembers the Issues toolbar `choice` and updates the visible rows through `cx`.
    pub(super) fn filter(&mut self, choice: IssueFilter, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, _| match choice {
            IssueFilter::Organization(id) => app.create_from.organization = id,
            IssueFilter::Project(name) => app.create_from.linear_project = name,
        });
        self.refilter(false, cx);
    }
}

/// Iterates the connected Linear organizations in `app`.
pub(super) fn organizations(app: &AppState) -> impl Iterator<Item = &LinearAccountInfo> {
    app.linear()
        .info
        .iter()
        .flat_map(|info| &info.linear)
        .filter(|account| account.state == LinearAccountState::Connected)
}

/// The `issue`'s Linear project and, when `multiple` organizations are
/// connected, its organization. The organization comes first for truncation.
pub(super) fn issue_tag(issue: &TrackerIssue, multiple: bool) -> Option<SharedString> {
    let organization = issue.organization_name.as_deref().filter(|_| multiple);
    match (organization, issue.project_name.as_deref()) {
        (Some(organization), Some(project)) => Some(format!("{organization} · {project}").into()),
        (Some(label), None) | (None, Some(label)) => Some(label.to_owned().into()),
        (None, None) => None,
    }
}
