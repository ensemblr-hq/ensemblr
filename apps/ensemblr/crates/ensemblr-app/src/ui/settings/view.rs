//! [`SettingsView`] (phase 15 §1.1, §3.2, Builder C): the nav in the
//! sidebar's place and one pane in the content panel, built through the
//! registry the first time it shows and kept for the visit; Back and
//! Escape (in [`crate::command::settings::SETTINGS_CONTEXT`]) leave it once
//! nothing inside it is open; the block error over every You pane while
//! `config.json` doesn't parse.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeMap;

use ensemblr_client::settings::FileState;
use ensemblr_core::setup::CheckState;
use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::{chrome, settings_parts};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action as _, AnyElement, AnyView, App, AppContext as _, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::header::{self, Pick};
use super::nav;
use super::pane::{self, PaneContext};
use super::repo;
use crate::command::settings::{OpenConfigFile, RecheckSetup, SETTINGS_CONTEXT};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::config::ConfigModel;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::strings::environments as env_words;
use crate::strings::settings as names;
use crate::strings::settings_rows as words;

/// A built pane's key: the pane, its Project and the other Environment
/// whose settings it shows.
type PaneKey = (Pane, Option<ProjectId>, Option<EnvironmentId>);

/// What of the app's state Settings draws: the route, the selection that
/// picks the Repository panes' Project, and the Projects' names and origins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Seen {
    view: View,
    selected: Option<ensemblr_core::WorkspaceId>,
    projects: Vec<(ProjectId, String, Option<String>)>,
}

/// Settings, while it shows. The Main window makes it when Settings opens
/// and drops it when Settings closes.
pub(crate) struct SettingsView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    focus: FocusHandle,
    /// The panes built in this visit, by pane, Project and the Environment
    /// whose settings they show (`None`: this computer's).
    panes: BTreeMap<PaneKey, AnyView>,
    /// Other Environments' configs, each made the first time Settings
    /// names its Environment in this visit.
    configs: BTreeMap<EnvironmentId, Entity<ConfigModel>>,
    scroll: ScrollHandle,
    /// The Environment Settings names, when it isn't this computer's: the
    /// switcher sets it, and opening Settings from a Workspace on another
    /// Environment starts on that one.
    env: Option<EnvironmentId>,
    /// The route last shown, so one that names an Environment picks it once.
    routed: Option<Route>,
    /// The route the last pane was built for.
    shown: Option<PaneKey>,
    /// What of the app's state Settings shows: the view and the Projects.
    last_seen: Seen,
    /// Held for the visit: the app, the layout and each config Settings shows.
    subscriptions: Vec<Subscription>,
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
            // Closed, Settings names no Environment: Copy settings to… from
            // the palette copies this computer's.
            cx.on_release(|_, cx| cx.set_global(header::Editing(None))),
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
            configs: BTreeMap::new(),
            scroll: ScrollHandle::new(),
            env: None,
            routed: None,
            shown: None,
            last_seen: Seen::default(),
            subscriptions,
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

    /// The other Environment `pane` shows the settings of: the one Settings
    /// names, for a pane that shows one Environment's settings; `None` for
    /// this computer's.
    fn edited(&self, pane: Pane, cx: &App) -> Option<EnvironmentId> {
        if !pane.per_environment() {
            return None;
        }
        let choices = self.app.read(cx).environment_choices();
        header::editing(&choices, self.env)
            .filter(|choice| !choice.own)
            .map(|choice| choice.id)
    }

    /// `env`'s config: this computer's for `None`, else the one this visit
    /// made for it, made now if it has none yet.
    fn config(
        &mut self,
        env: Option<EnvironmentId>,
        cx: &mut Context<'_, Self>,
    ) -> Option<Entity<ConfigModel>> {
        let own = Prefs::get(cx).map(|prefs| prefs.config.clone());
        let Some(env) = env else {
            return own;
        };
        if let Some(config) = self.configs.get(&env) {
            return Some(config.clone());
        }
        let io = own.and_then(|own| own.read(cx).io().cloned());
        let app = self.app.clone();
        let config = cx.new(|cx| ConfigModel::elsewhere(app, io, env, cx));
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx
            .try_global::<header::ElsewhereFixture>()
            .map(|it| it.0.clone())
        {
            config.update(cx, |config, cx| config.receive(fixture, cx));
        }
        // Settings says the config is on its way until it arrives.
        self.subscriptions
            .push(cx.observe(&config, |_, _, cx| cx.notify()));
        self.configs.insert(env, config.clone());
        Some(config)
    }

    /// What of the app's state Settings shows now, read through `cx`.
    fn seen(&self, cx: &App) -> Seen {
        let app = self.app.read(cx);
        Seen {
            view: app.view(),
            selected: app.selected(),
            projects: app
                .store()
                .projects()
                .map(|project| {
                    let origin = project.origin.clone();
                    (project.id, project.name.to_string(), origin)
                })
                .collect(),
        }
    }

    /// The route shown now, and its Project.
    fn route(&self, cx: &App) -> (Route, Option<ProjectId>) {
        let app = self.app.read(cx);
        let route = match app.view() {
            View::Settings(route) => route,
            View::Workspace | View::Board | View::History | View::Issues | View::Onboarding => {
                Route::default()
            }
        };
        let project = route
            .pane
            .is_repo()
            .then(|| nav::project_of(route, app))
            .flatten();
        (route, project)
    }

    /// Builds the pane the route shows, the first time it shows: panes
    /// live for the visit, as Concierge's do. Issues and Memory live only while
    /// they show: each follows a feed, and what Issues shows may change without
    /// one, so it asks afresh each time.
    fn build_shown(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (route, project) = self.route(cx);
        if self.routed != Some(route) {
            if route.env.is_some() {
                self.edit(route.env, cx);
            }
            self.routed = Some(route);
        }
        let env = self.edited(route.pane, cx);
        // Copy settings to… copies from what the page shows.
        if cx.try_global::<header::Editing>() != Some(&header::Editing(env)) {
            cx.set_global(header::Editing(env));
        }
        let key = (route.pane, project, env);
        if self.shown != Some(key) {
            if let Some(left) = self.shown.replace(key)
                && matches!(left.0, Pane::RepoIssues | Pane::Memory | Pane::RepoMemory)
            {
                self.panes.remove(&left);
            }
            self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        }
        if self.panes.contains_key(&key) {
            return;
        }
        let context = PaneContext {
            app: self.app.clone(),
            project,
            scroll: self.scroll.clone(),
            config: self.config(env, cx),
        };
        let view = pane::build(route.pane, &context, window, cx);
        self.panes.insert(key, view);
    }

    /// The error over every You pane while the shown Environment's
    /// `config.json` doesn't parse. Another Environment's file is opened
    /// and checked on that computer, so its error has no buttons.
    fn block_error(config: &Entity<ConfigModel>, cx: &App) -> Option<AnyElement> {
        let config = config.read(cx);
        let elsewhere = config.is_elsewhere();
        let snapshot = config.snapshot()?;
        let FileState::Unparseable { line, column } = snapshot.file else {
            return None;
        };
        let when = snapshot
            .last_good_at_ms
            .map(|at| words::ago(ensemblr_ui::clock::now_ms(cx), at));
        let failed = ensemblr_ui::theme::hues(cx).failed;
        // The arrows turn while any setup check runs.
        let checking = super::diagnostics::setup_report(cx).is_some_and(|report| {
            report
                .checks
                .iter()
                .any(|check| check.state == CheckState::Running)
        });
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
                        .when(!elsewhere, |words| {
                            words.child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        Button::new("unparseable-open")
                                            .outline()
                                            .dense()
                                            .label(words::OPEN_CONFIG)
                                            .on_click(|_, window, cx| {
                                                window.dispatch_action(
                                                    OpenConfigFile.boxed_clone(),
                                                    cx,
                                                );
                                            }),
                                    )
                                    .child(
                                        Refresh::new("unparseable-check", checking)
                                            .map(|button| {
                                                button.ghost().dense().tip(words::CHECK_AGAIN)
                                            })
                                            .on_click(|_, window, cx| {
                                                window.dispatch_action(
                                                    RecheckSetup.boxed_clone(),
                                                    cx,
                                                );
                                            }),
                                    ),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    /// What shows in place of another Environment's pane until its config
    /// arrives: that it is on its way, or that the Environment can't be
    /// reached.
    fn waiting(&self, env: EnvironmentId, cx: &App) -> Option<AnyElement> {
        let config = self.configs.get(&env)?;
        if config.read(cx).snapshot().is_some() {
            return None;
        }
        let choices = self.app.read(cx).environment_choices();
        let choice = choices.iter().find(|choice| choice.id == env)?;
        let line = if choice.ready && !config.read(cx).refused() {
            env_words::reading(&choice.name)
        } else {
            env_words::unreachable(&choice.name)
        };
        Some(
            div()
                .debug_selector(|| "environment-settings-waiting".to_owned())
                .px(px(ensemblr_ui::space::CARD))
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(line)
                .into_any_element(),
        )
    }

    /// The content panel for `route`'s pane about `project`: its column,
    /// centred, scrolling. `pick` picks the Environment a You pane edits and
    /// `cx` reads the app.
    ///
    /// The column is the one every Settings page shares, Concierge's too. The
    /// scrollbar sits at the pane's edge, outside the centred column, so it
    /// never lies on it; the pane's probe is outside the scroll, so it stays
    /// where the pane shows.
    fn content(
        &self,
        route: Route,
        project: Option<ProjectId>,
        pick: &Pick,
        cx: &App,
    ) -> AnyElement {
        let env = self.edited(route.pane, cx);
        let waiting = env.and_then(|env| self.waiting(env, cx));
        let pane = if waiting.is_some() {
            None
        } else {
            self.panes.get(&(route.pane, project, env)).cloned()
        };
        let switcher = if route.pane.is_repo() {
            project.and_then(|project| header::copies(&self.app, route, project, cx))
        } else {
            route
                .pane
                .per_environment()
                .then(|| header::switcher(&self.app, self.env, pick, cx))
                .flatten()
        };
        let shown = match env {
            Some(env) => self.configs.get(&env).cloned(),
            None => Prefs::get(cx).map(|prefs| prefs.config.clone()),
        };
        let error = (!route.pane.is_repo() && route.pane != Pane::About)
            .then(|| shown.and_then(|config| Self::block_error(&config, cx)))
            .flatten();
        let line = Some(words::pane_line(route.pane)).filter(|line| !line.is_empty());
        let action = pane.as_ref().and_then(|pane| {
            repo::title_action(pane, cx).or_else(|| super::memory::title_action(pane, cx))
        });
        let trailing = (switcher.is_some() || action.is_some()).then(|| {
            h_flex()
                .items_center()
                .gap_2()
                .children(switcher)
                .children(action)
                .into_any_element()
        });
        let scrolling = div()
            .id("settings-pane")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(settings_parts::page_with(
                names::pane_name(route.pane),
                line.map(IntoElement::into_any_element),
                trailing,
                settings_parts::sections()
                    .children(error)
                    .children(waiting)
                    .children(pane),
                false,
                cx,
            ));
        div()
            .relative()
            .size_full()
            .probe("settings-pane")
            .child(scrolling)
            .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
            .into_any_element()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // A pick of another Environment shows a pane built for it.
        self.build_shown(window, cx);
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
