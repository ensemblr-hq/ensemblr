//! The root's Change… flow (phase 15 §1.7, Builder C): pick a folder,
//! `CheckRoot`, then a dialog naming it and its verdict, Use this root
//! disabled on a refusal, then `SetRoot`.

use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, PathPromptOptions,
    Render, SharedString, Styled as _, Task, Window, div, px,
};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};

use crate::model::settings::root::Confirm;
use crate::state::config::ConfigModel;
use crate::strings::settings_rows as words;

/// Asks for a folder, asks the daemon about it, and asks the user.
pub(crate) fn change(config: Entity<ConfigModel>, window: &mut Window, cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(words::ROOT_PICK.into()),
    });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let asked =
            cx.update(|cx| config.update(cx, |config, cx| config.check_root(path.clone(), cx)));
        let verdict = asked.await;
        let _gone = handle.update(cx, |_, window, cx| match verdict {
            Ok(verdict) => open(
                config,
                Confirm::of(path, verdict, home().as_deref()),
                window,
                cx,
            ),
            Err(problem) => {
                window
                    .push_notification(Notification::error(SharedString::from(problem)), cx);
            }
        });
    })
    .detach();
}

/// Sets `path` as the root; a refusal is a toast.
fn use_root(config: &Entity<ConfigModel>, path: &Path, window: &mut Window, cx: &mut App) {
    let set = config.update(cx, |config, cx| config.set_root(path.to_path_buf(), cx));
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        if let Err(problem) = set.await {
            let text = SharedString::from(problem);
            cx.update(|cx| crate::state::toast::error(handle, text, cx));
        }
    })
    .detach();
}

/// The user's home, for `~`.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// The confirmation for `confirm`: what changes, what doesn't, the
/// daemon's verdict, and Use this root, off when the verdict refuses.
pub(crate) fn open(
    config: Entity<ConfigModel>,
    confirm: Confirm,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|_| UseRoot { config, confirm });
    dialog::open_view(Size::Medium, &view, window, cx);
}

/// The dialog that asks before the root changes.
struct UseRoot {
    config: Entity<ConfigModel>,
    confirm: Confirm,
}

impl Render for UseRoot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(div().text_body().child(words::ROOT_BODY))
            .children(verdict(&self.confirm, cx))
    }
}

impl Dialog for UseRoot {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::root_title(&self.confirm.shown).into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::ROOT_USE.into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.confirm.usable()
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        use_root(&self.config, &self.confirm.path, window, cx);
        Task::ready(Ok(true))
    }
}

/// What the daemon said of the folder, as a line under the body: a refusal
/// in the failed colour, managed folders already in use as a warning.
fn verdict(confirm: &Confirm, cx: &App) -> Option<gpui::AnyElement> {
    use gpui::IntoElement as _;
    let (icon, color, text) = if let Some(problem) = confirm.problem() {
        (
            IconName::TriangleAlert,
            ensemblr_ui::theme::hues(cx).failed_text,
            crate::strings::settings::root_problem(problem),
        )
    } else if !confirm.shared().is_empty() {
        (
            IconName::Info,
            cx.theme().muted_foreground,
            words::root_shared(confirm.shared()),
        )
    } else {
        return None;
    };
    Some(
        h_flex()
            .items_start()
            .gap_2()
            .p_3()
            .rounded_lg()
            .bg(cx.theme().muted)
            .child(
                div()
                    .pt(px(2.))
                    .child(Icon::new(icon).small().text_color(color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_body()
                    .when(confirm.problem().is_some(), |line| line.text_color(color))
                    .child(text),
            )
            .into_any_element(),
    )
}
