//! The two dialogs behind the wizard's Welcome and Ready, and File's Open
//! Repository… and Quick Start… (phase 15 §1.6, Builder B; phase 28): a
//! filtered, virtualized list of the repositories of every forge signed in
//! (`gh`, `glab`) with an address field, a Location and the clone's log, and
//! a new private repository with its owner and Parent folder. Each ends with
//! the Project's first Workspace open. Labels sit above their controls, and
//! every control is one height. Their bodies go in `projects/`, declared
//! here.

mod forge_dialog;
mod open_input;
mod open_project;
mod owners;
mod quick_start;
mod signed_in;
#[cfg(test)]
mod tests;

use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FontWeight, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use open_input::Source;
pub(crate) use open_project::OpenProjectDialog;
pub(crate) use quick_start::QuickStartDialog;

use crate::state::app::AppState;
use crate::state::prefs::Prefs;
use crate::strings::setup as words;

/// Every control's height: inputs, the path field, the select, buttons.
const CONTROL: f32 = 32.;

/// The owners Quick start's scenes and tests pick from.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn testing_owners() -> ensemblr_client::settings::ForgeOwners {
    owners::testing::owners(Some("ensemblr-hq"))
}

/// A self-managed GitLab host's owners, for the scene with every forge in.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn testing_self_managed_owners() -> ensemblr_client::settings::ForgeOwners {
    owners::testing::self_managed_owners()
}

/// The GitLab groups Quick start's scenes and tests pick from.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn testing_gitlab_owners() -> ensemblr_client::settings::ForgeOwners {
    owners::testing::gitlab_owners(Some("acme/platform"))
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

/// Opens the Open repository dialog of `app` in `window`, and answers its
/// view, for the scenes to feed.
pub(crate) fn show_open_project(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<OpenProjectDialog> {
    show(app, window, cx, OpenProjectDialog::new)
}

/// Opens the Quick start dialog of `app` in `window`, and answers its view,
/// for the scenes to feed.
pub(crate) fn show_quick_start(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<QuickStartDialog> {
    show(app, window, cx, QuickStartDialog::new)
}

/// Opens the dialog `new` builds for `app` over `window`, and answers its view.
fn show<V: Dialog>(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
    new: impl FnOnce(Entity<AppState>, &mut Window, &mut Context<'_, V>) -> V,
) -> Entity<V> {
    let view = cx.new(|cx| new(app.clone(), window, cx));
    dialog::open(Size::Medium, &view, window, cx);
    view
}

/// A label above its control.
fn field(label: &'static str, control: impl IntoElement) -> impl IntoElement {
    v_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(control)
}

/// A folder in a field that reads like an input, and Browse beside it.
fn location_row(
    folder: Option<&Path>,
    disabled: bool,
    browse: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let shown = folder.map(|path| path.display().to_string()).or_else(|| {
        Prefs::get(cx)
            .and_then(|prefs| prefs.config.read(cx).snapshot())
            .map(|snapshot| snapshot.root.path.join("repos").display().to_string())
    });
    let path = h_flex()
        .flex_1()
        .min_w_0()
        .h(px(CONTROL))
        .px_3()
        .border_1()
        .border_color(theme.input)
        .rounded(theme.radius)
        .when(disabled, |path| path.opacity(0.5));
    let path = match shown {
        Some(shown) => path.child(
            div()
                .min_w_0()
                .truncate()
                .font_family(theme.mono_font_family.clone())
                .text_body()
                .child(shown),
        ),
        // Words, not a path: the root isn't known yet.
        None => path.child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .text_color(theme.muted_foreground)
                .child(words::DEFAULT_FOLDER),
        ),
    };
    h_flex().w_full().gap_2().child(path).child(
        Button::new("browse")
            .outline()
            .h(px(CONTROL))
            .px_3()
            .label(words::BROWSE)
            .disabled(disabled)
            .on_click(browse),
    )
}

/// Asks, through `window` and `cx`, for a folder on `env` under `prompt`, and
/// hands the one picked to `keep` on the view; nothing on Cancel.
fn choose_folder<V: 'static>(
    app: &Entity<AppState>,
    env: ensemblr_core::EnvironmentId,
    prompt: &'static str,
    keep: impl FnOnce(&mut V, PathBuf) + 'static,
    window: &mut Window,
    cx: &mut Context<'_, V>,
) {
    let picked = crate::state::folders::pick(
        app,
        env,
        crate::state::folders::Pick::folder_on(prompt),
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
            keep(this, path);
            cx.notify();
        });
    })
    .detach();
}

/// The choice of Environment a new Project goes to, at the top of its flow:
/// Settings' Environment picker, `None` unless more than one Environment is
/// Ready. `pick` gets the one chosen.
pub(super) fn environment_field(
    app: &Entity<AppState>,
    id: &'static str,
    current: ensemblr_core::EnvironmentId,
    pick: impl Fn(ensemblr_core::EnvironmentId, &mut App) + 'static,
    cx: &App,
) -> Option<AnyElement> {
    let choices = app.read(cx).environment_choices();
    let shown = choices.iter().find(|choice| choice.id == current)?.clone();
    (choices.iter().filter(|choice| choice.ready).count() > 1).then(|| {
        let picker = crate::ui::environments::picker::picker(
            id,
            words::ENVIRONMENT_TIP.get(),
            choices,
            &shown,
            gpui::Anchor::TopLeft,
            move |entry, cx| pick(entry.id, cx),
        );
        // In a row, so the button keeps its own width under the label.
        field(
            crate::strings::folders::ENVIRONMENT.get(),
            h_flex().child(picker),
        )
        .into_any_element()
    })
}
