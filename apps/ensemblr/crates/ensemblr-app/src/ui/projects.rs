//! The two dialogs behind the wizard's Welcome and Ready, and File's Open
//! GitHub Project… and Quick Start… (phase 15 §1.6, Builder B): a filtered,
//! virtualized list of `gh` repositories with a Location, and a new private
//! repository with its Parent folder and GitHub owner. Each ends with the
//! Project's first Workspace open. Their bodies go in `projects/`,
//! declared here.
#![expect(dead_code, reason = "phase 15 step 0: its Builders reach these")]

mod github;
mod owners;
mod quick_start;

use std::path::Path;

use gpui::{
    App, AppContext as _, ClickEvent, Context, Entity, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex};

pub(crate) use github::GithubDialog;
pub(crate) use quick_start::QuickStartDialog;

use crate::state::app::AppState;
use crate::strings::setup as words;

/// The GitHub dialog's width (the design language, §4.1).
const WIDE: f32 = 720.;

/// Quick start's width.
const NARROW: f32 = 560.;

/// Between a dialog and the window's sides at the least.
const SIDES: f32 = 48.;

/// The owners Quick start's scenes and tests pick from.
#[cfg(test)]
pub(crate) fn testing_owners() -> ensemblr_client::settings::GhOwners {
    owners::testing::owners(Some("acme"))
}

/// What a dialog asked the daemon for, as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Loaded<T> {
    /// Asked; no answer yet.
    Loading,
    /// The answer.
    Ready(T),
    /// Why there is none, in words.
    Failed(String),
}

/// Opens the GitHub repositories dialog.
pub(crate) fn open_github(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    show_github(app, window, cx);
}

/// Opens it and answers its view, for the scenes to feed.
pub(crate) fn show_github(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<GithubDialog> {
    show(
        app,
        GithubDialog::new,
        words::GITHUB_TITLE,
        WIDE,
        window,
        cx,
    )
}

/// Opens the Quick start dialog.
pub(crate) fn quick_start(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    show_quick_start(app, window, cx);
}

/// Opens it and answers its view, for the scenes to feed.
pub(crate) fn show_quick_start(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<QuickStartDialog> {
    show(
        app,
        QuickStartDialog::new,
        words::QUICK_START_TITLE,
        NARROW,
        window,
        cx,
    )
}

/// Opens the dialog `new` builds, titled `title` and `width` wide, and
/// answers its view.
fn show<V: gpui::Render>(
    app: &Entity<AppState>,
    new: fn(Entity<AppState>, &mut Window, &mut Context<'_, V>) -> V,
    title: &'static str,
    width: f32,
    window: &mut Window,
    cx: &mut App,
) -> Entity<V> {
    let view = cx.new(|cx| new(app.clone(), window, cx));
    let shown = view.clone();
    let width = px(width).min(window.viewport_size().width - px(SIDES));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(title).w(width).p(px(20.)).child(shown.clone())
    });
    view
}

/// The dialog's foot: Cancel, then `confirm`, at the right.
fn footer(confirm: Button) -> impl IntoElement {
    h_flex()
        .w_full()
        .pt_1()
        .gap_2()
        .justify_end()
        .child(
            Button::new("cancel")
                .ghost()
                .small()
                .label(words::CANCEL)
                .on_click(|_, window, cx| window.close_dialog(cx)),
        )
        .child(confirm)
}

/// A folder row: `label`, the folder in `mono.small`, and Change….
fn location_row(
    label: &'static str,
    folder: Option<&Path>,
    change: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let shown = folder.map(|path| path.display().to_string());
    let path = div().flex_1().min_w_0().truncate();
    let path = match shown {
        Some(shown) => path
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(12.))
            .child(shown),
        // Words, not a path: the daemon picks `<root>/repos/`.
        None => path
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(words::DEFAULT_FOLDER),
    };
    h_flex()
        .w_full()
        .gap_3()
        .child(
            div()
                .flex_none()
                .w(px(96.))
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(path)
        .child(
            Button::new("change-location")
                .outline()
                .small()
                .label(words::CHANGE)
                .on_click(change),
        )
}
