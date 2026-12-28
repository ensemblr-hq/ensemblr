//! The guides' Settings scenes that show one section of a pane: scrolled
//! there, or with its menu or question open. Each is drawn at 1440x900
//! only, in both themes.

use std::path::PathBuf;

use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use gpui_component::WindowExt as _;
use serde_json::json;

use super::Chromes;
use super::settings::{usual_pane, usual_pane_with};
use super::surface::{Act, Build, Driver, Surface};
use crate::model::settings::Pane;

/// Far enough to reach the end of any Settings pane.
const TO_THE_END: f32 = 4000.;

/// Returns every section scene.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide("settings-general-language", general, language_menu),
        guide("settings-models-roles", roles, |d| {
            d.scroll_into_view("role-add-explorer", "settings-pane");
        }),
        guide("settings-models-roles-menu", roles, role_menu),
        guide("settings-text-generation-picker", models, |d| {
            d.scroll_into_view("text-generation-picker-button", "settings-pane");
            d.click("text-generation-picker-button");
        }),
        guide("settings-variables-documented", variables, |d| {
            d.click("env-documented");
            d.scroll_down("settings-pane", TO_THE_END);
        }),
        Surface::both("settings-variables-secret", variables, Some(secret_refused)),
        guide("settings-git-after-merge", git, to_the_end),
        guide("settings-appearance-terminal", appearance, to_the_end),
        guide("settings-diagnostics-daemon", developer, bundle_copied),
        guide("settings-diagnostics-compact", developer, compact_question),
    ]
}

/// Returns the guide scene `name`: `build`'s window at 1440x900, then `act`.
fn guide(name: &'static str, build: Build, act: Act) -> Surface {
    const GUIDE: [(&str, f32, f32); 1] = [SIZES[2]];
    Surface {
        name,
        sizes: &GUIDE,
        chromes: Chromes::Both,
        build,
        act: Some(act),
    }
}

/// Types a secret's name in `d` and adds it, which Variables refuses.
fn secret_refused(d: &mut Driver<'_>) {
    d.focus_by_click("env-name");
    d.keys("a p i _ t o k e n");
    d.click("env-add");
}

/// Scrolls the pane `d` drives to its end.
fn to_the_end(d: &mut Driver<'_>) {
    d.scroll_down("settings-pane", TO_THE_END);
}

/// Brings General's Language row into view in `d` and opens its menu.
fn language_menu(d: &mut Driver<'_>) {
    d.scroll_into_view("app.general.language", "settings-pane");
    d.click("app.general.language");
}

/// Scrolls `d` to Roles and opens the Builder's Add model menu.
fn role_menu(d: &mut Driver<'_>) {
    d.scroll_into_view("role-add-explorer", "settings-pane");
    d.click("role-add-builder");
}

/// Scrolls `d` to the end of Diagnostics and raises the message a copied
/// bundle leaves, which the app raises only with a daemon to ask.
fn bundle_copied(d: &mut Driver<'_>) {
    to_the_end(d);
    d.in_window("the copied bundle's message", |window, cx| {
        let saved = PathBuf::from(
            "/Users/you/Library/Application Support/Ensemblr/diagnostics/\
             ensemblr-diagnostics-20261228T104100Z.txt",
        );
        window.push_notification(crate::command::settings::bundle_notification(saved), cx);
    });
}

/// Scrolls `d` to the end of Diagnostics and asks to compact the store.
fn compact_question(d: &mut Driver<'_>) {
    to_the_end(d);
    d.click("diagnostics-compact");
    d.expect_dialog();
}

/// Builds General with the usual config, in `chrome`, in `window`.
fn general(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::General, chrome, window, cx)
}

/// Builds Models with the usual config, in `chrome`, in `window`.
fn models(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Models, chrome, window, cx)
}

/// Builds Variables with the usual config, in `chrome`, in `window`.
fn variables(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Environment, chrome, window, cx)
}

/// Builds Git with the usual config, in `chrome`, in `window`.
fn git(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Git, chrome, window, cx)
}

/// Builds Appearance with the usual config, in `chrome`, in `window`.
fn appearance(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    usual_pane(Pane::Appearance, chrome, window, cx)
}

/// Builds Models in `chrome`, in `window`, with models on two roles.
fn roles(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let value = json!([
        { "modelId": "claude-opus-4-1", "runtime": "claude", "roles": ["sage"] },
        { "modelId": "gpt-5-codex", "runtime": "codex", "roles": ["sage", "coder"] },
        { "modelId": "claude-sonnet-4-5", "runtime": "claude", "roles": ["coder"] },
    ]);
    usual_pane_with(
        Pane::Models,
        SettingId::RoleAssignments,
        value,
        chrome,
        window,
        cx,
    )
}

/// Builds Diagnostics in `chrome`, in `window`, with Developer mode on.
fn developer(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let value = json!(true);
    usual_pane_with(
        Pane::Diagnostics,
        SettingId::DeveloperMode,
        value,
        chrome,
        window,
        cx,
    )
}
