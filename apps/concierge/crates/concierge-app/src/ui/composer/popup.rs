//! The popup over the composer: the slash commands matching what follows
//! "/", or the files matching what follows "@".

use std::rc::Rc;

use concierge_client::{CommandOption, FileMatch};
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Window, div,
    px, relative,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::composer::place_label;
use crate::state::composer::{Popup, Suggestions};
use crate::ui::parts::file_icon;
use crate::words::{msg, tr};
use ensemblr_lang::Msg;

/// The tallest the popup gets before it scrolls.
const MAX_HEIGHT: f32 = 280.;

/// The space between the popup and the composer under it.
const GAP: f32 = ensemblr_ui::space::INLINE;

/// The tag on a slash command that only works in Claude Code's terminal.
const TERMINAL_ONLY: Msg = msg("composer-popup-terminal-only");

/// What picking item `index` does.
type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The popup, standing on the composer's top edge, over the history.
pub(super) fn popup(
    popup: &Popup,
    scroll: &ScrollHandle,
    cx: &App,
    pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let pick: Pick = Rc::new(pick);
    let selected = popup.selected();
    let rows: Vec<AnyElement> = match popup.suggestions() {
        Suggestions::Commands(commands) => commands
            .iter()
            .enumerate()
            .map(|(index, command)| {
                let row = command_row(command, cx);
                item(index, index == selected, row, &pick, cx)
            })
            .collect(),
        Suggestions::Files {
            files,
            searching,
            failed,
        } => {
            if files.is_empty() {
                vec![empty_row(*searching, failed.as_deref(), cx)]
            } else {
                files
                    .iter()
                    .enumerate()
                    .map(|(index, file)| {
                        let row = file_row(file, cx);
                        item(index, index == selected, row, &pick, cx)
                    })
                    .collect()
            }
        }
    };
    v_flex()
        .id("composer-popup")
        .absolute()
        .left_0()
        .right_0()
        .bottom(relative(1.))
        .mb(px(GAP))
        .max_h(px(MAX_HEIGHT))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .p_1()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        .shadow_md()
        .map(|popup| ensemblr_ui::chrome::floating(popup, cx))
        .occlude()
        .children(rows)
        .into_any_element()
}

/// One item, highlighted while selected. A press picks it without taking
/// focus from the text field.
fn item(
    index: usize,
    selected: bool,
    content: impl IntoElement,
    pick: &Pick,
    cx: &App,
) -> AnyElement {
    let pick = Rc::clone(pick);
    h_flex()
        .id(("suggestion", index))
        .w_full()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .when(!selected, |row| row.hover(|style| style.bg(Fill::Hover.color(cx))))
        // The picked row in the selection's neutral, as the sidebar's open
        // Task is: the accent stays for focus and for what needs the user.
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.prevent_default();
            pick(index, window, cx);
        })
        .child(content)
        .into_any_element()
}

/// A slash command: its name, what it takes, and what it does. One that
/// only works in Claude Code's terminal is dimmed and says so.
fn command_row(command: &CommandOption, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .text_body()
        .child(
            Icon::new(IconName::SquareTerminal)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .when(command.terminal_only, |name| name.text_color(muted))
                .child(format!("/{}", command.name)),
        )
        .when(!command.argument_hint.is_empty(), |row| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(command.argument_hint.clone()),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_small()
                .text_color(muted)
                .child(command.description.clone()),
        )
        .when(command.terminal_only, |row| {
            row.child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(muted)
                    .child(TERMINAL_ONLY),
            )
        })
}

/// A file: its icon, where it is relative to its place, and the place.
fn file_row(file: &FileMatch, cx: &App) -> impl IntoElement {
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .text_body()
        .child(file_icon(&file.path, ensemblr_ui::icon_size::INLINE))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(file.shown.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(place_label(file.place)),
        )
}

/// What the file popup shows with nothing to pick, in `cx`'s colours: a
/// spinner while `searching`, the first search, then why it `failed`, or that
/// nothing matched.
fn empty_row(searching: bool, failed: Option<&str>, cx: &App) -> AnyElement {
    let row = h_flex()
        .gap_2()
        .px_2()
        .py_1()
        .text_body()
        .text_color(cx.theme().muted_foreground);
    match (searching, failed) {
        (true, _) => row
            .child(ensemblr_ui::status_mark::spinner(
                12.,
                cx.theme().muted_foreground,
            ))
            .child(tr("composer-popup-searching")),
        (false, Some(failed)) => row
            .text_color(cx.theme().danger)
            .child(Icon::new(IconName::CircleAlert).small())
            .child(div().flex_1().min_w_0().child(failed.to_owned())),
        (false, None) => row.child(tr("composer-popup-no-files")),
    }
    .into_any_element()
}
