//! Open GitHub project (phase 15 §1.6): a filter over the user's `gh`
//! repositories in a virtualized list (the owner's avatar, the name, a
//! Private pill, the description), a Location that overrides the root's
//! `repos/`, and Clone repo. Typing `owner/name` or a URL offers to clone
//! that. While it clones the form is disabled and git's log runs under it;
//! a failure stays in the log and the form comes back. It ends with the
//! new Project's first Workspace open.

use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::settings::{CloneLine, GhRepo};
use ensemblr_client::{ClientError, ProjectInfo};
use ensemblr_core::EnvironmentId;
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, WindowExt as _, h_flex, v_flex,
};

use super::{CONTROL, Loaded, confirm, field, footer, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, setup as words};
use crate::ui::avatar::owner_avatar;
use crate::ui::setup::{PillTone, pill};

/// A repository's row.
pub(super) const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// The most rows the list shows, each whole, when the window has room.
pub(super) const VISIBLE: f32 = 4.;

/// The avatar in a row.
pub(super) const AVATAR: f32 = 28.;

/// A log line's height, in the mono font at 12 pixels.
const LOG_LINE: f32 = ensemblr_ui::type_ramp::SMALL.line;

/// The lines the log shows at once.
const LOG_ROWS: f32 = 5.;

/// The log's height: its lines, its padding and its border.
pub(super) const LOG_HEIGHT: f32 = LOG_LINE * LOG_ROWS + 18.;

/// The most log lines kept; git's own are a few dozen.
pub(super) const LOG_MAX: usize = 500;

/// What a clone hands back while it runs.
pub(super) enum Cloned {
    /// A line of its log.
    Line(CloneLine),
    /// How it ended.
    Done(Result<ProjectInfo, ClientError>),
}

/// What the dialog keeps.
pub(crate) struct GithubDialog {
    app: Entity<AppState>,
    /// The Environment the repository is cloned on.
    env: EnvironmentId,
    filter: Entity<InputState>,
    text: String,
    repositories: Loaded<Vec<GhRepo>>,
    /// The rows shown: `None` for the typed repository, else an index into
    /// the repositories.
    shown: Rc<[Option<usize>]>,
    selected: usize,
    location: Option<PathBuf>,
    scroll: UniformListScrollHandle,
    cloning: bool,
    /// The clone's log, shown once a clone started.
    log: Vec<CloneLine>,
    /// The user closed the dialog; a clone still running finishes without it.
    dismissed: bool,
    log_scroll: ScrollHandle,
    /// A scene's daemon, which answers though no client runs.
    scene_online: bool,
    _changed: Subscription,
}

impl GithubDialog {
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
            InputState::new(window, cx).placeholder_following(window, cx, || words::GITHUB_FILTER)
        });
        let changed = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                filter.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(cx);
            }
        });
        let env = crate::state::folders::own(&app, cx);
        let mut dialog = Self {
            app,
            env,
            filter,
            text: String::new(),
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

    /// For a scene: draws the dialog as a connected daemon would.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_online(&mut self, cx: &mut Context<'_, Self>) {
        self.scene_online = true;
        cx.notify();
    }

    /// Asks `gh` for the repositories, through the daemon.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            // Nothing to ask: say so instead of loading for ever.
            self.repositories = Loaded::Failed(failures::of(&ClientError::Disconnected));
            return;
        };
        let asked = io.run(async move { client.list_gh_repositories(None).await });
        // An answer from an Environment the dialog has left isn't shown.
        let env = self.env;
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| match answer {
                _ if this.env != env => {}
                Ok(repositories) => this.receive(repositories, cx),
                Err(error) => {
                    this.repositories = Loaded::Failed(failures::of(&error));
                    this.refilter(cx);
                }
            });
        })
        .detach();
    }

    /// Takes the repositories, as the daemon or a scene gives them.
    pub(crate) fn receive(&mut self, repositories: Vec<GhRepo>, cx: &mut Context<'_, Self>) {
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

    /// Works the shown rows out again.
    fn refilter(&mut self, cx: &mut Context<'_, Self>) {
        let needle = self.text.to_lowercase();
        let mut shown: Vec<Option<usize>> = Vec::new();
        let listed = match &self.repositories {
            Loaded::Ready(repositories) => repositories.as_slice(),
            _ => &[],
        };
        let exact = listed
            .iter()
            .any(|repository| repository.name_with_owner.eq_ignore_ascii_case(&self.text));
        if typed_repository(&self.text) && !exact {
            shown.push(None);
        }
        shown.extend(
            listed
                .iter()
                .enumerate()
                .filter(|(_, repository)| {
                    needle.is_empty()
                        || repository.name_with_owner.to_lowercase().contains(&needle)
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

    /// The repository row `at` stands for.
    fn repository(&self, at: usize) -> Option<String> {
        match self.shown.get(at)? {
            None => Some(self.text.clone()),
            Some(index) => match &self.repositories {
                Loaded::Ready(repositories) => repositories
                    .get(*index)
                    .map(|repository| repository.name_with_owner.clone()),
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

    /// Enter and Ctrl+Enter (⌘↩) both clone.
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

    /// Adds `line` to the log, in place of an open one before it, and
    /// shows the end.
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

    /// A click on row `at`: one selects it, a double click clones it, as
    /// Enter and the Clone button do.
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

    /// Clones the selected repository, its log shown as it runs, then
    /// opens the Project's first Workspace and closes.
    pub(super) fn clone_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.cloning {
            return;
        }
        let Some(repository) = self.repository(self.selected) else {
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
        // The clone outlives the dialog: closed mid-clone, its Project still
        // gets its first Workspace, and a failure becomes a toast.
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

    /// The clone ended: with the dialog still open it closes on success,
    /// or leaves the failure in the log and the form usable again. Answers
    /// whether the dialog was still open.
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

    /// The list's box: the rows, or one line saying why there are none.
    fn list(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let shown = Rc::clone(&self.shown);
        let count = shown.len();
        let log = if self.log.is_empty() { 0. } else { LOG_HEIGHT };
        // Whole rows only: a sliced one reads as a clipping fault.
        let fits = ((window.viewport_size().height.as_f32() - 460. - log) / ROW)
            .floor()
            .clamp(2., VISIBLE);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole count between 2 and VISIBLE"
        )]
        let list_height = ensemblr_ui::dialog::list_height(count, ROW, fits as usize);
        let repositories: Rc<Vec<GhRepo>> = Rc::new(match &self.repositories {
            Loaded::Ready(repositories) => repositories.clone(),
            _ => Vec::new(),
        });
        let typed = self.text.clone();
        let (selected, cloning) = (self.selected, self.cloning);
        let app = self.app.clone();
        let this = cx.entity().downgrade();
        let online = self.online(cx);
        let body = match (&self.repositories, count) {
            // The banner over the form says why; the list says what waits.
            _ if !online => empty_state(words::RECENT_OFFLINE.get(), cx),
            (Loaded::Loading, 0) => status(words::LOADING.get(), cx),
            (Loaded::Failed(why), 0) => empty_state(why, cx),
            (Loaded::Ready(_), 0) => empty_state(words::NO_REPOSITORIES.get(), cx),
            _ => div()
                .relative()
                .child(
                    uniform_list("github-repositories", count, move |range, _, cx| {
                        range
                            .filter_map(|at| Some((at, *shown.get(at)?)))
                            .map(|(at, index)| {
                                let this = this.clone();
                                let row = match index {
                                    None => typed_row(&typed, cx),
                                    Some(index) => repositories.get(index).map_or_else(
                                        || div().into_any_element(),
                                        |repository| repository_row(&app, repository, cx),
                                    ),
                                };
                                div()
                                    .id(SharedString::from(format!("repository-{at}")))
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

    /// The clone's log: git's lines in the mono font, one row each, failures
    /// in red, kept scrolled to the end. The padding sits outside the part
    /// that scrolls, which is whole rows tall, so no row shows cut in half.
    fn log_box(&self, cx: &App) -> AnyElement {
        log_box(&self.log, &self.log_scroll, cx)
    }
}

/// The clone's log box: `log`'s lines, kept scrolled by `scroll`.
pub(super) fn log_box(log: &[CloneLine], scroll: &ScrollHandle, cx: &App) -> AnyElement {
    {
        let theme = cx.theme();
        div()
            .w_full()
            .h(px(LOG_HEIGHT))
            .p_2()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius_lg)
            .font_family(theme.mono_font_family.clone())
            .text_small()
            .child(
                v_flex()
                    .id("clone-log")
                    .w_full()
                    .h(px(LOG_LINE * LOG_ROWS))
                    .overflow_y_scroll()
                    .track_scroll(scroll)
                    .children(log.iter().map(|line| {
                        div()
                            .w_full()
                            .h(px(LOG_LINE))
                            .flex_none()
                            .truncate()
                            .text_color(if line.problem {
                                theme.danger
                            } else {
                                theme.foreground
                            })
                            .child(line.text.clone())
                    })),
            )
            .into_any_element()
    }
}

/// A finished clone, whether or not its dialog is still `shown`: the
/// Project's first Workspace opens; a failure the closed dialog can't show
/// becomes a toast.
pub(super) fn opened(
    app: &Entity<AppState>,
    env: EnvironmentId,
    done: Result<ProjectInfo, ClientError>,
    shown: bool,
    window: &mut Window,
    cx: &mut App,
) {
    match done {
        Ok(project) => {
            crate::state::folders::open_first_workspace(
                app,
                env,
                project.id,
                window.window_handle(),
                cx,
            );
        }
        Err(error) if !shown => {
            window.push_notification(Notification::error(failures::of(&error)), cx);
        }
        Err(_) => {}
    }
}

/// Whether `text` names a repository to clone: `owner/name` or a URL.
fn typed_repository(text: &str) -> bool {
    if text.starts_with("https://") || text.starts_with("git@") {
        return text.contains('/');
    }
    let mut parts = text.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let fine = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    };
    fine(owner) && fine(name)
}

impl Render for GithubDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let list = self.list(window, cx);
        // Without the daemon nothing can be cloned: the banner Create
        // Project shows, over the form.
        let offline = (!self.online(cx)).then(|| {
            ensemblr_ui::settings_parts::alert(
                IconName::CircleAlert,
                ensemblr_ui::theme::hues(cx).attention,
                failures::of(&ClientError::Disconnected),
                cx,
            )
        });
        v_flex()
            .w_full()
            .gap_4()
            .children(offline)
            .children(self.environment_field(cx))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .child(field(
                words::REPOSITORY_URL.get(),
                Input::new(&self.filter)
                    .h(px(CONTROL))
                    .disabled(self.cloning),
            ))
            .child(field(words::RECENT.get(), list))
            .child(field(
                words::LOCATION.get(),
                location_row(
                    self.location.as_deref(),
                    self.cloning,
                    cx.listener(|this, _, window, cx| this.choose_location(window, cx)),
                    cx,
                ),
            ))
            .when(!self.log.is_empty(), |form| form.child(self.log_box(cx)))
    }
}

impl GithubDialog {
    /// The choice of Environment to clone on, when there is one.
    fn environment_field(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let this = cx.entity().downgrade();
        super::environment_field(
            &self.app,
            "github-env",
            self.env,
            move |env, cx| {
                let _gone = this.update(cx, |this, cx| this.switch_env(env, cx));
            },
            cx,
        )
    }

    /// Clones on `env` instead: its `gh` lists the repositories, and the
    /// Location is a folder there.
    fn switch_env(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if crate::ui::folder_browser::move_to(&mut self.env, env, self.cloning) {
            self.reset_listing(cx);
        }
    }

    /// Forgets the Location and the list, and asks the new Environment's `gh`.
    fn reset_listing(&mut self, cx: &mut Context<'_, Self>) {
        self.location = None;
        self.repositories = Loaded::Loading;
        self.refilter(cx);
        self.load(cx);
    }

    /// The foot: Clone repo, or Cloning… while it runs.
    pub(super) fn foot(view: &Entity<Self>, cx: &App) -> AnyElement {
        let this = view.read(cx);
        let can_clone = this.repository(this.selected).is_some();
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
}

/// One line where the list goes: loading, a failure, nothing.
/// The list's empty state: a branch mark over one centred line.
pub(super) fn empty_state(text: &str, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .debug_selector(|| "github-empty".to_owned())
        .w_full()
        .py_4()
        .px_4()
        .gap_2()
        .items_center()
        .child(
            Icon::default()
                .path("icons/git-branch.svg")
                .size(px(20.))
                .text_color(muted),
        )
        .child(
            div()
                .text_body()
                .text_center()
                .text_color(muted)
                .child(text.to_owned()),
        )
        .into_any_element()
}

pub(super) fn status(text: &str, cx: &App) -> AnyElement {
    h_flex()
        .h(px(ROW))
        .px_2()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_owned())
        .into_any_element()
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
                    Icon::new(IconName::Github)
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

/// A repository: its owner's avatar, then its name and Private over its
/// description.
fn repository_row(app: &Entity<AppState>, repository: &GhRepo, cx: &mut App) -> AnyElement {
    let owner = repository
        .name_with_owner
        .split('/')
        .next()
        .unwrap_or_default();
    let avatar = owner_avatar(app, owner, px(AVATAR), cx);
    let muted = cx.theme().muted_foreground;
    h_flex()
        .size_full()
        .gap_3()
        .child(avatar)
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
                                .child(repository.name_with_owner.clone()),
                        )
                        .when(repository.private, |line| {
                            line.child(pill(PillTone::Neutral, words::PRIVATE, cx))
                        }),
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
    use gpui_component::WindowExt as _;

    use super::{GhRepo, typed_repository};
    use crate::state::app::AppState;

    fn repository(name: &str) -> GhRepo {
        GhRepo {
            name_with_owner: name.to_owned(),
            description: None,
            private: false,
            updated_at: None,
        }
    }

    #[gpui::test]
    fn one_click_selects_a_repository_and_a_double_click_clones_it(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
        let dialog = window.update(|window, cx| {
            let dialog = super::super::show_github(&app, window, cx);
            dialog.update(cx, |dialog, cx| {
                dialog.receive(vec![repository("a/one"), repository("a/two")], cx);
                dialog.pick(1, 1, window, cx);
            });
            dialog
        });
        window.run_until_parked();
        window.update(|window, cx| {
            let dialog = dialog.read(cx);
            assert_eq!(dialog.selected, 1);
            assert!(!dialog.cloning);
            assert!(window.notifications(cx).is_empty(), "nothing was tried");
        });

        // Offline, the double click tries and says why it can't.
        window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.pick(1, 2, window, cx)));
        window.run_until_parked();
        assert_eq!(
            window.update(|window, cx| window.notifications(cx).len()),
            1
        );
    }

    #[test]
    fn owner_and_name_or_a_url_is_a_repository_to_clone() {
        assert!(typed_repository("octocat/hello-world"));
        assert!(typed_repository("https://github.com/octocat/hello-world"));
        assert!(typed_repository("git@github.com:octocat/hello-world.git"));
        assert!(!typed_repository("hello"));
        assert!(!typed_repository("a/b/c"));
        assert!(!typed_repository("has space/x"));
    }
}
