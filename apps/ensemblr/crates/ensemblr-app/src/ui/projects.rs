//! The two dialogs behind the wizard's Welcome and Ready, and File's Open
//! GitHub Project… and Quick Start… (phase 15 §1.6, Builder B): a filtered,
//! virtualized list of `gh` repositories with a Location and the clone's
//! log, and a new private repository with its GitHub owner and Parent
//! folder. Each ends with the Project's first Workspace open. Labels sit
//! above their controls, every control is one height, and a rule crosses
//! the dialog above the confirm button. Their bodies go in `projects/`,
//! declared here.

mod forge_dialog;
mod github;
mod gitlab;
mod gitlab_input;
mod owners;
mod quick_start;
#[cfg(test)]
mod tests;

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::Path;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FontWeight, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::InputState;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

pub(crate) use github::GithubDialog;
pub(crate) use gitlab::GitlabDialog;
pub(crate) use quick_start::QuickStartDialog;

use crate::state::app::AppState;
use crate::state::prefs::Prefs;
use crate::strings::commands::chord;
use crate::strings::setup as words;

/// Both dialogs' width: the shell's medium.
const WIDTH: f32 = ensemblr_ui::dialog::Size::Medium.pixels();

/// The dialog's padding, which the rule above the foot crosses: the
/// shell's.
const PADDING: f32 = ensemblr_ui::dialog::PADDING;

/// Every control's height: inputs, the path field, the select, buttons.
const CONTROL: f32 = 32.;

/// The owners Quick start's scenes and tests pick from.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn testing_owners() -> ensemblr_client::settings::GhOwners {
    owners::testing::owners(Some("ensemblr-hq"))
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
        (
            GithubDialog::new,
            GithubDialog::foot,
            GithubDialog::closed,
            GithubDialog::field,
        ),
        words::GITHUB_TITLE.get(),
        window,
        cx,
    )
}

/// Opens the GitLab projects dialog.
pub(crate) fn open_gitlab(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    show_gitlab(app, window, cx);
}

/// Opens it and answers its view, for the scenes to feed.
pub(crate) fn show_gitlab(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<GitlabDialog> {
    show(
        app,
        (
            GitlabDialog::new,
            GitlabDialog::foot,
            GitlabDialog::closed,
            GitlabDialog::field,
        ),
        crate::strings::settings::GITLAB_TITLE.get(),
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
        (
            QuickStartDialog::new,
            QuickStartDialog::foot,
            QuickStartDialog::closed,
            QuickStartDialog::field,
        ),
        words::QUICK_START_TITLE.get(),
        window,
        cx,
    )
}

/// What builds a dialog's view, its foot from the view, and what the view
/// says when the user closes it (the close button, Escape, a click
/// outside), which a dialog closing itself doesn't call; and the field
/// that takes the keyboard once it opens.
type Parts<V> = (
    fn(Entity<AppState>, &mut Window, &mut Context<'_, V>) -> V,
    fn(&Entity<V>, &App) -> AnyElement,
    fn(&Entity<V>, &mut Window, &mut App),
    fn(&Entity<V>, &App) -> Entity<InputState>,
);

/// Opens the dialog `parts` build, titled `title`, and answers its view.
/// The foot sits outside the body, so it stays in sight when a short
/// window scrolls the body.
fn show<V: gpui::Render>(
    app: &Entity<AppState>,
    (new, foot, closed, field_of): Parts<V>,
    title: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> Entity<V> {
    let view = cx.new(|cx| new(app.clone(), window, cx));
    let field = field_of(&view, cx);
    let shown = view.clone();
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Form,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, cx| {
            let closing = shown.clone();
            (
                title.into(),
                dialog
                    .child(shown.clone())
                    .footer(foot(&shown, cx))
                    .on_close(move |_, window, cx| closed(&closing, window, cx)),
            )
        },
    );
    // The dialog takes the keyboard as it opens, and a menu it came from
    // gives it back as it closes: the field takes it once both are done.
    window.defer(cx, move |window, cx| {
        field.update(cx, |field, cx| field.focus(window, cx));
    });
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

/// The dialog's foot: a rule across it, then `confirm` at the right.
fn footer(confirm: Button, cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .gap_4()
        .child(div().h(px(1.)).mx(px(-PADDING)).bg(cx.theme().border))
        .child(h_flex().w_full().justify_end().child(confirm))
        .children(ensemblr_ui::dialog::footer_mark())
        .into_any_element()
}

/// The confirm button: `label`, or `busy` while it works, and its chord,
/// muted, inside it.
fn confirm(id: &'static str, label: &'static str, busy: Option<&'static str>) -> Button {
    Button::new(id)
        .primary()
        .h(px(CONTROL))
        .px_3()
        .label(busy.unwrap_or(label))
        .loading(busy.is_some())
        .child(
            div()
                .ml_2()
                .text_small()
                .opacity(0.6)
                .child(chord("secondary-enter")),
        )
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
