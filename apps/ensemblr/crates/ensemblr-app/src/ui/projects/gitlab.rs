//! Open GitLab project (phase 28): the GitHub dialog's twin for `glab`. A
//! filter over the signed-in host's projects, one row each (GitLab's mark,
//! the full path, a Private or Internal pill, the description), a host
//! choice when `glab` is signed in to several, and a Location. Typing
//! `host/group/project` (groups nest) or a URL offers to clone that. The
//! clone, its log, its offline state and its failures are the GitHub
//! dialog's.

use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::settings::{CloneLine, ForgeRepoInfo, ForgeVisibility};
use ensemblr_client::{ClientError, ProjectInfo};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::Forge;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::Selectable as _;
use gpui_component::button::Button;
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex, v_flex,
};

use super::github::{
    AVATAR, Cloned, LOG_HEIGHT, LOG_MAX, ROW, VISIBLE, empty_state, log_box, opened, status,
};
use super::gitlab_input::{DEFAULT_HOST, Typed, parse, signed_in_hosts};
use super::{CONTROL, Loaded, confirm, field, footer, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, settings as gitlab_words, setup as words};
use crate::ui::forge_mark::forge_icon;
use crate::ui::setup::{PillTone, pill};

/// What the dialog keeps.
pub(crate) struct GitlabDialog {
    app: Entity<AppState>,
    env: EnvironmentId,
    filter: Entity<InputState>,
    text: String,
    /// The hosts `glab` is signed in to.
    hosts: Vec<String>,
    /// The host the list shows and a bare `group/project` goes to.
    host: String,
    repositories: Loaded<Vec<ForgeRepoInfo>>,
    /// The rows shown: `None` for the typed project, else an index into the
    /// repositories.
    shown: Rc<[Option<usize>]>,
    selected: usize,
    location: Option<PathBuf>,
    scroll: UniformListScrollHandle,
    cloning: bool,
    log: Vec<CloneLine>,
    dismissed: bool,
    log_scroll: ScrollHandle,
    scene_online: bool,
    _changed: Subscription,
}

impl GitlabDialog {
    /// The field that takes the keyboard once the dialog opens.
    pub(super) fn field(view: &Entity<Self>, cx: &App) -> Entity<InputState> {
        view.read(cx).filter.clone()
    }

    pub(super) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || gitlab_words::GITLAB_FILTER)
        });
        let changed = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                filter.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(cx);
            }
        });
        let env = crate::state::folders::own(&app, cx);
        let hosts = signed_in_hosts(
            crate::state::prefs::Prefs::get(cx)
                .and_then(|prefs| prefs.setup.read(cx).report().cloned())
                .as_ref(),
        );
        let host = hosts
            .first()
            .cloned()
            .unwrap_or_else(|| DEFAULT_HOST.to_owned());
        let mut dialog = Self {
            app,
            env,
            filter,
            text: String::new(),
            hosts,
            host,
            repositories: Loaded::Loading,
            shown: Rc::from(Vec::new()),
            selected: 0,
            location: None,
            scroll: UniformListScrollHandle::new(),
            cloning: false,
            log: Vec::new(),
            dismissed: false,
            log_scroll: ScrollHandle::new(),
            scene_online: false,
            _changed: changed,
        };
        dialog.load(cx);
        dialog
    }

    /// Whether the daemon answers: nothing clones without it.
    fn online(&self, cx: &App) -> bool {
        self.scene_online || crate::state::folders::link(&self.app, self.env, cx).is_some()
    }

    /// For a scene: draws the dialog as a connected daemon would, signed in
    /// to `hosts`.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_online(&mut self, hosts: Vec<String>, cx: &mut Context<'_, Self>) {
        self.scene_online = true;
        if let Some(first) = hosts.first() {
            self.host.clone_from(first);
        }
        self.hosts = hosts;
        cx.notify();
    }

    /// Asks `glab` for the host's projects, through the daemon.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            self.repositories = Loaded::Failed(failures::of(&ClientError::Disconnected));
            return;
        };
        if self.hosts.is_empty() {
            self.repositories = Loaded::Ready(Vec::new());
            return;
        }
        let (env, host) = (self.env, self.host.clone());
        let asked = {
            let host = host.clone();
            io.run(async move {
                client
                    .list_forge_repositories(Forge::Gitlab, host, None)
                    .await
            })
        };
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| match answer {
                _ if this.env != env || this.host != host => {}
                Ok(repositories) => this.receive(repositories, cx),
                Err(error) => {
                    this.repositories = Loaded::Failed(failures::of(&error));
                    this.refilter(cx);
                }
            });
        })
        .detach();
    }

    /// Takes the projects, as the daemon or a scene gives them.
    pub(crate) fn receive(&mut self, repositories: Vec<ForgeRepoInfo>, cx: &mut Context<'_, Self>) {
        self.repositories = Loaded::Ready(repositories);
        self.refilter(cx);
    }

    /// Sets the Location, as the scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_location(&mut self, location: PathBuf, cx: &mut Context<'_, Self>) {
        self.location = Some(location);
        cx.notify();
    }

    /// Shows a clone of row `selected` running with `log` so far, as the
    /// scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_cloning(
        &mut self,
        selected: usize,
        log: Vec<CloneLine>,
        cx: &mut Context<'_, Self>,
    ) {
        self.selected = selected;
        self.cloning = true;
        self.log.clear();
        for line in log {
            self.push(line, cx);
        }
    }

    /// Types `text` into the field, as the scenes and tests do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.filter
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        text.trim().clone_into(&mut self.text);
        self.refilter(cx);
    }

    /// The project the typed text names, on the chosen host.
    fn typed(&self) -> Option<Typed> {
        parse(&self.text, &self.hosts, &self.host)
    }

    /// Works the shown rows out again.
    fn refilter(&mut self, cx: &mut Context<'_, Self>) {
        let needle = self.text.to_lowercase();
        let listed = match &self.repositories {
            Loaded::Ready(repositories) => repositories.as_slice(),
            _ => &[],
        };
        let typed = self.typed();
        let exact = typed.as_ref().is_some_and(|typed| {
            typed.host == self.host
                && listed
                    .iter()
                    .any(|repository| repository.path.eq_ignore_ascii_case(&typed.path))
        });
        let mut shown: Vec<Option<usize>> = Vec::new();
        if typed.is_some() && !exact {
            shown.push(None);
        }
        shown.extend(
            listed
                .iter()
                .enumerate()
                .filter(|(_, repository)| {
                    needle.is_empty()
                        || repository.path.to_lowercase().contains(&needle)
                        || repository
                            .description
                            .as_ref()
                            .is_some_and(|text| text.to_lowercase().contains(&needle))
                })
                .map(|(at, _)| Some(at)),
        );
        self.shown = Rc::from(shown);
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// What row `at` clones.
    fn target(&self, at: usize) -> Option<String> {
        match self.shown.get(at)? {
            None => self.typed().map(|typed| typed.clone_target()),
            Some(index) => match &self.repositories {
                Loaded::Ready(repositories) => repositories.get(*index).map(|repository| {
                    Typed {
                        host: self.host.clone(),
                        path: repository.path.clone(),
                    }
                    .clone_target()
                }),
                _ => None,
            },
        }
    }

    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(-1, cx);
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(1, cx);
    }

    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.clone_selected(window, cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let count = self.shown.len();
        if count == 0 || self.cloning {
            return;
        }
        self.selected = (self.selected.cast_signed() + by)
            .rem_euclid(count.cast_signed())
            .cast_unsigned();
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Lists `host`'s projects instead.
    fn choose_host(&mut self, host: String, cx: &mut Context<'_, Self>) {
        if self.cloning || host == self.host {
            return;
        }
        self.host = host;
        self.repositories = Loaded::Loading;
        self.refilter(cx);
        self.load(cx);
    }

    /// Asks for another Location.
    fn choose_location(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let picked = crate::state::folders::pick(
            &self.app,
            self.env,
            crate::state::folders::Pick::folder_on(words::LOCATION.get()),
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let Some(path) = picked
                .await
                .and_then(|picked| picked.paths.into_iter().next())
            else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.location = Some(path);
                cx.notify();
            });
        })
        .detach();
    }

    /// Adds `line` to the log, in place of an open one before it.
    fn push(&mut self, line: CloneLine, cx: &mut Context<'_, Self>) {
        if self.log.last().is_some_and(|last| last.open) {
            self.log.pop();
        }
        self.log.push(line);
        if self.log.len() > LOG_MAX {
            self.log.drain(..self.log.len() - LOG_MAX);
        }
        self.log_scroll.scroll_to_bottom();
        cx.notify();
    }

    /// A click on row `at`: one selects it, a double click clones it.
    pub(super) fn pick(
        &mut self,
        at: usize,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.selected = at;
        if clicks >= 2 {
            self.clone_selected(window, cx);
        } else {
            cx.notify();
        }
    }

    /// Clones the selected project, its log shown as it runs, then opens the
    /// Project's first Workspace and closes.
    pub(super) fn clone_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.cloning {
            return;
        }
        let Some(repository) = self.target(self.selected) else {
            return;
        };
        let env = self.env;
        let Some((client, io)) = crate::state::folders::link(&self.app, env, cx) else {
            let why = failures::of(&ClientError::Disconnected);
            crate::state::toast::error(window.window_handle(), why, cx);
            return;
        };
        self.cloning = true;
        self.log.clear();
        cx.notify();
        let location = self.location.clone();
        let mut feed = io.forward(move |sender| async move {
            let done = client
                .clone_project_logged(repository, location, |line| {
                    let _gone = sender.send(Cloned::Line(line));
                })
                .await;
            let _gone = sender.send(Cloned::Done(done));
        });
        let (app, handle) = (self.app.clone(), window.window_handle());
        cx.spawn_in(window, async move |this, cx| {
            while let Some(cloned) = feed.recv().await {
                match cloned {
                    Cloned::Line(line) => {
                        let _gone = this.update(cx, |this, cx| this.push(line, cx));
                    }
                    Cloned::Done(done) => {
                        let shown = this
                            .update_in(cx, |this, window, cx| this.finish(&done, window, cx))
                            .unwrap_or(false);
                        let _closed = handle.update(cx, |_, window, cx| {
                            opened(&app, env, done, shown, window, cx);
                        });
                        return;
                    }
                }
            }
        })
        .detach();
    }

    /// The clone ended: the dialog closes on success, or keeps the failure
    /// in the log. Answers whether the dialog was still open.
    fn finish(
        &mut self,
        done: &Result<ProjectInfo, ClientError>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        self.cloning = false;
        if self.dismissed {
            return false;
        }
        match done {
            Ok(_) => window.close_dialog(cx),
            Err(error) => self.push(
                CloneLine {
                    text: failures::of(error),
                    open: false,
                    problem: true,
                },
                cx,
            ),
        }
        cx.notify();
        true
    }

    /// The user closed the dialog: a clone still running says it goes on.
    pub(super) fn closed(view: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let cloning = view.update(cx, |this, _| {
            this.dismissed = true;
            this.cloning
        });
        if cloning {
            window.push_notification(Notification::info(words::CLONE_GOES_ON), cx);
        }
    }

    /// The foot: Clone repo, or Cloning… while it runs.
    pub(super) fn foot(view: &Entity<Self>, cx: &App) -> AnyElement {
        let this = view.read(cx);
        let can_clone = this.target(this.selected).is_some();
        let busy = this.cloning.then_some(words::CLONING.get());
        let view = view.clone();
        footer(
            confirm("clone", words::CLONE.get(), busy)
                .disabled(!can_clone && !this.cloning)
                .on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| this.clone_selected(window, cx));
                }),
            cx,
        )
    }

    /// The host choice: one button per signed-in host, when there are two
    /// or more.
    fn host_field(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        (self.hosts.len() > 1).then(|| {
            let buttons = self.hosts.iter().enumerate().map(|(at, host)| {
                let chosen = host.clone();
                Button::new(("gitlab-host", at))
                    .outline()
                    .h(px(CONTROL))
                    .px_3()
                    .label(host.clone())
                    .selected(*host == self.host)
                    .disabled(self.cloning)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_host(chosen.clone(), cx);
                    }))
            });
            field(
                gitlab_words::GITLAB_HOST.get(),
                h_flex().gap_2().flex_wrap().children(buttons),
            )
            .into_any_element()
        })
    }

    /// The list's box: the rows, or one line saying why there are none.
    fn list(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let shown = Rc::clone(&self.shown);
        let count = shown.len();
        let log = if self.log.is_empty() { 0. } else { LOG_HEIGHT };
        let fits = ((window.viewport_size().height.as_f32() - 460. - log) / ROW)
            .floor()
            .clamp(2., VISIBLE);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole count between 2 and VISIBLE"
        )]
        let list_height = ensemblr_ui::dialog::list_height(count, ROW, fits as usize);
        let repositories: Rc<Vec<ForgeRepoInfo>> = Rc::new(match &self.repositories {
            Loaded::Ready(repositories) => repositories.clone(),
            _ => Vec::new(),
        });
        let typed = self.typed().map(|typed| typed.shown()).unwrap_or_default();
        let (selected, cloning) = (self.selected, self.cloning);
        let this = cx.entity().downgrade();
        let online = self.online(cx);
        let signed_out = self.hosts.is_empty();
        let body = match (&self.repositories, count) {
            _ if !online => empty_state(words::RECENT_OFFLINE.get(), cx),
            (Loaded::Loading, 0) => status(words::LOADING.get(), cx),
            (Loaded::Failed(why), 0) => empty_state(why, cx),
            (Loaded::Ready(_), 0) if signed_out => {
                empty_state(gitlab_words::GITLAB_SIGNED_OUT.get(), cx)
            }
            (Loaded::Ready(_), 0) => empty_state(gitlab_words::GITLAB_NO_PROJECTS.get(), cx),
            _ => div()
                .relative()
                .child(
                    uniform_list("gitlab-repositories", count, move |range, _, cx| {
                        range
                            .filter_map(|at| Some((at, *shown.get(at)?)))
                            .map(|(at, index)| {
                                let this = this.clone();
                                let row = match index {
                                    None => typed_row(&typed, cx),
                                    Some(index) => repositories.get(index).map_or_else(
                                        || div().into_any_element(),
                                        |repository| repository_row(repository, cx),
                                    ),
                                };
                                div()
                                    .id(SharedString::from(format!("gitlab-repository-{at}")))
                                    .h(px(ROW))
                                    .px_2()
                                    .rounded(cx.theme().radius)
                                    .when(at == selected, |row| row.bg(Fill::Selected.color(cx)))
                                    .when(at != selected && !cloning, |row| {
                                        row.hover(|row| row.bg(Fill::Hover.color(cx)))
                                    })
                                    .when(!cloning, |row| {
                                        row.cursor_pointer().on_click(move |click, window, cx| {
                                            let clicks = click.click_count();
                                            let _gone = this.update(cx, |this, cx| {
                                                this.pick(at, clicks, window, cx);
                                            });
                                        })
                                    })
                                    .child(row)
                                    .into_any_element()
                            })
                            .collect()
                    })
                    .h(list_height)
                    .track_scroll(&self.scroll),
                )
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
                .into_any_element(),
        };
        div()
            .w_full()
            .p_1()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .when(self.cloning, |list| list.opacity(0.5))
            .child(body)
            .into_any_element()
    }
}

impl Render for GitlabDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let list = self.list(window, cx);
        let offline = (!self.online(cx)).then(|| {
            ensemblr_ui::settings_parts::alert(
                IconName::CircleAlert,
                ensemblr_ui::theme::hues(cx).attention,
                failures::of(&ClientError::Disconnected),
                cx,
            )
        });
        let this = cx.entity().downgrade();
        let environment = super::environment_field(
            &self.app,
            "gitlab-env",
            self.env,
            move |env, cx| {
                let _gone = this.update(cx, |this, cx| {
                    if crate::ui::folder_browser::move_to(&mut this.env, env, this.cloning) {
                        this.location = None;
                        this.repositories = Loaded::Loading;
                        this.refilter(cx);
                        this.load(cx);
                    }
                });
            },
            cx,
        );
        v_flex()
            .w_full()
            .gap_4()
            .children(offline)
            .children(environment)
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .children(self.host_field(cx))
            .child(field(
                gitlab_words::GITLAB_ADDRESS.get(),
                Input::new(&self.filter)
                    .h(px(CONTROL))
                    .disabled(self.cloning),
            ))
            .child(field(gitlab_words::GITLAB_RECENT.get(), list))
            .child(field(
                words::LOCATION.get(),
                location_row(
                    self.location.as_deref(),
                    self.cloning,
                    cx.listener(|this, _, window, cx| this.choose_location(window, cx)),
                    cx,
                ),
            ))
            .when(!self.log.is_empty(), |form| {
                form.child(log_box(&self.log, &self.log_scroll, cx))
            })
    }
}

/// The row that clones what was typed.
fn typed_row(typed: &str, cx: &App) -> AnyElement {
    h_flex()
        .size_full()
        .gap_3()
        .child(
            h_flex()
                .flex_none()
                .size(px(AVATAR))
                .justify_center()
                .child(
                    forge_icon(Some(Forge::Gitlab))
                        .size(px(16.))
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(words::clone_typed(typed)),
        )
        .into_any_element()
}

/// A project: GitLab's mark, then its path and its visibility over its
/// description.
fn repository_row(repository: &ForgeRepoInfo, cx: &mut App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let pill_for = |visibility: ForgeVisibility, cx: &App| match visibility {
        ForgeVisibility::Private => Some(pill(PillTone::Neutral, words::PRIVATE, cx)),
        ForgeVisibility::Internal => {
            Some(pill(PillTone::Neutral, gitlab_words::GITLAB_INTERNAL, cx))
        }
        ForgeVisibility::Public => None,
    };
    h_flex()
        .size_full()
        .gap_3()
        .child(
            h_flex()
                .flex_none()
                .size(px(AVATAR))
                .justify_center()
                .child(
                    forge_icon(Some(Forge::Gitlab))
                        .size(px(16.))
                        .text_color(muted),
                ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .justify_center()
                .gap_1()
                .child(
                    h_flex()
                        .min_w_0()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(repository.path.clone()),
                        )
                        .children(pill_for(repository.visibility, cx)),
                )
                .when_some(repository.description.clone(), |row, description| {
                    row.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .text_color(muted)
                            .child(description),
                    )
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::{ForgeRepoInfo, ForgeVisibility};
    use crate::state::app::AppState;

    fn project(path: &str) -> ForgeRepoInfo {
        ForgeRepoInfo {
            path: path.to_owned(),
            description: None,
            visibility: ForgeVisibility::Private,
            updated_at: None,
        }
    }

    fn open(
        cx: &mut TestAppContext,
    ) -> (gpui::VisualTestContext, gpui::Entity<super::GitlabDialog>) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        let mut window = window.clone();
        let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
        let dialog = window.update(|window, cx| {
            let dialog = super::super::show_gitlab(&app, window, cx);
            dialog.update(cx, |dialog, cx| {
                dialog.as_online(
                    vec!["gitlab.com".to_owned(), "git.corp.example".to_owned()],
                    cx,
                );
                dialog.receive(
                    vec![project("acme/platform/api"), project("sam/dotfiles")],
                    cx,
                );
            });
            dialog
        });
        window.run_until_parked();
        (window, dialog)
    }

    #[gpui::test]
    fn a_nested_group_path_offers_a_typed_row_first(cx: &mut TestAppContext) {
        let (mut window, dialog) = open(cx);
        window.update(|window, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.type_text("acme/platform/tools/lint", window, cx);
            });
        });
        window.update(|_, cx| {
            let dialog = dialog.read(cx);
            assert_eq!(dialog.shown.first(), Some(&None));
            assert_eq!(
                dialog.target(0).as_deref(),
                Some("https://gitlab.com/acme/platform/tools/lint")
            );
        });
    }

    #[gpui::test]
    fn a_self_managed_url_clones_from_its_own_host(cx: &mut TestAppContext) {
        let (mut window, dialog) = open(cx);
        window.update(|window, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.type_text("https://git.corp.example/team/app.git", window, cx);
            });
        });
        window.update(|_, cx| {
            assert_eq!(
                dialog.read(cx).target(0).as_deref(),
                Some("https://git.corp.example/team/app")
            );
        });
    }

    #[gpui::test]
    fn bad_input_offers_no_typed_row_and_a_listed_project_stays_the_only_row(
        cx: &mut TestAppContext,
    ) {
        let (mut window, dialog) = open(cx);
        window.update(|window, cx| {
            dialog.update(cx, |dialog, cx| dialog.type_text("has space/x", window, cx));
        });
        window.update(|_, cx| assert!(dialog.read(cx).shown.is_empty()));
        window.update(|window, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.type_text("acme/platform/api", window, cx);
            });
        });
        window.update(|_, cx| {
            let dialog = dialog.read(cx);
            assert_eq!(dialog.shown.as_ref(), [Some(0)]);
            assert_eq!(
                dialog.target(0).as_deref(),
                Some("https://gitlab.com/acme/platform/api")
            );
        });
    }

    #[gpui::test]
    fn choosing_another_host_changes_where_a_bare_path_goes(cx: &mut TestAppContext) {
        let (mut window, dialog) = open(cx);
        window.update(|window, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.choose_host("git.corp.example".to_owned(), cx);
                dialog.type_text("team/app", window, cx);
            });
        });
        window.update(|_, cx| {
            assert_eq!(
                dialog.read(cx).target(0).as_deref(),
                Some("https://git.corp.example/team/app")
            );
        });
    }
}
