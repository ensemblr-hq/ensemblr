//! The shortcut reference (phase 15 §1.8, Builder B): every command's and
//! binding's keys from the table, by scope, filtered, read-only. The ⌘/
//! dialog and Settings → Shortcuts (C) show the same [`table`].
//!
//! Keycaps follow the platform: ⌘ ⌥ ⇧ on macOS, Ctrl Alt Shift on Linux.
//! A snapshot of the Mac chrome sets [`KeyStyle`] to draw the Mac's on a
//! Linux machine.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, Global, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};

use crate::model::shortcuts::{self, Shortcut};
use crate::strings::shortcuts as words;

/// The dialog's width (the design language, §4.1: 720).
const WIDTH: f32 = 720.;

/// A row's height.
const ROW: f32 = ensemblr_ui::space::rows::DENSE;

/// What the window keeps around the reference's scrolling list: the
/// title band and the dialog's top margin, its title, note and filter,
/// and its padding, so the dialog never climbs over the band.
const CHROME: f32 = 300.;

/// Whether keycaps are drawn as macOS draws them, where it isn't this
/// platform's own way: the Mac chrome's snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeyStyle {
    /// ⌘ ⌥ ⇧ rather than Ctrl Alt Shift.
    pub(crate) mac: bool,
}

impl Global for KeyStyle {}

/// Whether to draw the Mac's keycaps.
pub(crate) fn mac(cx: &App) -> bool {
    cx.try_global::<KeyStyle>()
        .map_or(cfg!(target_os = "macos"), |style| style.mac)
}

/// The reference, filtered by `filter`.
pub(crate) fn table(filter: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let _ = window;
    let rows = shortcuts::reference(mac(cx));
    let groups = shortcuts::filtered(&rows, filter);
    let muted = cx.theme().muted_foreground;
    if groups.is_empty() {
        return div()
            .py_4()
            .text_body()
            .text_color(muted)
            .child(words::NOTHING)
            .into_any_element();
    }
    v_flex()
        .w_full()
        .gap_4()
        .children(groups.into_iter().map(|(scope, rows)| {
            v_flex()
                .w_full()
                .child(
                    div()
                        .h(px(24.))
                        .text_small()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(muted)
                        .child(words::scope(scope)),
                )
                .children(rows.into_iter().map(|shortcut| row(shortcut, cx)))
        }))
        .into_any_element()
}

/// One shortcut: what it does, then its caps.
fn row(shortcut: &Shortcut, cx: &App) -> impl IntoElement {
    h_flex()
        .w_full()
        .h(px(ROW))
        .gap_3()
        .justify_between()
        .border_t_1()
        .border_color(cx.theme().border.opacity(0.6))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_body()
                .child(shortcut.label.clone()),
        )
        .child(
            div()
                .flex_none()
                .child(ensemblr_ui::settings_parts::key_caps(
                    shortcut.caps.clone(),
                    cx,
                )),
        )
}

/// The ⌘/ dialog: a filter over the reference, and its one line.
pub(crate) struct ShortcutsDialog {
    filter: Entity<InputState>,
    text: String,
    _changed: Subscription,
}

impl ShortcutsDialog {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(words::FILTER));
        let changed = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.text = filter.read(cx).value().to_string();
                cx.notify();
            }
        });
        Self {
            filter,
            text: String::new(),
            _changed: changed,
        }
    }
}

impl Render for ShortcutsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let table = table(&self.text, window, cx);
        v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::READ_ONLY),
            )
            .child(
                Input::new(&self.filter)
                    .prefix(
                        gpui_component::Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .small(),
            )
            .child(
                div()
                    .id("shortcut-reference")
                    .w_full()
                    .max_h(window.viewport_size().height - px(CHROME))
                    .overflow_y_scroll()
                    .pb_1()
                    .child(table),
            )
    }
}

/// Opens the reference; with `filter`, already filtered (the scenes').
pub(crate) fn show(
    filter: Option<&str>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ShortcutsDialog> {
    let dialog = cx.new(|cx| ShortcutsDialog::new(window, cx));
    if let Some(filter) = filter {
        dialog.update(cx, |dialog, cx| {
            dialog.filter.update(cx, |input, cx| {
                input.set_value(filter.to_owned(), window, cx);
            });
            filter.clone_into(&mut dialog.text);
        });
    }
    let shown = dialog.clone();
    let width = px(WIDTH).min(window.viewport_size().width - px(48.));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog.title(words::TITLE).w(width).child(shown.clone())
    });
    // The dialog takes the keyboard as it opens, and a menu it came from
    // gives it back as it closes: the field takes it once both are done.
    let filter = dialog.read(cx).filter.clone();
    window.defer(cx, move |window, cx| {
        filter.update(cx, |filter, cx| filter.focus(window, cx));
    });
    dialog
}
