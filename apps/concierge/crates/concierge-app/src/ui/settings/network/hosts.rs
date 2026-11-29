//! The Network pane's pieces: a host's row, the field that adds one with
//! what it says under it, and the read-only lists.

use ensemblr_ui::tooltip::Tipped as _;
use std::path::PathBuf;

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, App, Entity, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::super::parts::{code, note, note_with_code, with_code};
use crate::model::network::{Entry, HostList, shown_path};
use crate::words::msg;
use ensemblr_lang::Msg;

/// How wide the label column of a server's paths is.
const PATH_LABEL_WIDTH: f32 = 56.;

/// A name for `list` in element ids.
pub(super) fn key(list: &HostList) -> String {
    match list {
        HostList::Allow => "allow".to_owned(),
        HostList::Server(name) => format!("server-{name}"),
    }
}

/// A host in the code font, with `control` on the right.
pub(super) fn host_row(host: &str, control: Option<AnyElement>, cx: &App) -> AnyElement {
    h_flex()
        .gap_3()
        .px_4()
        .py_2()
        .min_h(px(36.))
        .child(
            code(host.to_owned(), cx)
                .flex_1()
                .min_w_0()
                .text_color(cx.theme().foreground),
        )
        .children(control)
        .into_any_element()
}

/// A muted line in a group that has no rows yet.
pub(super) fn empty_row(text: Msg, cx: &App) -> AnyElement {
    div().px_4().py_3().child(note(text, cx)).into_any_element()
}

/// The button that takes `host` out of `list`.
pub(super) fn remove_button(
    list: &HostList,
    host: &str,
    disabled: bool,
    on_click: impl Fn(&mut gpui::Window, &mut App) + 'static,
) -> AnyElement {
    Button::new(SharedString::from(format!("remove-{}-{host}", key(list))))
        .dense()
        .ghost()
        .icon(IconName::Close)
        .tip(msg("settings-network-remove"))
        .disabled(disabled)
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

/// What the field for one list shows besides itself.
pub(super) struct Adder<'a> {
    pub(super) list: &'a HostList,
    pub(super) input: &'a Entity<InputState>,
    pub(super) entry: Entry,
    pub(super) locked: bool,
    /// Whether to say why a host on this computer can stay blocked.
    pub(super) localhost_note: Option<Msg>,
}

/// The field that adds a host, its Add button, and under them what is
/// wrong with the entry or worth knowing about it.
pub(super) fn adder(
    adder: Adder<'_>,
    on_add: impl Fn(&mut gpui::Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let ready = matches!(adder.entry, Entry::Ready { .. });
    let refused = matches!(adder.entry, Entry::Refused(_));
    let mut input = Input::new(adder.input).dense().disabled(adder.locked);
    if refused {
        input = input.border_color(theme.danger);
    }
    let below: Vec<AnyElement> = match adder.entry {
        Entry::Blank => Vec::new(),
        Entry::Refused(why) => vec![line(
            IconName::CircleAlert,
            theme.danger,
            theme.danger,
            &why,
            cx,
        )],
        Entry::Ready { hints, .. } => hints
            .iter()
            .map(|hint| {
                if hint.warning {
                    line(
                        IconName::TriangleAlert,
                        theme.warning,
                        theme.foreground,
                        &hint.text,
                        cx,
                    )
                } else {
                    line(
                        IconName::Info,
                        theme.muted_foreground,
                        theme.muted_foreground,
                        &hint.text,
                        cx,
                    )
                }
            })
            .collect(),
    };
    v_flex()
        .gap_1()
        .px_4()
        .py_3()
        .child(
            h_flex()
                .gap_2()
                .child(div().flex_1().min_w_0().child(input))
                .child(
                    Button::new(SharedString::from(format!("add-{}", key(adder.list))))
                        .dense()
                        .outline()
                        .label(msg("settings-network-add"))
                        .disabled(adder.locked || !ready)
                        .on_click(move |_, window, cx| on_add(window, cx)),
                ),
        )
        .children(below)
        .children(adder.localhost_note.map(|text| note_with_code(&text, cx)))
        .into_any_element()
}

/// One line under the field: an icon in `icon_color` and `text` in
/// `text_color`, its `backticked` hosts in the code font.
fn line(icon: IconName, icon_color: Hsla, text_color: Hsla, text: &str, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .text_small()
        .text_color(text_color)
        .child(
            div()
                .pt_px()
                .child(Icon::new(icon).xsmall().text_color(icon_color)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(with_code(text, text_color, cx)),
        )
        .into_any_element()
}

/// An MCP server's name over the paths its exception reads and writes,
/// which the pane shows but doesn't change.
pub(super) fn server_header(
    name: &str,
    read: &[PathBuf],
    write: &[PathBuf],
    home: Option<&std::path::Path>,
    cx: &App,
) -> AnyElement {
    let paths = |label: Msg, paths: &[PathBuf]| {
        (!paths.is_empty()).then(|| {
            h_flex()
                .items_start()
                .gap_2()
                .child(note(label, cx).w(px(PATH_LABEL_WIDTH)).flex_none())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .children(paths.iter().map(|path| {
                            code(shown_path(path, home), cx).text_color(cx.theme().muted_foreground)
                        })),
                )
        })
    };
    v_flex()
        .gap_1()
        .px_4()
        .py_3()
        .child(
            div()
                .text_body()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(name.to_owned()),
        )
        .children(paths(msg("settings-network-reads"), read))
        .children(paths(msg("settings-network-writes"), write))
        .into_any_element()
}
