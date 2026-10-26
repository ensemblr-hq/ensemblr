//! Open GitHub project (phase 15 §1.6): a filter over the user's `gh`
//! repositories in a virtualized list (name, a Private pill, the
//! description, when it was updated), a Location that overrides the root's
//! `repos/`, and Clone. Typing `owner/name` or a URL offers to clone that.
//! It ends with the new Project's first Workspace open.

use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::ClientError;
use ensemblr_client::settings::GhRepo;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};

use super::{Loaded, footer, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, setup as words};
use crate::ui::setup::{PillTone, pill};

/// A repository's row.
const ROW: f32 = 48.;

/// The list's tallest, in a window that has room.
const LIST_MAX: f32 = 360.;

/// What the dialog keeps.
pub(crate) struct GithubDialog {
    app: Entity<AppState>,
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
    _changed: Subscription,
}

impl GithubDialog {
    pub(super) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(words::GITHUB_FILTER));
        filter.update(cx, |filter, cx| filter.focus(window, cx));
        let changed = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                filter.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(cx);
            }
        });
        let dialog = Self {
            app,
            filter,
            text: String::new(),
            repositories: Loaded::Loading,
            shown: Rc::from(Vec::new()),
            selected: 0,
            location: None,
            scroll: UniformListScrollHandle::new(),
            cloning: false,
            _changed: changed,
        };
        dialog.load(cx);
        dialog
    }

    /// Asks `gh` for the repositories, through the daemon.
    fn load(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            return;
        };
        let asked = io.run(async move { client.list_gh_repositories(None).await });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| match answer {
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

    /// Types `text` into the filter, as the scenes do.
    #[cfg(test)]
    pub(crate) fn type_filter(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.filter.update(cx, |filter, cx| {
            filter.set_value(text.to_owned(), window, cx);
        });
        self.text = text.to_owned();
        self.refilter(cx);
    }

    /// Sets the Location, as the scenes do.
    #[cfg(test)]
    pub(crate) fn set_location(&mut self, location: PathBuf, cx: &mut Context<'_, Self>) {
        self.location = Some(location);
        cx.notify();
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

    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.clone_selected(window, cx);
    }

    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let count = self.shown.len();
        if count == 0 {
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
    fn choose_location(cx: &mut Context<'_, Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(words::LOCATION.into()),
        });
        cx.spawn(async move |this, cx| {
            let Some(path) = picked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|paths| paths.into_iter().next())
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

    /// Clones the selected repository, then opens the Project's first
    /// Workspace and closes.
    fn clone_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(repository) = self.repository(self.selected) else {
            return;
        };
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            return;
        };
        self.cloning = true;
        cx.notify();
        let location = self.location.clone();
        let asked = io.run(async move {
            match location {
                Some(location) => client.clone_project_into(repository, location).await,
                None => client.clone_project(repository).await,
            }
        });
        let handle = window.window_handle();
        let app = self.app.clone();
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.cloning = false;
                cx.notify();
            });
            let _closed = handle.update(cx, |_, window, cx| match answer {
                Ok(project) => {
                    window.close_dialog(cx);
                    let shown = Some(window.window_handle());
                    app.update(cx, |app, cx| {
                        app.create_workspace(project.id, shown, cx).detach();
                    });
                }
                Err(error) => {
                    window.push_notification(Notification::error(failures::of(&error)), cx);
                }
            });
        })
        .detach();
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
        let muted = cx.theme().muted_foreground;
        let shown = Rc::clone(&self.shown);
        let count = shown.len();
        let room = (window.viewport_size().height.as_f32() - 320.).clamp(ROW * 3., LIST_MAX);
        let list_height = (ROW * f32::from(u16::try_from(count).unwrap_or(u16::MAX))).min(room);
        let repositories: Rc<Vec<GhRepo>> = Rc::new(match &self.repositories {
            Loaded::Ready(repositories) => repositories.clone(),
            _ => Vec::new(),
        });
        let typed = self.text.clone();
        let selected = self.selected;
        let this = cx.entity().downgrade();
        let body = match (&self.repositories, count) {
            (Loaded::Loading, 0) => status(words::LOADING, cx),
            (Loaded::Failed(why), 0) => status(why, cx),
            (Loaded::Ready(_), 0) => status(words::NO_REPOSITORIES, cx),
            _ => uniform_list("github-repositories", count, move |range, _, cx| {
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
                            .id(SharedString::from(format!("repository-{at}")))
                            .h(px(ROW))
                            .px_2()
                            .rounded_md()
                            .when(at == selected, |row| row.bg(cx.theme().list_active))
                            .when(at != selected, |row| {
                                row.hover(|row| row.bg(cx.theme().list_hover))
                            })
                            .on_click(move |_, window, cx| {
                                let _gone = this.update(cx, |this, cx| {
                                    this.selected = at;
                                    this.clone_selected(window, cx);
                                });
                            })
                            .child(row)
                            .into_any_element()
                    })
                    .collect()
            })
            .h(px(list_height))
            .track_scroll(&self.scroll)
            .into_any_element(),
        };
        let can_clone = self.repository(self.selected).is_some() && !self.cloning;
        v_flex()
            .w_full()
            .gap_3()
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .child(
                Input::new(&self.filter)
                    .prefix(Icon::new(IconName::Search).small().text_color(muted)),
            )
            .child(div().w_full().child(body))
            .child(location_row(
                words::LOCATION,
                self.location.as_deref(),
                cx.listener(|_, _, _, cx| Self::choose_location(cx)),
                cx,
            ))
            .child(footer(
                Button::new("clone")
                    .primary()
                    .small()
                    .label(words::CLONE)
                    .loading(self.cloning)
                    .disabled(!can_clone)
                    .on_click(cx.listener(|this, _, window, cx| this.clone_selected(window, cx))),
            ))
    }
}

/// One line where the list goes: loading, a failure, nothing.
fn status(text: &str, cx: &App) -> gpui::AnyElement {
    h_flex()
        .h(px(ROW))
        .px_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_owned())
        .into_any_element()
}

/// The row that clones what was typed.
fn typed_row(typed: &str, cx: &App) -> gpui::AnyElement {
    h_flex()
        .size_full()
        .gap_2()
        .child(
            Icon::new(IconName::Github)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(words::clone_typed(typed)),
        )
        .into_any_element()
}

/// A repository: its name and Private, then its description and when it
/// was updated.
fn repository_row(repository: &GhRepo, cx: &App) -> gpui::AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .size_full()
        .justify_center()
        .gap_0p5()
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(repository.name_with_owner.clone()),
                )
                .when(repository.private, |line| {
                    line.child(pill(PillTone::Neutral, words::PRIVATE, cx))
                }),
        )
        .child(
            h_flex()
                .min_w_0()
                .gap_1p5()
                .text_size(px(12.))
                .text_color(muted)
                .when_some(repository.description.clone(), |line, description| {
                    line.child(div().min_w_0().truncate().child(description))
                        .child(div().flex_none().child("·"))
                })
                .when_some(repository.updated_at.as_deref(), |line, at| {
                    line.child(div().flex_none().child(words::updated(at)))
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::typed_repository;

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
