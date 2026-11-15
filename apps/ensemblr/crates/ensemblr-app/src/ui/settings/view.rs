//! [`SettingsView`] (phase 15 §1.1, §3.2, Builder C): the nav in the
//! sidebar's place and one pane in the content panel, built through the
//! registry the first time it shows and kept for the visit; Back and
//! Escape (in [`crate::command::settings::SETTINGS_CONTEXT`]) leave it once
//! nothing inside it is open; the block error over every You pane while
//! `config.json` doesn't parse.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeMap;

use ensemblr_client::settings::FileState;
use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::{chrome, settings_parts};
use gpui::{
    Action as _, AnyElement, AnyView, App, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::header::{self, Pick};
use super::nav;
use super::pane::{self, PaneContext};
use crate::command::settings::{OpenConfigFile, RecheckSetup, SETTINGS_CONTEXT};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::strings::settings as names;
use crate::strings::settings_rows as words;

/// What of the app's state Settings draws: the route, the selection that
/// picks the Repository panes' Project, and the Projects' names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Seen {
    view: View,
    selected: Option<ensemblr_core::WorkspaceId>,
    projects: Vec<(ProjectId, String)>,
}

/// Settings, while it shows. The Main window makes it when Settings opens
/// and drops it when Settings closes.
pub(crate) struct SettingsView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    focus: FocusHandle,
    /// The panes built in this visit, by pane and Project.
    panes: BTreeMap<(Pane, Option<ProjectId>), AnyView>,
    scroll: ScrollHandle,
    /// The Environment Settings names, when it isn't this computer's: the
    /// switcher sets it, and opening Settings from a Workspace on another
    /// Environment starts on that one.
    env: Option<EnvironmentId>,
    /// The route the last pane was built for.
    shown: Option<(Pane, Option<ProjectId>)>,
    /// What of the app's state Settings shows: the view and the Projects.
    last_seen: Seen,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for SettingsView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsView")
            .field("panes", &self.panes.len())
            .field("shown", &self.shown)
            .finish_non_exhaustive()
    }
}

impl SettingsView {
    /// Settings for `app`, laid out as `layout` says.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut subscriptions = vec![
            // The app notifies at every streamed line; Settings draws again
            // only when where it is, or the Projects it names, change.
            cx.observe_in(&app, window, |this, _, window, cx| {
                let seen = this.seen(cx);
                if seen != this.last_seen {
                    this.last_seen = seen;
                    this.build_shown(window, cx);
                    cx.notify();
                }
            }),
            cx.observe(&layout, |_, _, cx| cx.notify()),
        ];
        if let Some(prefs) = Prefs::get(cx) {
            let config = prefs.config.clone();
            subscriptions.push(cx.observe(&config, |_, _, cx| cx.notify()));
        }
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut view = Self {
            app,
            layout,
            focus,
            panes: BTreeMap::new(),
            scroll: ScrollHandle::new(),
            env: None,
            shown: None,
            last_seen: Seen::default(),
            _subscriptions: subscriptions,
        };
        view.env = view.workspace_environment(cx);
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(start) = cx.try_global::<header::StartEditing>().map(|start| start.0) {
            view.env = Some(start);
            cx.remove_global::<header::StartEditing>();
        }
        cx.set_global(header::Editing(view.env));
        view.last_seen = view.seen(cx);
        view.build_shown(window, cx);
        view
    }

    /// The Environment of the selected Workspace, when it isn't this
    /// computer's.
    fn workspace_environment(&self, cx: &App) -> Option<EnvironmentId> {
        let app = self.app.read(cx);
        let env = app.selected().map(|workspace| app.key(workspace).env)?;
        let choices = app.environment_choices();
        choices
            .iter()
            .find(|choice| choice.id == env && !choice.own)
            .map(|choice| choice.id)
    }

    /// Settings edits `env`'s settings from now on; `None` is this
    /// computer's.
    fn edit(&mut self, env: Option<EnvironmentId>, cx: &mut Context<'_, Self>) {
        if self.env != env {
            self.env = env;
            cx.set_global(header::Editing(env));
            cx.notify();
        }
    }

    /// What of the app's state Settings shows now.
    fn seen(&self, cx: &App) -> Seen {
        let app = self.app.read(cx);
        Seen {
            view: app.view(),
            selected: app.selected(),
            projects: app
                .store()
                .projects()
                .map(|project| (project.id, project.name.to_string()))
                .collect(),
        }
    }

    /// The route shown now, and its Project.
    fn route(&self, cx: &App) -> (Route, Option<ProjectId>) {
        let app = self.app.read(cx);
        let route = match app.view() {
            View::Settings(route) => route,
            View::Workspace
            | View::Board
            | View::History
            | View::Linear
            | View::Cutover
            | View::Onboarding => Route::default(),
        };
        let project = route
            .pane
            .is_repo()
            .then(|| nav::project_of(route, app))
            .flatten();
        (route, project)
    }

    /// Builds the pane the route shows, the first time it shows: panes
    /// live for the visit, as Concierge's do.
    fn build_shown(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (route, project) = self.route(cx);
        let key = (route.pane, project);
        if self.shown != Some(key) {
            self.shown = Some(key);
            self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        }
        if self.panes.contains_key(&key) {
            return;
        }
        let context = PaneContext {
            app: self.app.clone(),
            project,
            scroll: self.scroll.clone(),
        };
        let view = pane::build(route.pane, &context, window, cx);
        self.panes.insert(key, view);
    }

    /// The error over every You pane while `config.json` doesn't parse.
    fn block_error(cx: &App) -> Option<AnyElement> {
        let config = Prefs::get(cx)?.config.read(cx);
        let snapshot = config.snapshot()?;
        let FileState::Unparseable { line, column } = snapshot.file else {
            return None;
        };
        let when = snapshot
            .last_good_at_ms
            .map(|at| words::ago(ensemblr_ui::clock::now_ms(cx), at));
        let failed = ensemblr_ui::theme::hues(cx).failed;
        Some(
            h_flex()
                .debug_selector(|| "settings-unparseable".to_owned())
                .items_start()
                .gap_3()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(
                    div().pt(px(2.)).child(
                        Icon::new(IconName::TriangleAlert)
                            .small()
                            .text_color(failed),
                    ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .child(div().text_body().child(words::unparseable(
                            line,
                            column,
                            when.as_deref(),
                        )))
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("unparseable-open")
                                        .outline()
                                        .dense()
                                        .label(words::OPEN_CONFIG)
                                        .on_click(|_, window, cx| {
                                            window
                                                .dispatch_action(OpenConfigFile.boxed_clone(), cx);
                                        }),
                                )
                                .child(
                                    Button::new("unparseable-check")
                                        .ghost()
                                        .dense()
                                        .label(words::CHECK_AGAIN)
                                        .on_click(|_, window, cx| {
                                            window.dispatch_action(RecheckSetup.boxed_clone(), cx);
                                        }),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The content panel: the pane's column, centred, scrolling.
    fn content(
        &self,
        route: Route,
        project: Option<ProjectId>,
        pick: &Pick,
        cx: &App,
    ) -> AnyElement {
        let choices = self.app.read(cx).environment_choices();
        let other = header::editing(&choices, self.env).filter(|choice| !choice.own);
        // Another Environment's own settings aren't edited from here: its
        // Environments pane is this computer's list, and the rest says how
        // to copy.
        let elsewhere = other
            .filter(|_| route.pane != Pane::Environments)
            .map(|choice| {
                let pick = std::rc::Rc::clone(pick);
                header::elsewhere(&choice.name, move |_, cx| pick(None, cx), cx)
            });
        let pane = if elsewhere.is_some() {
            None
        } else {
            self.panes.get(&(route.pane, project)).cloned()
        };
        let bar = header::bar(&self.app, self.env, pick, cx);
        let error = (!route.pane.is_repo() && route.pane != Pane::About)
            .then(|| Self::block_error(cx))
            .flatten();
        let line = Some(words::pane_line(route.pane)).filter(|line| !line.is_empty());
        let scrolling = div()
            .id("settings-pane")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            // The column every Settings page shares, Concierge's too.
            .child(settings_parts::page(
                names::pane_name(route.pane),
                line.map(IntoElement::into_any_element),
                settings_parts::sections()
                    .children(bar)
                    .children(error)
                    .children(elsewhere)
                    .children(pane),
                cx,
            ));
        // Probed outside the scroll, so the probe stays where the pane shows.
        div()
            .relative()
            .size_full()
            .probe("settings-pane")
            .child(scrolling)
            // The column is centred, so the bar at the pane's edge never
            // sits on it.
            .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (route, project) = self.route(cx);
        let this = cx.entity().downgrade();
        let pick: Pick = std::rc::Rc::new(move |env, cx| {
            let _gone = this.update(cx, |this, cx| this.edit(env, cx));
        });
        let width = self.layout.read(cx).saved().sidebar_width;
        h_flex()
            .id("settings")
            .key_context(SETTINGS_CONTEXT)
            .track_focus(&self.focus)
            .flex_1()
            .min_h_0()
            .size_full()
            .child(div().w(px(width)).h_full().flex_none().child(nav::nav(
                route,
                nav::project_of(route, self.app.read(cx)),
                &self.app,
                cx,
            )))
            .child(chrome::panel(
                false,
                self.content(route, project, &pick, cx),
                cx,
            ))
    }
}

#[cfg(test)]
mod tests;
