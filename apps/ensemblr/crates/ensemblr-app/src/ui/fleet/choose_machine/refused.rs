//! Why a choice is refused before the click: two repositories that can take
//! the same issues would run on two Machines. The dialog names both and what
//! they share, offers to run both on the chosen Machine, and links to each
//! one's Issues.

use ensemblr_core::ProjectId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::alert_of;
use gpui::{AnyElement, App, Context, IntoElement as _, ParentElement as _, Styled as _};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::ChooseMachine;
use crate::model::View;
use crate::model::automation_machines::card::card;
use crate::model::automation_machines::scope::{Clash, Scope, clash};
use crate::model::settings::{Pane, Route};
use crate::strings::automation_machines as words;
use crate::strings::automations::shared_source;

impl ChooseMachine {
    /// Why the choice would be refused, by the Fleet's list the app holds.
    pub(super) fn clash(&self, cx: &App) -> Option<Clash> {
        let app = self.app.read(cx);
        let target = card(&app.automation_machines(None))
            .members
            .into_iter()
            .find(|member| member.env == self.env)?
            .key;
        let fleet = app.fleet();
        let list = fleet.list()?;
        let by = fleet.own_key().unwrap_or(target);
        clash(list, &self.scope, target, by)
    }

    /// The refusal of `clash`, with its ways out.
    pub(super) fn refused(&self, clash: &Clash, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let (first, second) = (
            app.repository_name(&clash.moving),
            app.repository_name(&clash.staying),
        );
        let machine = self.target_name(cx);
        let (source, name) = shared_source(&clash.from);
        let said = v_flex()
            .gap_2()
            .child(words::shared(&first, &second, source, name))
            .child(words::shared_fix(&machine, &second));
        let links = [(&clash.moving, first), (&clash.staying, second)]
            .into_iter()
            .enumerate()
            .filter_map(|(index, (key, repository))| {
                let (_, project) = app.repository_project(key)?;
                Some(self.issues_link(index, project, &repository, cx))
            });
        let ways: Vec<AnyElement> = links.collect();
        v_flex()
            .gap_3()
            .child(alert_of(
                IconName::TriangleAlert,
                cx.theme().warning,
                said,
                cx,
            ))
            .child(h_flex().flex_wrap().gap_2().children(ways))
            .into_any_element()
    }

    /// The choice that runs both repositories of a refusal on the Machine,
    /// which the dialog's button then offers; `None` without a refusal, or when
    /// one of them has no `origin` to name.
    pub(super) fn together(&self, cx: &App) -> Option<Scope> {
        self.scope.together(&self.clash(cx)?)
    }

    /// The button that leaves for the Issues page of `project`, called
    /// `repository`.
    fn issues_link(
        &self,
        index: usize,
        project: ProjectId,
        repository: &str,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let app = self.app.clone();
        Button::new(("choose-machine-issues", index))
            .probe(format!("choose-machine-issues-{index}"))
            .dense()
            .outline()
            .label(words::issues_of(repository))
            .on_click(cx.listener(move |_, _, window, cx| {
                ensemblr_ui::dialog::dismiss(window, cx);
                app.update(cx, |app, cx| {
                    let route = Route {
                        project: Some(project),
                        env: Some(app.project_key(project).env),
                        ..Route::opened_from(app.view(), Pane::RepoIssues)
                    };
                    app.show(View::Settings(route), cx);
                });
            }))
            .into_any_element()
    }
}
