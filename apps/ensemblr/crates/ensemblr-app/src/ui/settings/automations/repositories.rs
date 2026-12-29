//! Repositories: every repository that declares an automation, on every
//! connected Machine, two lines each. A line opens that repository's page; no
//! switch is here, so approval stays where the user sees what they approve.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{group, note, section};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{YouAutomations, show_page};
use crate::model::View;
use crate::model::automations::overview::{Now, Repository};
use crate::model::automations::status::{Cause, Hold};
use crate::strings::automations as automation_words;
use crate::strings::automations_page as words;
use crate::ui::settings::nav::project_of;

impl YouAutomations {
    /// The section, with the line for Machines that can't be reached under it.
    /// Its own line, on changing a Machine, shows only when one is `shared`,
    /// which is in a Fleet.
    pub(super) fn repositories(&self, shared: bool, cx: &Context<'_, Self>) -> AnyElement {
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let overview = self.app.read(cx).automation_overview(now);
        let lines: Vec<AnyElement> = overview
            .repositories
            .iter()
            .enumerate()
            .map(|(index, repository)| self.line(index, repository, cx))
            .collect();
        let line = (shared && !lines.is_empty()).then(|| words::REPOSITORIES_LINE.get());
        let body = if lines.is_empty() {
            self.empty(overview.reading, cx)
        } else {
            group(lines, cx)
                .probe("automations-repositories")
                .into_any_element()
        };
        let missing = (!overview.unreachable.is_empty())
            .then(|| note(words::missing(&overview.unreachable.join(", ")), cx).px_4());
        section(
            words::REPOSITORIES.get(),
            line,
            v_flex().gap_2().child(body).children(missing),
            cx,
        )
        .into_any_element()
    }

    /// One repository: its name and what it does now, then its Machine and its
    /// latest run.
    fn line(&self, index: usize, repository: &Repository, cx: &Context<'_, Self>) -> AnyElement {
        let body = v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(headline(repository, cx))
            .child(
                h_flex()
                    .justify_between()
                    .items_start()
                    .gap_3()
                    .child(note(repository.runs_on.clone(), cx))
                    .children(repository.latest.as_ref().map(|latest| {
                        note(words::status(latest), cx)
                            .flex_1()
                            .min_w_0()
                            .text_right()
                            .whitespace_normal()
                    })),
            );
        let (env, project, app) = (repository.env, repository.project, self.app.clone());
        Button::new(("automations-repository", index))
            .probe(format!("automations-repository-{index}"))
            .ghost()
            .w_full()
            .h_auto()
            .px_4()
            .py_2()
            .child(
                h_flex().w_full().gap_3().text_left().child(body).child(
                    Icon::new(IconName::ChevronRight)
                        .small()
                        .text_color(cx.theme().muted_foreground),
                ),
            )
            .on_click(move |_, _, cx| show_page(&app, env, project, cx))
            .into_any_element()
    }

    /// The card with no repository in it: still being read, or none declares
    /// one, with the way to the page of the repository Settings is about.
    fn empty(&self, reading: bool, cx: &App) -> AnyElement {
        let card = v_flex().gap_1().px_4().py_3();
        let card = if reading {
            card.child(note(automation_words::LOADING.get(), cx))
        } else {
            card.child(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .child(words::NONE.get()),
            )
            .child(note(words::NONE_HINT.get(), cx))
            .children(self.open_page(cx))
        };
        group(vec![card.into_any_element()], cx).into_any_element()
    }

    /// The button that opens the Automations page of the repository Settings
    /// is about; nothing when there is no repository.
    fn open_page(&self, cx: &App) -> Option<AnyElement> {
        let app = self.app.read(cx);
        let View::Settings(route) = app.view() else {
            return None;
        };
        let project = project_of(route, app)?;
        let name = app.retained_project(project)?.name.to_string();
        let (env, state) = (app.project_key(project).env, self.app.clone());
        let open = Button::new("automations-open-page")
            .probe("automations-open-page")
            .dense()
            .outline()
            .label(words::open_automations_of(&name))
            .on_click(move |_, _, cx| show_page(&state, env, project, cx));
        Some(h_flex().pt_2().child(open).into_any_element())
    }
}

/// A repository's name and what it does now.
fn headline(repository: &Repository, cx: &App) -> gpui::Div {
    let (warns, said) = said(&repository.now);
    let color = if warns {
        cx.theme().warning
    } else {
        cx.theme().muted_foreground
    };
    h_flex()
        .justify_between()
        .items_start()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(SharedString::from(repository.name.clone())),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_right()
                .whitespace_normal()
                .text_body()
                .text_color(color)
                .child(SharedString::from(said)),
        )
}

/// What a repository does now, and whether it needs the user.
fn said(now: &Now) -> (bool, String) {
    match now {
        Now::CantRun(Cause::Held(hold)) if !matches!(hold, Hold::SharedIssues { .. }) => {
            (true, words::CANT_RUN_SEE.get().to_owned())
        }
        Now::CantRun(cause) if cause.stops() => (true, words::cant_run(&words::status(cause))),
        Now::CantRun(cause) => (false, words::status(cause)),
        Now::Failing => (true, words::FAILING.get().to_owned()),
        Now::AtWork(count) => (false, words::at_work(*count)),
        Now::Off => (false, words::TURNED_OFF.get().to_owned()),
        Now::Idle => (false, words::IDLE.get().to_owned()),
    }
}
