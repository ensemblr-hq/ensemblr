//! You → Automations: the default Machine, every repository that declares an
//! automation and how many issues each Machine works on at once (ADR 0315).

mod at_once;
pub(crate) mod default_machine;
mod repositories;

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Task, Window,
};
use gpui_component::v_flex;

use super::pane::PaneContext;
use crate::model::View;
use crate::model::automation_machines::joined;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::automation_overview::follow_automations;

/// The page.
pub(crate) struct YouAutomations {
    app: Entity<AppState>,
    /// Why each Machine's last limit was refused.
    failures: BTreeMap<EnvironmentId, String>,
    /// The Machines a limit is being saved on.
    saving: BTreeSet<EnvironmentId>,
    /// Whether the limits of the choice are shown.
    limits_open: bool,
    /// Why the last "Stop waiting" was refused.
    give_up_failure: Option<default_machine::GiveUpFailure>,
    _following: (Subscription, Task<()>),
}

/// The pane's view.
pub(super) fn pane(context: &PaneContext, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    cx.new(|cx| YouAutomations::new(app, cx)).into()
}

/// Shows Repository → Automations of `project` on `env` in `app`.
fn show_page(app: &Entity<AppState>, env: EnvironmentId, project: ProjectId, cx: &mut App) {
    app.update(cx, |app, cx| {
        let route = Route {
            project: Some(project),
            env: Some(env),
            ..Route::opened_from(app.view(), Pane::RepoAutomations)
        };
        app.show(View::Settings(route), cx);
    });
}

impl YouAutomations {
    /// The page over `app`.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let following = follow_automations::<Self>(&app, |_, cx| cx.notify(), cx);
        Self {
            app,
            failures: BTreeMap::new(),
            saving: BTreeSet::new(),
            limits_open: false,
            give_up_failure: None,
            _following: following,
        }
    }
}

impl Render for YouAutomations {
    /// The page: the default Machine, every repository and the issues at once.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let shared = joined(&self.app.read(cx).automation_machines(None));
        v_flex()
            .gap_6()
            .children(shared.then(|| self.default_machine(cx)))
            .child(self.repositories(shared, cx))
            .child(self.at_once(cx))
    }
}
