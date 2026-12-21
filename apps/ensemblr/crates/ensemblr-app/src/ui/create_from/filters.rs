//! The Issues toolbar and organization labels in Create from…

use std::collections::BTreeMap;

use ensemblr_client::integrations::{LinearAccountInfo, TrackerAccountState};
use ensemblr_core::integrations::{LinearOrganizationId, TrackerIssue};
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

use gpui::prelude::FluentBuilder as _;

use super::CreateFrom;
use crate::model::create_from::LinearProject;
use crate::state::app::AppState;
use crate::strings::create_from as words;

/// How much room either filter can take for a long organization or project name.
const FILTER_LABEL_WIDTH: f32 = 160.;

/// A choice in one of the Issues toolbar's menus.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum IssueFilter {
    /// An organization, or every connected organization.
    Organization(Option<LinearOrganizationId>),
    /// A Linear project, or every project.
    Project(Option<LinearProject>),
}

impl CreateFrom {
    /// Builds both filter menus for the Issues toolbar from the accounts and rows
    /// available in `cx`, followed by Refresh.
    pub(super) fn issue_toolbar(&self, cx: &Context<'_, Self>) -> AnyElement {
        let accounts = organizations(self.app.read(cx)).collect::<Vec<_>>();
        let projects = self.linear_project_choices(cx);
        let linear_project = self.linear_project(cx);
        let offers_projects = offers_linear_projects(self.app.read(cx).trackers.backlog.issues());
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
                .map(|(project, label)| (IssueFilter::Project(Some(project)), label)),
        )
        .collect();
        toolbar
            .when(offers_projects, |toolbar| {
                toolbar.child(Self::filter_menu(
                    "create-from-linear-project",
                    IssueFilter::Project(linear_project),
                    choices,
                    words::ALL_LINEAR_PROJECTS.get(),
                    cx,
                ))
            })
            .child(self.refresh_issues(cx))
            .into_any_element()
    }

    /// The Linear projects the Issues toolbar offers, each with its label:
    /// those of the issues this repository takes, within the chosen
    /// organization, keyed by organization and name. While several
    /// organizations are connected and none is chosen, a label leads with
    /// its organization.
    pub(super) fn linear_project_choices(&self, cx: &App) -> Vec<(LinearProject, String)> {
        let (_, _, multiple, organization) = &self.made_at;
        let mut found: BTreeMap<LinearProject, String> = BTreeMap::new();
        for issue in self
            .app
            .read(cx)
            .trackers
            .backlog
            .issues()
            .iter()
            .filter(|issue| issue.takers.contains(&self.project))
        {
            let Some(project) = LinearProject::of(issue) else {
                continue;
            };
            if organization
                .as_ref()
                .is_some_and(|selected| *selected != project.organization)
            {
                continue;
            }
            let label = match (
                &issue.owner.as_ref().map(|owner| owner.name.clone()),
                *multiple && organization.is_none(),
            ) {
                (Some(organization), true) => format!("{organization} · {}", project.name),
                _ => project.name.clone(),
            };
            found.entry(project).or_insert(label);
        }
        let mut choices: Vec<_> = found.into_iter().collect();
        choices.sort_by(|(_, one), (_, other)| one.cmp(other));
        choices
    }

    /// The remembered Linear project filter, or none when it is not among
    /// the choices the toolbar offers for this repository and organization.
    pub(super) fn linear_project(&self, cx: &App) -> Option<LinearProject> {
        let remembered = self.app.read(cx).create_from.linear_project.clone()?;
        self.linear_project_choices(cx)
            .iter()
            .any(|(project, _)| *project == remembered)
            .then_some(remembered)
    }

    /// Forgets the stored Linear project once the Backlog has loaded and the
    /// choices no longer hold it, so an issue that brings the project back
    /// doesn't silently narrow the rows again. `cx` updates the app.
    pub(super) fn forget_missing_linear_project(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let missing = app.trackers.backlog.loaded
            && app.create_from.linear_project.is_some()
            && self.linear_project(cx).is_none();
        if missing {
            self.app
                .update(cx, |app, _| app.create_from.linear_project = None);
        }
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
    /// Choosing an organization clears a remembered Linear project of another one.
    pub(super) fn filter(&mut self, choice: IssueFilter, cx: &mut Context<'_, Self>) {
        self.app.update(cx, |app, _| match choice {
            IssueFilter::Organization(id) => {
                let preferences = &mut app.create_from;
                if let (Some(selected), Some(project)) = (&id, &preferences.linear_project)
                    && project.organization != *selected
                {
                    preferences.linear_project = None;
                }
                preferences.organization = id;
            }
            IssueFilter::Project(project) => app.create_from.linear_project = project,
        });
        self.refilter(false, cx);
    }
}

/// Iterates the connected Linear organizations in `app`.
pub(crate) fn organizations(app: &AppState) -> impl Iterator<Item = &LinearAccountInfo> {
    app.issues()
        .info
        .iter()
        .flat_map(|info| &info.linear)
        .filter(|account| account.state == TrackerAccountState::Connected)
}

/// The `issue`'s Linear project and, when `multiple` organizations are
/// connected, its organization. The organization comes first for truncation.
pub(super) fn issue_tag(issue: &TrackerIssue, multiple: bool) -> Option<SharedString> {
    let organization = issue
        .owner
        .as_ref()
        .map(|owner| owner.name.as_str())
        .filter(|_| multiple);
    match (organization, issue.project_name.as_deref()) {
        (Some(organization), Some(project)) => Some(format!("{organization} · {project}").into()),
        (Some(label), None) | (None, Some(label)) => Some(label.to_owned().into()),
        (None, None) => None,
    }
}

/// Returns whether `issues` should retain Linear's project menu; only a Kaneo-only list hides it.
fn offers_linear_projects(issues: &[TrackerIssue]) -> bool {
    use ensemblr_core::integrations::TrackerKey;
    !issues
        .iter()
        .any(|issue| matches!(issue.key, TrackerKey::Kaneo { .. }))
        || issues
            .iter()
            .any(|issue| matches!(issue.key, TrackerKey::Linear { .. }))
}

#[cfg(test)]
mod tests {
    /// Verifies empty and Linear-only lists retain the menu while Kaneo-only lists hide it.
    #[test]
    fn linear_project_filter_survives_without_named_projects() {
        let model = crate::ui::snapshots::issues_view::kaneo_fixture(false);
        assert!(super::offers_linear_projects(&[]));
        assert!(!super::offers_linear_projects(&model.issues[..1]));
        assert!(super::offers_linear_projects(&model.issues));
        assert!(super::offers_linear_projects(&model.issues[1..]));
    }
}
