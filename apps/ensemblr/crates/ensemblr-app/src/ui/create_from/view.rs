//! The Create from view and its source list state.

use super::*;
use ensemblr_ui::probe::Probe as _;
/// What the dialog draws: its bar, its list and its status line.
impl CreateFrom {
    /// Builds the source tabs and destination Project picker in `cx`.
    pub(super) fn bar(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let forge = forge_of(&self.app, self.project, cx);
        let tabs = Tab::ALL.map(|tab| {
            Button::new(SharedString::from(format!("create-from-{tab:?}")))
                .ghost()
                .dense()
                .label(words::tab(tab, forge))
                .selected(self.tab == tab)
                .disabled(self.creating.is_some() && self.tab != tab)
                .on_click(cx.listener(move |this, _, window, cx| this.show_tab(tab, window, cx)))
        });
        h_flex()
            .w_full()
            .gap_1()
            .children(tabs)
            .child(div().flex_1())
            .child(self.project_picker(cx))
            .children(self.machine_picker(cx))
            .into_any_element()
    }

    /// Builds the picker of the Machine that makes the Workspace in `cx`,
    /// `None` while the app has only one. It is off while one is made.
    fn machine_picker(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let picker = cx.entity().downgrade();
        let app = self.app.read(cx);
        Some(crate::ui::environments::picker::for_new(
            "create-from-machine",
            app.machines(self.project, self.destination(app))?,
            (self.creating.is_some(), |button| button.ghost()),
            move |env, cx| {
                let _gone = picker.update(cx, |picker, cx| picker.choose_machine(env, cx));
            },
        ))
    }

    /// Builds the destination button and menu in `cx`, listing each Project
    /// once even when several Environments hold a clone.
    fn project_picker(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let projects = repository_choices(app);
        let chosen = crate::model::project::merge(app.project_stores())
            .into_iter()
            .find(|project| project.holds(self.project))
            .map_or(self.project, |project| project.rep());
        let name = app
            .retained_project(self.project)
            .map(|project| project.name.as_str().to_owned())
            .unwrap_or_default();
        let tinted = app.connected_copy(chosen).unwrap_or(chosen);
        let avatar = project_avatar(&self.app.clone(), tinted, px(AVATAR), cx);
        let (picker, chosen) = (cx.entity().downgrade(), chosen);
        let held = self.creating.is_some();
        pick_button(
            Button::new("create-from-project")
                .probe("create-from-project")
                .ghost()
                .dense()
                .font_weight(FontWeight::MEDIUM)
                .tip(words::REPOSITORY_TIP)
                .child(div().mr_1().child(avatar)),
            name,
            Anchor::TopLeft,
            held,
            projects,
            move |_, (id, name), _| PickRow::plain(name.clone(), *id == chosen),
            move |&(id, _), _, cx| {
                let _gone = picker.update(cx, |picker, cx| picker.choose_project(id, cx));
            },
        )
        .into_any_element()
    }

    /// Returns why the list is empty, and the way out, using the source
    /// state in `cx`. Only a search narrows a list to nothing: a filter is
    /// offered and kept only while an issue is under it.
    pub(super) fn status(&self, cx: &App) -> Note {
        let narrowed = !self.text.is_empty();
        let forge = forge_of(&self.app, self.project, cx);
        let nothing = || words::nothing(self.tab, narrowed, forge);
        let waiting = match self.tab {
            Tab::PullRequests => waiting(&self.pulls),
            Tab::Branches => waiting(&self.branches),
            Tab::Issues => {
                let app = self.app.read(cx);
                return held_back(app, self.project).unwrap_or_else(|| {
                    if narrowed {
                        Note::plain(nothing())
                    } else {
                        nothing_waiting(app, nothing())
                    }
                });
            }
        };
        Note::plain(waiting.unwrap_or_else(nothing))
    }
}

impl Render for CreateFrom {
    /// Renders the dialog body with its search actions wired through `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let bar = self.bar(cx);
        let list = self.list(cx);
        let cut_failure = self.cut_failure(cx);
        v_flex()
            .w_full()
            .gap_2()
            .pt(px(space::DIALOG))
            .px(px(space::DIALOG))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .child(
                div().debug_selector(|| SEARCH.to_owned()).child(
                    Input::new(&self.search)
                        .disabled(self.creating.is_some())
                        .prefix(Icon::new(IconName::Search).small()),
                ),
            )
            .child(bar)
            .when(self.tab == Tab::Issues, |view| {
                view.child(self.issue_toolbar(cx))
            })
            .child(
                v_flex()
                    .child(div().h(px(1.)).mx(px(-space::DIALOG)).bg(cx.theme().border))
                    .child(ensemblr_ui::result_list::list(list).debug_selector(|| LIST.to_owned())),
            )
            .children(cut_failure)
    }
}

/// The inputs the rows follow: the Store's and the destination Backlog's
/// revisions, whether the repository's issues are of two organizations or
/// more, and the remembered organization when it is among them.
pub(super) fn revisions(app: &Entity<AppState>, project: ProjectId, cx: &App) -> Revisions {
    let app = app.read(cx);
    let organizations = organizations(taken(app, project));
    let multiple = organizations.len() >= 2;
    let organization = app.create_from.organization.as_ref().filter(|selected| {
        multiple
            && organizations
                .iter()
                .any(|(organization, _)| organization == *selected)
    });
    (
        app.store().revision(),
        app.backlog_for(project).map_or(0, Backlog::revision),
        multiple,
        organization.cloned(),
    )
}
