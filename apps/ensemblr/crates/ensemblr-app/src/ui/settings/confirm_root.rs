//! The root's Change… flow (phase 15 §1.7, Builder C): pick a folder,
//! `CheckRoot`, then a dialog naming it and its verdict, Use this root
//! disabled on a refusal, then `SetRoot`.

use std::path::{Path, PathBuf};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Entity, FontWeight, ParentElement as _, PathPromptOptions, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};

use crate::model::settings::root::Confirm;
use crate::state::config::ConfigModel;
use crate::strings::settings_rows as words;

/// The dialog's width (the design language, §4.1: 440, 560 or 720).
const WIDTH: f32 = 560.;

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
                    .push_notification(Notification::error(gpui::SharedString::from(problem)), cx);
            }
        });
    })
    .detach();
}

/// Sets `path` as the root and closes the dialog; a refusal is a toast.
fn use_root(config: &Entity<ConfigModel>, path: &Path, window: &mut Window, cx: &mut App) {
    window.close_dialog(cx);
    let set = config.update(cx, |config, cx| config.set_root(path.to_path_buf(), cx));
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        if let Err(problem) = set.await {
            let text = gpui::SharedString::from(problem);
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
    window.open_dialog(cx, move |dialog, _, cx| {
        let (config, path) = (config.clone(), confirm.path.clone());
        let usable = confirm.usable();
        let verdict = verdict(&confirm, cx);
        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap_2()
            .child(
                Button::new("root-cancel")
                    .outline()
                    .label(words::CANCEL)
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            )
            .child(
                Button::new("root-use")
                    .primary()
                    .label(words::ROOT_USE)
                    .disabled(!usable)
                    .on_click({
                        let (config, path) = (config.clone(), path.clone());
                        move |_, window, cx| use_root(&config, &path, window, cx)
                    }),
            );
        dialog
            // Enter uses the root, as the button does, while the verdict allows.
            .on_ok(move |_, window, cx| {
                if usable {
                    use_root(&config, &path, window, cx);
                }
                false
            })
            .width(px(WIDTH))
            .title(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words::root_title(&confirm.shown)),
            )
            .child(
                v_flex()
                    .gap_3()
                    .child(div().text_sm().child(words::ROOT_BODY))
                    .children(verdict),
            )
            .footer(footer)
    });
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
                    .text_sm()
                    .when(confirm.problem().is_some(), |line| line.text_color(color))
                    .child(text),
            )
            .into_any_element(),
    )
}
