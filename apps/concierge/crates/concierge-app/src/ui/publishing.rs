//! The Task header's Publish button (ADR 0095): it opens a panel that
//! publishes the Task as a new Published copy and lists the copies it has,
//! each with its address, a button to copy and open it, and Unpublish. Off,
//! with the reason, while this Machine isn't signed in to a Sync server.

use concierge_client::PublishedCopy;
use ensemblr_ui::markdown::is_web;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, ClipboardItem, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use crate::model::publishing::{
    NO_COPIES, NOTE, SIGN_IN_FIRST, TOOLTIP, UNPUBLISH_NOTE, UNPUBLISH_TITLE, badge, publish_label,
    published_line,
};
use crate::model::selection::SettingsSection;
use crate::state::task::TaskModel;
use crate::ui::main_window::confirm::{Question, confirm};
use crate::ui::parts::now_ms;
use crate::words::{tr, tr_with};

/// How wide the panel is.
const PANEL_WIDTH: f32 = 360.;

/// How tall the list of copies grows before it scrolls, so a Task with many
/// keeps every Unpublish inside a laptop's window.
const LIST_HEIGHT: f32 = 320.;

/// The header's globe and its panel, with how many copies there are once
/// there are any. `open` is whether the panel shows; `on_open_change` hears
/// the user open or close it.
pub(crate) fn publish_button(
    model: &Entity<TaskModel>,
    open: bool,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let glyph = Button::new("task-publish-button")
        .ghost()
        .icon(Lucide::Globe);
    let count = badge(model.read(cx).published_copies());
    let model = model.clone();
    let popover = ensemblr_ui::chrome::overlay(Popover::new("task-publish"), cx)
        .anchor(Anchor::TopRight)
        .open(open)
        .on_open_change(on_open_change)
        // The globe alone doesn't say what it is: its word and count beside
        // it, the header's one other named icon after Outputs.
        .trigger(
            glyph
                .label(count.map_or_else(
                    || tr("sharing-publish").to_owned(),
                    |count| tr_with("sharing-published-count", &[("count", count.into())]),
                ))
                .tip(TOOLTIP),
        )
        .content(move |_, _, cx| panel(&model, cx));
    div()
        .debug_selector(|| "publish-button".to_owned())
        .child(popover)
        .into_any_element()
}

/// The panel: the note, the Publish button, why a request failed, and the
/// copies.
fn panel(model: &Entity<TaskModel>, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    let task = model.read(cx);
    let (copies, busy) = (task.published_copies(), task.is_publishing());
    let signed_out = task.publishing_needs_sign_in();
    let publish_model = model.clone();
    v_flex()
        .debug_selector(|| "publish-panel".to_owned())
        .w(px(PANEL_WIDTH))
        .gap_3()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(tr("sharing-published-copies")),
        )
        .child(
            div()
                .text_small()
                .text_color(theme.muted_foreground)
                .child(NOTE),
        )
        .when(signed_out, |panel| {
            panel.child(
                div()
                    .debug_selector(|| "publish-sign-in".to_owned())
                    .text_small()
                    .text_color(theme.warning)
                    .child(SIGN_IN_FIRST),
            )
        })
        // Signed out, the way to sign in takes Publish's place.
        .child(h_flex().child(if signed_out {
            let app = task.app().clone();
            Button::new("publish-sign-in-open")
                .dense()
                .outline()
                .label(tr("sharing-open-account-settings"))
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| {
                        app.show_settings_section(SettingsSection::Account, cx);
                    });
                })
        } else {
            Button::new("publish-now")
                .dense()
                .primary_action(!busy, cx)
                .label(publish_label(copies))
                .loading(busy)
                .on_click(move |_, _, cx| {
                    publish_model.update(cx, TaskModel::publish);
                })
        }))
        .children(task.publishing_error().map(|error| {
            div()
                .debug_selector(|| "publish-error".to_owned())
                .text_small()
                .text_color(theme.danger)
                .child(SharedString::from(error.to_owned()))
        }))
        .child(copy_list(model, copies, busy, cx))
}

fn copy_list(
    model: &Entity<TaskModel>,
    copies: &[PublishedCopy],
    busy: bool,
    cx: &App,
) -> AnyElement {
    if copies.is_empty() {
        return div()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(NO_COPIES)
            .into_any_element();
    }
    let now = now_ms(cx);
    div()
        .id("publish-copies")
        .max_h(px(LIST_HEIGHT))
        .overflow_y_scrollbar()
        .child(
            v_flex().gap_2().children(
                copies
                    .iter()
                    .enumerate()
                    .map(|(index, copy)| copy_row(model, index, copy, now, busy, cx)),
            ),
        )
        .into_any_element()
}

/// One copy: when it was published, its address, and its buttons, which
/// wrap when their words outrun the card.
///
/// Takes the Task's `model`, the copy's place `index` in the list, the `copy`,
/// the time `now`, whether a change is `busy`, and the app's `cx`; returns the
/// row. The address is cut short to fit the panel, so the whole of it is a
/// hover away.
fn copy_row(
    model: &Entity<TaskModel>,
    index: usize,
    copy: &PublishedCopy,
    now: u64,
    busy: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let (copy_url, open_url) = (copy.url.clone(), copy.url.clone());
    let web = is_web(&copy.url);
    let (model, id) = (model.clone(), copy.id.clone());
    v_flex()
        .debug_selector(move || format!("published-copy-{index}"))
        .gap_1()
        .p_2()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .text_small()
                .text_color(theme.muted_foreground)
                .child(published_line(copy, now)),
        )
        .child({
            let whole = SharedString::from(copy.url.clone());
            div()
                .id(("published-copy-url", index))
                .text_body()
                .font_family(theme.mono_font_family.clone())
                .truncate()
                .tip(Tip::code(whole.clone()))
                .child(whole)
        })
        .child(
            h_flex()
                .flex_wrap()
                .gap_1()
                .when(web, |row| {
                    row.child(
                        Button::new(("published-copy-address", index))
                            .dense()
                            .ghost()
                            .icon(Lucide::Copy)
                            .label(tr("sharing-copy-address"))
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy_url.clone()));
                            }),
                    )
                    .child(
                        Button::new(("published-copy-open", index))
                            .dense()
                            .ghost()
                            .icon(Lucide::ExternalLink)
                            .label(tr("sharing-open"))
                            .on_click(move |_, _, cx| cx.open_url(&open_url)),
                    )
                })
                .child(div().flex_1())
                .child(
                    Button::new(("published-copy-unpublish", index))
                        .probe(format!("published-copy-unpublish-{index}"))
                        .dense()
                        .ghost()
                        .label(tr("sharing-unpublish"))
                        .disabled(busy)
                        .on_click(move |_, window, cx| {
                            let (model, id) = (model.clone(), id.clone());
                            confirm(
                                Question {
                                    title: UNPUBLISH_TITLE.into(),
                                    description: UNPUBLISH_NOTE.into(),
                                    ok: tr("sharing-unpublish").into(),
                                    variant: ButtonVariant::Danger,
                                },
                                move |cx| {
                                    let id = id.clone();
                                    model.update(cx, |model, cx| model.unpublish(id, cx));
                                },
                                window,
                                cx,
                            );
                        }),
                ),
        )
        .into_any_element()
}
