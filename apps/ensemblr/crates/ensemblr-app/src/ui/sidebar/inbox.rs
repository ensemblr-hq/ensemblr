//! The sidebar's message bell (ADR 0252): beside the health mark while an
//! agent's message waits unread, a popover listing each one, newest first.
//! A row opens its sender's Workspace and Session and clears the message;
//! nothing expires it, so it stays until a row is opened.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::status_mark::{Shape, Tone, mark};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, v_flex};

use super::{OpenPopover, Sidebar};
use crate::command::OpenNotification;
use crate::model::notifications::Notification;
use crate::state::app::AppState;
use crate::strings::notifications as words;

/// The popover's width.
const POPOVER_WIDTH: f32 = 320.;

/// The height the list reaches before it scrolls.
const MAX_HEIGHT: f32 = 360.;

/// The bell and its popover, or nothing while no message is unread.
///
/// # Arguments
/// * `sidebar` - The sidebar, which knows whether the popover is open.
/// * `app` - The app state holding the unread notifications.
/// * `cx` - The sidebar's context, for the open-change listener.
///
/// # Returns
/// The element, `None` when there is nothing unread.
pub(super) fn bell(
    sidebar: &Sidebar,
    app: &AppState,
    cx: &Context<'_, Sidebar>,
) -> Option<AnyElement> {
    let unread = app.notifications().unread();
    if unread.is_empty() {
        return None;
    }
    let failure = app.notification_failure().map(str::to_owned);
    let rows: Vec<(Notification, String)> = unread
        .iter()
        .rev()
        .map(|note| (note.clone(), workspace_name(app, note)))
        .collect();
    let trigger = Button::new("inbox")
        .ghost()
        .dense()
        .probe("inbox")
        .tip(Tip::new(words::unread(rows.len())))
        .child(mark(Shape::NeedsYou, Tone::Needs, cx));
    Some(
        ensemblr_ui::chrome::overlay(Popover::new("inbox-popover"), cx)
            .anchor(Anchor::BottomLeft)
            .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
            .open(sidebar.popover == Some(OpenPopover::Inbox))
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.set_popover_open(OpenPopover::Inbox, *open, cx);
            }))
            .trigger(trigger)
            .content({
                let sidebar = cx.entity().downgrade();
                move |_, _, cx| panel(&rows, failure.as_deref(), &sidebar, cx)
            })
            .child(super::footer::top_probe(cx))
            .into_any_element(),
    )
}

/// The name of the Workspace `note` came from, or the words for one that
/// was removed.
fn workspace_name(app: &AppState, note: &Notification) -> String {
    app.store().workspace(note.workspace).map_or_else(
        || words::WORKSPACE_GONE.get().to_owned(),
        |workspace| workspace.name.to_string(),
    )
}

/// The popover: a heading, the last failed clear if any, then one row per
/// unread message in a list that scrolls, so every message is reachable.
fn panel(
    rows: &[(Notification, String)],
    failure: Option<&str>,
    sidebar: &gpui::WeakEntity<Sidebar>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .w(px(POPOVER_WIDTH))
        .gap_1()
        .child(
            div()
                .text_small()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(words::TITLE),
        )
        .children(failure.map(|failure| {
            div()
                .px_2()
                .text_small()
                .text_color(cx.theme().danger)
                .child(failure.to_owned())
        }))
        .child(
            v_flex()
                .id("inbox-list")
                .max_h(px(MAX_HEIGHT))
                .overflow_y_scroll()
                .gap_1()
                .children(
                    rows.iter()
                        .map(|(note, workspace)| row(note, workspace, sidebar, cx)),
                ),
        )
        .into_any_element()
}

/// One message as a ghost [`Button`], so Tab reaches it and Enter or Space
/// opens it as for any button: `note`'s text and why under the `workspace`
/// label, in `cx`'s theme colours. Opening it dispatches the open action,
/// then closes the popover through the weak `sidebar` handle.
fn row(
    note: &Notification,
    workspace: &str,
    sidebar: &gpui::WeakEntity<Sidebar>,
    cx: &App,
) -> AnyElement {
    let id = note.id.clone();
    let sidebar = sidebar.clone();
    let body = v_flex()
        .w_full()
        .items_start()
        .gap_1()
        .text_left()
        .child(
            div()
                .w_full()
                .truncate()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(workspace.to_owned()),
        )
        .child(div().w_full().whitespace_normal().child(note.text.clone()))
        .children(words::reason(&note.reason).map(|reason| {
            div()
                .w_full()
                .whitespace_normal()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(reason)
        }));
    Button::new(gpui::SharedString::from(format!(
        "inbox-row-{:?}-{}",
        id.source, id.id
    )))
    .ghost()
    .w_full()
    .h_auto()
    .py_1()
    .tip(Tip::new(words::OPEN.get()))
    .child(body)
    .on_click(move |_, window, cx| {
        window.dispatch_action(Box::new(OpenNotification { id: id.clone() }), cx);
        let sidebar = sidebar.clone();
        cx.defer(move |cx| {
            let _gone = sidebar.update(cx, |this, cx| {
                this.set_popover_open(OpenPopover::Inbox, false, cx);
            });
        });
    })
    .into_any_element()
}
