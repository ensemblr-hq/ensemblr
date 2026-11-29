//! The shortcut reference (phase 15 §1.8, Builder B): every command's and
//! binding's keys from the table, by scope, filtered, read-only. The ⌘/
//! dialog and Settings → Shortcuts (C) show the same [`table`].
//!
//! Keycaps follow the platform: ⌘ ⌥ ⇧ on macOS, Ctrl Alt Shift on Linux.
//! A snapshot sets [`ensemblr_ui::keys::KeyStyle`] from the chrome it
//! draws, so each chrome shows its own platform's keycaps.

use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use crate::model::shortcuts::{self, Shortcut};
use crate::strings::shortcuts as words;

/// A row's height.
const ROW: f32 = ensemblr_ui::space::rows::DENSE;

/// What the window keeps around the reference's scrolling list: the
/// title band and the dialog's top margin, its title, note and filter,
/// and its padding, so the dialog never climbs over the band.
const CHROME: f32 = 300.;

/// Whether to draw the Mac's keycaps.
pub(crate) fn mac(cx: &App) -> bool {
    ensemblr_ui::keys::mac(cx)
}

/// What the reference says when the filter matches nothing.
fn nothing(cx: &App) -> AnyElement {
    div()
        .py_4()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(words::NOTHING)
        .into_any_element()
}

/// The reference, filtered by `filter`, as the ⌘/ dialog lists it: every
/// line, a scope's heading too, one [`ROW`] tall, so a list cut to whole
/// rows ends on a row's edge.
pub(crate) fn table(filter: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let _ = window;
    let rows = shortcuts::reference(mac(cx));
    let groups = shortcuts::filtered(&rows, filter);
    let muted = cx.theme().muted_foreground;
    if groups.is_empty() {
        return nothing(cx);
    }
    v_flex()
        .w_full()
        .children(groups.into_iter().map(|(scope, rows)| {
            v_flex()
                .w_full()
                .child(
                    div()
                        .h(px(ROW))
                        .flex()
                        .items_end()
                        .pb_1()
                        .text_small()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(muted)
                        .child(words::scope(scope)),
                )
                .children(rows.into_iter().map(|shortcut| row(shortcut, cx)))
        }))
        .into_any_element()
}

/// The reference, filtered by `filter`, as Settings shows it: each scope a
/// section, its shortcuts rows in the standard card.
pub(crate) fn cards(filter: &str, cx: &App) -> AnyElement {
    use ensemblr_ui::settings_parts::{group, section, sections};
    let rows = shortcuts::reference(mac(cx));
    let groups = shortcuts::filtered(&rows, filter);
    if groups.is_empty() {
        return nothing(cx);
    }
    sections()
        .children(groups.into_iter().map(|(scope, rows)| {
            let rows = rows
                .into_iter()
                .map(|shortcut| {
                    line(shortcut, cx)
                        .px(px(ensemblr_ui::space::CARD))
                        .py_2()
                        .into_any_element()
                })
                .collect();
            section(words::scope(scope), None, group(rows, cx), cx)
        }))
        .into_any_element()
}

/// What a shortcut does, then its caps, on one line.
fn line(shortcut: &Shortcut, cx: &App) -> gpui::Div {
    h_flex()
        .w_full()
        .gap_3()
        .justify_between()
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
                .child(ensemblr_ui::settings_parts::key_caps(&shortcut.caps, cx)),
        )
}

/// One shortcut: what it does, then its caps.
fn row(shortcut: &Shortcut, cx: &App) -> impl IntoElement {
    line(shortcut, cx)
        .h(px(ROW))
        .border_t_1()
        .border_color(cx.theme().border.opacity(0.6))
}

/// The ⌘/ dialog: a filter over the reference, and its one line.
pub(crate) struct ShortcutsDialog {
    filter: Entity<InputState>,
    text: String,
    scroll: ScrollHandle,
    _changed: Subscription,
}

impl ShortcutsDialog {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let filter = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::FILTER)
        });
        let changed = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.text = filter.read(cx).value().to_string();
                cx.notify();
            }
        });
        Self {
            filter,
            text: String::new(),
            scroll: ScrollHandle::new(),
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
                    .relative()
                    .child(
                        div()
                            .id("shortcut-reference")
                            .w_full()
                            .max_h(whole_rows(window.viewport_size().height - px(CHROME)))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .pb_1()
                            .child(table),
                    )
                    .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll)),
            )
    }
}

/// The tallest the list can be in `room`, cut to whole rows, so at rest it
/// ends on a row's edge rather than through one.
fn whole_rows(room: gpui::Pixels) -> gpui::Pixels {
    let rows = (f32::from(room) / ROW).floor().max(1.);
    px(rows * ROW)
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
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Info,
        ensemblr_ui::dialog::Size::Large,
        window,
        cx,
        move |dialog, _, _| (words::TITLE.into(), dialog.child(shown.clone())),
    );
    // The dialog takes the keyboard as it opens, and a menu it came from
    // gives it back as it closes: the field takes it once both are done.
    let filter = dialog.read(cx).filter.clone();
    window.defer(cx, move |window, cx| {
        filter.update(cx, |filter, cx| filter.focus(window, cx));
    });
    dialog
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::{ROW, whole_rows};

    #[test]
    fn the_dialog_list_is_cut_to_whole_rows() {
        for room in [100., 333., 600., 1201.5] {
            let cut = f32::from(whole_rows(px(room)));
            assert!(cut <= room, "{room}");
            assert!(room - cut < ROW, "{room}");
            assert_eq!(cut.rem_euclid(ROW), 0., "{room}");
        }
        assert_eq!(whole_rows(px(10.)), px(ROW));
    }
}
