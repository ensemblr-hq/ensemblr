//! The Issues toolbar and organization labels in Create from…

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex};

use super::{Act, CreateFrom};
use crate::model::create_from::{self, IssueOrganization, IssueProject};
use crate::state::app::AppState;
use crate::strings::create_from as words;
use crate::ui::integrations::issues::pickers::{self, Choice, TrackerMark};

/// A choice in one of the Issues toolbar's menus.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum IssueFilter {
    /// An organization, or every connected organization.
    Organization(Option<IssueOrganization>),
    /// A project, or every project.
    Project(Option<IssueProject>),
}

/// The issues `project`'s repository takes among those of the Backlog its
/// own Environment follows: the only ones whose organizations and projects
/// are worth offering.
pub(crate) fn taken(app: &AppState, project: ProjectId) -> impl Iterator<Item = &TrackerIssue> {
    app.backlog_issues_for(project)
        .iter()
        .filter(move |issue| issue.takers.contains(&project))
}

/// The mark and name of the tracker `organization` belongs to; none for
/// every organization's.
fn mark_of(organization: Option<&IssueOrganization>) -> TrackerMark {
    organization.map(|organization| (organization.service.icon(), organization.service.name()))
}

impl CreateFrom {
    /// Builds both filter menus for the Issues toolbar from the organizations
    /// and projects of the rows available in `cx`, followed by Refresh, after the count of the rows listed.
    pub(super) fn issue_toolbar(&self, cx: &Context<'_, Self>) -> AnyElement {
        let organizations = self.organization_choices(cx);
        let projects = self.project_choices(cx);
        let project = self.issue_project(cx);
        let count = self.rows.len();
        let mut toolbar = h_flex().w_full().gap_1().when(count > 0, |toolbar| {
            toolbar.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(crate::strings::integrations::trackers::picker_count(count)),
            )
        });
        toolbar = toolbar.child(div().flex_1());
        if self.made_at.2 {
            toolbar = toolbar.child(self.organization_menu(organizations, cx));
        }
        toolbar
            .child(Self::project_menu(
                projects,
                project,
                self.creating.is_some(),
                cx,
            ))
            .child(self.refresh_issues(cx))
            .into_any_element()
    }

    /// The issues the toolbar's menus are built from: those the repository
    /// takes, or, while a Workspace is made, those of the rows held, so each
    /// filter keeps the choice it had.
    fn offered<'a>(&'a self, cx: &'a App) -> Vec<&'a TrackerIssue> {
        if self.creating.is_none() {
            return taken(self.app.read(cx), self.project).collect();
        }
        self.rows
            .iter()
            .filter_map(|line| match &line.act {
                Act::Issue(issue) => Some(issue.as_ref()),
                Act::Source(_) => None,
            })
            .collect()
    }

    /// The organizations the Issues toolbar offers, each with its name: those
    /// of the issues this repository takes.
    pub(super) fn organization_choices(&self, cx: &App) -> Vec<(IssueOrganization, String)> {
        create_from::organizations(self.offered(cx))
    }

    /// The projects the Issues toolbar offers, each with its label: those of
    /// the issues this repository takes, within the chosen organization,
    /// keyed by service, organization and project. While several
    /// organizations are in play and none is chosen, a label leads with its
    /// organization.
    pub(super) fn project_choices(&self, cx: &App) -> Vec<(IssueProject, String)> {
        let (_, _, multiple, organization) = &self.made_at;
        create_from::projects(self.offered(cx), organization.as_ref(), *multiple)
    }

    /// The remembered project filter, or none when it is not among the
    /// choices the toolbar offers for this repository and organization.
    pub(super) fn issue_project(&self, cx: &App) -> Option<IssueProject> {
        let remembered = self.app.read(cx).create_from.project.clone()?;
        self.project_choices(cx)
            .iter()
            .any(|(project, _)| *project == remembered)
            .then_some(remembered)
    }

    /// Forgets the stored project once the destination's Backlog has loaded
    /// and the choices no longer hold it, so an issue that brings the
    /// project back doesn't silently narrow the rows again. `cx` updates the
    /// app.
    pub(super) fn forget_missing_project(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let missing = app
            .backlog_for(self.project)
            .is_some_and(|backlog| backlog.loaded)
            && app.create_from.project.is_some()
            && self.issue_project(cx).is_none();
        if missing {
            self.app.update(cx, |app, _| app.create_from.project = None);
        }
    }

    /// The organization menu over `organizations`, each row leading with its
    /// service's mark, "All" first. It is greyed while a Workspace is made.
    fn organization_menu(
        &self,
        organizations: Vec<(IssueOrganization, String)>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let all = crate::strings::integrations::linear::ALL_ORGANIZATIONS;
        let chosen = self.made_at.3.clone();
        let label = organizations
            .iter()
            .find(|(organization, _)| Some(organization) == chosen.as_ref())
            .map_or_else(|| all.to_string(), |(_, label)| label.clone());
        let choices: Vec<Choice<Option<IssueOrganization>>> =
            std::iter::once((None, all.to_string()))
                .chain(
                    organizations
                        .into_iter()
                        .map(|(organization, label)| (Some(organization), label)),
                )
                .filter(|_| self.creating.is_none())
                .collect();
        let picker = cx.entity().downgrade();
        let menu = pickers::marked_picker(
            "create-from-organization",
            &label,
            mark_of(chosen.as_ref()),
            choices,
            |organization| mark_of(organization.as_ref()),
            Some(chosen),
            move |choice, cx| {
                let _gone = picker.update(cx, |picker, cx| {
                    picker.filter(IssueFilter::Organization(choice), cx);
                });
            },
        );
        div()
            .probe("create-from-organization")
            .child(menu)
            .into_any_element()
    }

    /// The project menu over `projects`, `chosen` ticked, each row leading
    /// with its service's mark, "All" first. With no project to choose, or
    /// while `held` says a Workspace is made, it stays in place, greyed out.
    fn project_menu(
        projects: Vec<(IssueProject, String)>,
        chosen: Option<IssueProject>,
        held: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let label = projects
            .iter()
            .find(|(project, _)| Some(project) == chosen.as_ref())
            .map_or_else(
                || words::ALL_PROJECTS.to_string(),
                |(_, label)| label.clone(),
            );
        let mark = |project: &Option<IssueProject>| {
            mark_of(project.as_ref().map(|project| &project.organization))
        };
        let shown = mark(&chosen);
        let all = (!projects.is_empty()).then(|| (None, words::ALL_PROJECTS.to_string()));
        let choices: Vec<Choice<Option<IssueProject>>> = all
            .into_iter()
            .chain(
                projects
                    .into_iter()
                    .map(|(project, label)| (Some(project), label)),
            )
            .filter(|_| !held)
            .collect();
        let picker = cx.entity().downgrade();
        let menu = pickers::marked_picker(
            "create-from-project-filter",
            &label,
            shown,
            choices,
            mark,
            Some(chosen),
            move |choice, cx| {
                let _gone = picker.update(cx, |picker, cx| {
                    picker.filter(IssueFilter::Project(choice), cx);
                });
            },
        );
        div()
            .probe("create-from-project-filter")
            .child(menu)
            .into_any_element()
    }

    /// Returns whether Refresh is disabled in `cx`: the destination's Backlog
    /// can't be read now.
    pub(super) fn refresh_off(&self, cx: &App) -> bool {
        let app = self.app.read(cx);
        app.backlog_offline(app.project_key(self.project).env)
    }

    /// Builds the Issues Refresh button using the Backlog's state in `cx`.
    fn refresh_issues(&self, cx: &App) -> AnyElement {
        let app = self.app.clone();
        let env = app.read(cx).project_key(self.project).env;
        let refreshing = app
            .read(cx)
            .backlog_in(env)
            .is_some_and(|backlog| backlog.refreshing);
        let offline = self.refresh_off(cx);
        let button = Refresh::new("create-from-refresh", refreshing)
            .map(|button| {
                button
                    .ghost()
                    .dense()
                    .disabled(offline)
                    .tip(crate::strings::integrations::trackers::REFRESH)
            })
            .on_click(move |_, window, cx| {
                crate::state::trackers::refresh_in(&app, env, Some(window.window_handle()), cx);
            });
        div()
            .debug_selector(|| "create-from-refresh".to_owned())
            .child(button)
            .into_any_element()
    }

    /// Remembers the Issues toolbar `choice` and updates the visible rows through `cx`.
    /// Choosing an organization clears a remembered project of another one.
    /// Does nothing while a Workspace is being made.
    pub(super) fn filter(&mut self, choice: IssueFilter, cx: &mut Context<'_, Self>) {
        if self.creating.is_some() {
            return;
        }
        self.app.update(cx, |app, _| match choice {
            IssueFilter::Organization(id) => {
                let preferences = &mut app.create_from;
                if let (Some(selected), Some(project)) = (&id, &preferences.project)
                    && project.organization != *selected
                {
                    preferences.project = None;
                }
                preferences.organization = id;
            }
            IssueFilter::Project(project) => app.create_from.project = project,
        });
        self.held = false;
        self.refilter(false, cx);
    }
}

/// The `issue`'s project and, when `multiple` organizations are in play,
/// its organization. The organization comes first for truncation.
pub(crate) fn issue_tag(issue: &TrackerIssue, multiple: bool) -> Option<SharedString> {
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
