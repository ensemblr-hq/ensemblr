//! Stand-ins for the menus the system draws, the menu bar's and the tray's,
//! made from the app's own tables so the labels, order, separators and
//! shortcuts are the real ones.

use std::path::Path;
use std::sync::Arc;

use ensemblr_desktop::tray::TrayItem;
#[cfg(any(target_os = "macos", test))]
use ensemblr_ui::keys::KeyStyle;
#[cfg(any(target_os = "macos", test))]
use gpui::MenuItem;
use gpui::{
    AppContext as _, Context, IntoElement, NoAction, ParentElement as _, Render, RenderImage,
    Styled as _, Window, div, img, px, size,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode, ThemeStyled as _, v_flex};

#[cfg(any(target_os = "macos", test))]
use crate::ui::main_window::key_binding;
use crate::ui::snapshots::{headless_app, render_scenes, save, shoot_menu};

/// The attention icon's size in pixels, drawn at half that.
const ICON: u32 = 44;

/// How much of the icon's side is left clear all round.
const ICON_MARGIN: f64 = 0.06;

/// Writes a stand-in for the menu bar's menu number `index` in `mode`'s theme
/// to `path`. A stand-in: macOS draws the real one.
#[cfg(any(target_os = "macos", test))]
fn render_menu_bar(index: usize, mode: ThemeMode, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    cx.update(|cx| {
        cx.set_global(KeyStyle { mac: true });
        crate::state::shortcuts::start(None, key_binding, cx);
        crate::menus::bind_keys(cx);
    });
    shoot_menu(
        &mut cx,
        size(px(320.), px(420.)),
        mode,
        path,
        move |menu, _, _| {
            let shown = crate::menus::menus().into_iter().nth(index).unwrap();
            shown
                .items
                .into_iter()
                .fold(menu.min_w(px(260.)), |menu, item| match item {
                    MenuItem::Action { name, action, .. } => menu.menu(name, action),
                    MenuItem::Separator => menu.separator(),
                    MenuItem::SystemMenu(system) => menu.menu(system.name, Box::new(NoAction)),
                    MenuItem::Submenu(submenu) => menu.menu(submenu.name, Box::new(NoAction)),
                })
        },
    );
}

/// Writes a stand-in for the tray's menu in `mode`'s theme to `path`. A
/// stand-in: the desktop draws the real one.
fn render_tray_menu((): (), mode: ThemeMode, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    shoot_menu(
        &mut cx,
        size(px(320.), px(300.)),
        mode,
        path,
        |menu, _, _| {
            crate::tray::state(0)
                .menu
                .into_iter()
                .fold(menu.min_w(px(260.)), |menu, item| match item {
                    TrayItem::Action { label, .. } => menu.menu(label, Box::new(NoAction)),
                    TrayItem::Separator => menu.separator(),
                })
        },
    );
}

/// The tray's icon while Tasks wait, over its tooltip.
struct Attention {
    icon: Arc<RenderImage>,
    tooltip: String,
}

impl Render for Attention {
    /// Draws the icon and the tooltip under it, in `cx`'s theme.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .bg(cx.theme().background)
            .child(img(self.icon.clone()).size(px(22.)))
            .child(
                div()
                    .popover_style(cx)
                    .px_3()
                    .py_1()
                    .child(self.tooltip.clone()),
            )
    }
}

/// The app's mark in the attention colour, as the tray draws it.
fn attention_icon() -> Arc<RenderImage> {
    let [red, green, blue] = ensemblr_ui::theme::ATTENTION_TRAY_RGB;
    let pixels = crate::mark::cut_out(ICON, ICON_MARGIN)
        .into_iter()
        .flat_map(|alpha| [blue, green, red, alpha])
        .collect();
    let bgra = image::RgbaImage::from_raw(ICON, ICON, pixels).unwrap();
    Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]))
}

/// Writes a stand-in for the tray icon that asks for attention, with its
/// tooltip, in `mode`'s theme to `path`.
fn render_attention((): (), mode: ThemeMode, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let tooltip = crate::tray::state(1).tooltip.unwrap();
    let window = cx
        .open_window(size(px(240.), px(120.)), |window, cx| {
            let view = cx.new(|_| Attention {
                icon: attention_icon(),
                tooltip,
            });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    save(&image, path);
}

/// Renders the stand-ins, light and dark. The menu bar's only where the app
/// has menus: macOS, and tests.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_menus() {
    #[cfg(any(target_os = "macos", test))]
    render_scenes(
        &[
            (0, "guide-menu-bar-concierge"),
            (1, "guide-menu-bar-file"),
            (2, "guide-menu-bar-edit"),
            (3, "guide-menu-bar-view"),
            (4, "guide-menu-bar-window"),
            (5, "guide-menu-bar-help"),
        ],
        render_menu_bar,
    );
    render_scenes(&[((), "guide-tray-menu")], render_tray_menu);
    render_scenes(&[((), "guide-tray-attention")], render_attention);
}
