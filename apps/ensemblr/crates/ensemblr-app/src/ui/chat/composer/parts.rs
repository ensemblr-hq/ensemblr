//! The composer's pieces: an attachment's token in the field (icon, name,
//! a remove ×, 22 px, round), the tray of stored text with its two-line
//! previews, each opening its file on a click as a token does, the problem
//! strip, the `!` shell command's cue and the popup over the field. The queue's
//! strip is in `queue`.

use ensemblr_client::{FileMatch, IndexState};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::integrations::IssueState;
use ensemblr_ui::nested::{self, Inner};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::status_mark::{Tone, tone_color};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    Window, div, px, rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{InlineTokenContext, TextareaState};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::ComposerView;
use crate::command::chat::ChatTabCommand;
use crate::command::{self, CommandId};
use crate::model::chat::composer::{
    CHAT_MARK, ChatRef, ISSUE_MARK, LINEAR_MARK, PULL_MARK, PullState, Reference, ReferenceKind,
};
use crate::state::chat::composer::{ComposerState, Popup, PopupItem, popup_label};
use crate::strings::chat::composer as words;
use crate::strings::chat::status as status_words;
use crate::ui::chat::attachment::loading_for;
use crate::ui::forge_mark::{forge_tag, self_managed_host};

/// A token's height in the field.
const TOKEN_HEIGHT: f32 = 22.;

/// The icon before an attachment's name in its chip.
const TOKEN_ICON: f32 = 13.;

/// The most a popup shows before it scrolls.
const POPUP_HEIGHT: f32 = 280.;

/// A popup row's height: a gpui-component menu item's, so the popup reads
/// as every other menu.
const POPUP_ROW: f32 = 26.;

/// The lane a `#` row's identifier takes at least, so the titles of
/// `#42` and `ENG-120` start on one line.
const REFERENCE_ID_LANE: f32 = 4.5;

/// The room the popup keeps from the top of the chat's column, and the gap
/// under it, above the composer.
const POPUP_MARGIN: f32 = 8. + 4.;

/// The tallest the popup may be with `room` px between the top of the
/// chat's column and the composer: [`POPUP_HEIGHT`], or less so it stays
/// inside the column, never under a row and its padding. `room` is 0
/// until the column was measured.
pub(super) fn popup_max(room: f32) -> f32 {
    if room <= 0. {
        return POPUP_HEIGHT;
    }
    (room - POPUP_MARGIN).clamp(POPUP_ROW + 8., POPUP_HEIGHT)
}

/// A tray item's width.
const TRAY_ITEM: f32 = 220.;

/// Between two tray cards (`gap_2`).
const TRAY_GAP: f32 = 8.;

/// A tray card's height: its name's row, two lines of preview, padding.
const TRAY_CARD_HEIGHT: f32 = 84.;

/// Returns the tracker or file icon for attachment `kind`.
fn kind_icon(kind: AttachmentKind) -> Icon {
    match kind {
        AttachmentKind::Folder => Icon::new(IconName::Folder),
        AttachmentKind::Image => Icon::new(gpui::assets::IconName::Image),
        AttachmentKind::TerminalSelection | AttachmentKind::Terminal => {
            Icon::new(IconName::SquareTerminal)
        }
        AttachmentKind::Text
        | AttachmentKind::Diff
        | AttachmentKind::ReviewThreads
        | AttachmentKind::Issue => Icon::new(gpui::assets::IconName::FileText),
        AttachmentKind::File => Icon::new(IconName::File),
        AttachmentKind::LinearIssue => Icon::default().path(LINEAR_MARK),
        AttachmentKind::KaneoIssue => Icon::default().path("icons/kaneo.svg"),
        AttachmentKind::GithubIssue | AttachmentKind::GitlabIssue => {
            Icon::default().path(ISSUE_MARK)
        }
        AttachmentKind::PullRequest | AttachmentKind::MergeRequest => {
            Icon::default().path(PULL_MARK)
        }
        AttachmentKind::Session => Icon::default().path(CHAT_MARK),
    }
}

/// A token's icon: a file's or a folder's type in its own colours, any
/// other kind's glyph muted, a plain file while it attaches.
fn token_icon(attachment: Option<&Attachment>, cx: &App) -> AnyElement {
    match attachment.map(|attachment| (attachment.kind, &attachment.name)) {
        Some((AttachmentKind::File, name)) => ensemblr_ui::file_icon::file(name)
            .render(px(TOKEN_ICON))
            .into_any_element(),
        Some((AttachmentKind::Folder, name)) => ensemblr_ui::file_icon::folder(name, false)
            .render(px(TOKEN_ICON))
            .into_any_element(),
        other => other
            .map_or_else(|| Icon::new(IconName::File), |(kind, _)| kind_icon(kind))
            .size(px(TOKEN_ICON))
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
    }
}

/// What a click on a token does, past its ×: its file opens in a preview
/// tab, or comes to the front ([`crate::ui::chat::attachment`]).
pub(super) fn token_click(
    state: &Entity<ComposerState>,
) -> impl Fn(&gpui_component::input::InlineTokenClickEvent, &mut Window, &mut App) + 'static {
    let state = state.downgrade();
    move |event, window, cx| {
        let Some(state) = state.upgrade() else {
            return;
        };
        let composer = state.read(cx);
        let (app, workspace) = (composer.app().clone(), composer.workspace());
        let Some(attachment) = composer.attachment(event.token().id()).cloned() else {
            return;
        };
        let window = window.window_handle();
        let chip = (workspace, attachment.kind);
        let session = composer
            .timeline()
            .map(|timeline| timeline.read(cx).session());
        crate::ui::chat::attachment::click(&app, chip, session, &attachment.path, window, cx);
    }
}

/// What a click on a stored tray card does, past its ×: its file opens in
/// a preview tab, or comes to the front, as a token's does.
fn tray_click(
    composer: &WeakEntity<ComposerState>,
    attachment: &Attachment,
    window: &Window,
    cx: &mut App,
) {
    let Some(composer) = composer.upgrade() else {
        return;
    };
    let composer = composer.read(cx);
    let (app, workspace) = (composer.app().clone(), composer.workspace());
    let chip = (workspace, attachment.kind);
    let window = window.window_handle();
    let session = composer
        .timeline()
        .map(|timeline| timeline.read(cx).session());
    crate::ui::chat::attachment::click(&app, chip, session, &attachment.path, window, cx);
}

/// How the field draws each token: the attachment's icon and name, dimmed
/// with "Attaching…" while it is stored, and a remove ×. The field keeps
/// the renderer, so it holds both weakly: a strong `input` would keep the
/// field, and with it the composer and its tab's timeline, alive for ever.
pub(super) fn token_renderer(
    state: &Entity<ComposerState>,
    input: &Entity<TextareaState>,
) -> impl Fn(&InlineTokenContext, &mut Window, &mut App) -> AnyElement + 'static {
    let (state, input) = (state.downgrade(), input.downgrade());
    move |token, _, cx| {
        let Some(state) = state.upgrade() else {
            return gpui::Empty.into_any_element();
        };
        let id = token.token().id().clone();
        let composer = state.read(cx);
        let storing = composer.is_storing(&id);
        let attachment = composer.attachment(&id).cloned();
        let name: SharedString = attachment.as_ref().map_or_else(
            || token.token().label().clone(),
            |attachment| attachment.name.clone().into(),
        );
        let app = composer.app().read(cx);
        let reading = attachment
            .as_ref()
            .and_then(|held| loading_for(app, held, px(TOKEN_ICON), cx));
        let icon = reading.unwrap_or_else(|| token_icon(attachment.as_ref(), cx));
        let input = input.clone();
        let remove = id.clone();
        // A click on the chip, past its ×, opens its file (`token_click`).
        let opens = attachment
            .as_ref()
            .map_or(Err(words::STILL_ATTACHING), |attachment| {
                let tip = crate::ui::chat::attachment::ChipClick::tip_of(attachment);
                Ok(SharedString::from(tip))
            });
        let muted = cx.theme().muted;
        h_flex()
            .id(SharedString::from(format!("token-{id}")))
            .probe("composer-file-chip")
            .h(px(TOKEN_HEIGHT))
            .max_w(px(260.))
            // Its icon's ink as far in as its ×'s, the × one inset from
            // every edge (`ensemblr_ui::nested`).
            .pl(px(nested::lead(TOKEN_HEIGHT, TOKEN_ICON).round()))
            .pr(px(nested::inset(TOKEN_HEIGHT)))
            .gap_1()
            .rounded_full()
            .border_1()
            .border_color(cx.theme().border)
            .bg(if token.is_selected() {
                cx.theme().selection
            } else {
                muted
            })
            .map(|chip| match &opens {
                Ok(tip) => chip
                    .cursor_pointer()
                    .when(!token.is_selected(), |chip| {
                        chip.hover(|chip| chip.bg(Fill::Quiet.on(muted, cx)))
                    })
                    .tip(tip.clone()),
                Err(why) => chip.tip(*why),
            })
            .text_body()
            .text_color(if storing {
                cx.theme().muted_foreground
            } else {
                cx.theme().foreground
            })
            .child(icon)
            .child(div().min_w_0().truncate().child(name))
            .when(storing, |chip| {
                chip.child(div().text_small().child(words::STORING))
            })
            .child(
                Inner::icon(
                    SharedString::from(format!("remove-{id}")),
                    IconName::Close,
                    nested::size(TOKEN_HEIGHT),
                )
                .selector("composer-chip-remove")
                .tip(words::REMOVE)
                    .on_click(move |_, window, cx| {
                        let Some(input) = input.upgrade() else {
                            return;
                        };
                        let range = input
                            .read(cx)
                            .tokens()
                            .iter()
                            .find(|span| *span.token().id() == remove)
                            .map(gpui_component::input::InlineTokenSpan::range);
                        if let Some(range) = range {
                            input.update(cx, |input, cx| {
                                input.set_selected_range(range, cx);
                                input.replace("", window, cx);
                            });
                        }
                    }),
            )
            .into_any_element()
    }
}

/// The tray: stored text above the draft, each with its name, two lines
/// of preview and a remove ×. A delete in the field never takes one; a
/// click on a stored one, past its ×, opens its file as a token's does
/// ([`tray_click`]).
pub(super) fn tray(
    state: &Entity<ComposerState>,
    room: TrayRoom,
    cx: &Context<'_, ComposerView>,
) -> Option<AnyElement> {
    let items = state.read(cx).tray();
    if items.is_empty() {
        return None;
    }
    let (shown, more) = room.split(items.len());
    let toggle = (more > 0 || (room.open && room.split_closed(items.len()) > 0))
        .then(|| tray_toggle(more, cx));
    let hover = Fill::Quiet.on(cx.theme().muted, cx);
    let app = state.read(cx).app().read(cx);
    let cards = items.iter().take(shown).map(|item| {
        let held = item.attachment.as_ref();
        let reading = held.and_then(|held| loading_for(app, held, px(13.), cx));
        let (state, id) = (state.clone(), item.id.clone());
        let storing = item.attachment.is_none();
        let opens = item.attachment.clone();
        let composer = state.downgrade();
        v_flex()
            .id(SharedString::from(format!("tray-{}", item.id)))
            .flex_none()
            .w(px(TRAY_ITEM))
            .p_2()
            .gap_1()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .map(|card| match opens {
                Some(attachment) => card
                    .cursor_pointer()
                    .hover(|card| card.bg(hover))
                    .tip(SharedString::from(
                        crate::ui::chat::attachment::ChipClick::tip_of(&attachment),
                    ))
                    .on_click(move |_, window, cx| tray_click(&composer, &attachment, window, cx)),
                None => card.tip(words::STILL_ATTACHING),
            })
            .child(
                h_flex()
                    .gap_2()
                    .child(reading.unwrap_or_else(|| {
                        kind_icon(held.map_or(AttachmentKind::Text, |held| held.kind))
                            .size(px(13.))
                            .text_color(cx.theme().muted_foreground)
                            .into_any_element()
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(item.name.clone()),
                    )
                    .child(
                        Button::new(SharedString::from(format!("tray-remove-{}", item.id)))
                            .ghost()
                            .dense()
                            .icon(IconName::Close)
                            .tip(words::REMOVE)
                            .on_click(move |_, _, cx| {
                                state.update(cx, |state, cx| state.remove_tray(&id, cx));
                            }),
                    ),
            )
            .child(
                div()
                    .h(px(36.))
                    .overflow_hidden()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(if storing {
                        SharedString::from(words::STORING)
                    } else {
                        item.preview.clone()
                    }),
            )
    });
    Some(
        // Whole cards on as many rows as they need: none is cut at the
        // composer's edge with its name and remove × out of sight.
        h_flex()
            .id("composer-tray")
            .w_full()
            .flex_wrap()
            .gap_2()
            .children(cards.map(IntoElement::into_any_element))
            .children(toggle)
            .into_any_element(),
    )
}

/// The tray's last place: how many cards wait behind it, or, opened,
/// the way back to two rows.
fn tray_toggle(more: usize, cx: &Context<'_, ComposerView>) -> AnyElement {
    let label = if more > 0 {
        words::more_attachments(more)
    } else {
        words::FEWER_ATTACHMENTS.to_string()
    };
    div()
        .id("composer-tray-more")
        .flex_none()
        .w(px(TRAY_ITEM))
        .h(px(TRAY_CARD_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(cx.theme().border)
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .cursor_pointer()
        .hover(|style| style.bg(Fill::Hover.color(cx)))
        .active(|style| style.bg(Fill::Pressed.color(cx)))
        .on_click(cx.listener(|this, _, _, cx| this.toggle_tray(cx)))
        .child(label)
        .into_any_element()
}

/// The room the tray has: the composer's width, and whether it shows
/// every card.
#[derive(Debug, Clone, Copy)]
pub(super) struct TrayRoom {
    pub(super) width: f32,
    pub(super) open: bool,
}

impl TrayRoom {
    /// How many cards a row holds.
    fn per_row(self) -> usize {
        (1_u16..64)
            .take_while(|n| f32::from(*n + 1) * TRAY_ITEM + f32::from(*n) * TRAY_GAP <= self.width)
            .count()
            + 1
    }

    /// The cards shown and how many wait behind the count, for `count`
    /// cards: two rows at most, the last place the count's, until opened.
    pub(super) fn split(self, count: usize) -> (usize, usize) {
        let hidden = self.split_closed(count);
        if self.open || hidden == 0 {
            (count, 0)
        } else {
            (count - hidden, hidden)
        }
    }

    /// How many cards the closed tray keeps behind its count.
    fn split_closed(self, count: usize) -> usize {
        let cap = 2 * self.per_row();
        if count <= cap { 0 } else { count - (cap - 1) }
    }
}

/// The problem strip: why the last thing asked didn't happen, dismissable.
/// The line in the box while the draft is a `!` shell command: where it
/// runs, and that the agent watches it (ADR 0188).
pub(super) fn shell_cue(cx: &App) -> impl IntoElement {
    h_flex()
        .id("composer-shell-cue")
        .debug_selector(|| "composer-shell-cue".to_owned())
        .px_1()
        .gap_2()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(
            Icon::new(IconName::SquareTerminal)
                .size(px(14.))
                .text_color(cx.theme().primary),
        )
        .child(div().flex_1().min_w_0().child(words::SHELL_CUE))
}

/// `sentence` with the first line of the Harness's `detail` after a colon,
/// so the strip says why in its own words; `sentence` alone without one.
fn sentence_with_reason(sentence: SharedString, detail: Option<&str>) -> SharedString {
    let reason = detail
        .and_then(|detail| detail.lines().map(str::trim).find(|line| !line.is_empty()))
        .filter(|reason| !sentence.contains(reason));
    match reason {
        Some(reason) => {
            crate::strings::chat::composer::with_reason(sentence.trim_end_matches('.'), reason)
                .into()
        }
        None => sentence,
    }
}

/// The strip's one line over the field when a send or a change failed: the
/// attention triangle, the sentence with the reason after it (its full words
/// in the tooltip), Pick another model when the model was refused, and
/// Dismiss.
///
/// Takes the sentence, the composer's state (for the refusal and Dismiss)
/// and the app; returns the strip. The text takes the width the triangle and
/// the buttons leave and wraps in it; its small basis keeps a long sentence on
/// their row, and the buttons move under it only where it would get narrower.
pub(super) fn problem(
    problem: SharedString,
    state: &Entity<ComposerState>,
    cx: &App,
) -> impl IntoElement {
    let refusal = state.read(cx).refusal().cloned();
    let picks_model = refusal.as_ref().is_some_and(|refusal| refusal.picks_model);
    let detail = refusal.and_then(|refusal| refusal.detail);
    let problem = sentence_with_reason(problem, detail.as_deref());
    let state = state.clone();
    h_flex()
        .id("composer-problem")
        .flex_wrap()
        .items_center()
        .px_1()
        .gap_x_2()
        .gap_y_1()
        .text_body()
        .text_color(cx.theme().foreground)
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(px(14.))
                .text_color(tone_color(Tone::Needs, cx)),
        )
        .child(
            div()
                .id("composer-problem-text")
                .flex_grow(1.)
                .flex_basis(px(160.))
                .min_w(px(160.))
                .child(problem)
                .when_some(detail, |text, detail| text.tip(Tip::new(detail))),
        )
        .when(picks_model, |strip| {
            let command = CommandId::ChatTab(ChatTabCommand::ToggleModelPicker);
            strip.child(
                Button::new("composer-problem-pick-model")
                    .outline()
                    .dense()
                    .label(status_words::PICK_ANOTHER_MODEL)
                    .tip(status_words::PICK_ANOTHER_MODEL_TIP)
                    .on_click(move |_, window, cx| {
                        window.dispatch_action(command::action(command), cx);
                    }),
            )
        })
        .child(
            Button::new("composer-problem-dismiss")
                .ghost()
                .dense()
                .icon(IconName::Close)
                .tip(words::DISMISS)
                .on_click(move |_, _, cx| state.update(cx, ComposerState::clear_problem)),
        )
}

impl ComposerView {
    /// The popup over the field, while one is open: it rises from the
    /// frame's top edge, so it covers the notices above rather than
    /// floating over them.
    pub(super) fn popup(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let popup = self.state.read(cx).popup()?.clone();
        let state = self.state.clone();
        let footer = popup.index.and_then(|index| match index {
            IndexState::Building => Some(words::INDEXING),
            IndexState::Capped { .. } => Some(words::CAPPED),
            IndexState::Ready => None,
        });
        // The first `@` waits for its answer with nothing to show: no frame.
        if popup.items.is_empty() && footer.is_none() {
            return None;
        }
        let rows = popup.items.iter().enumerate().map(|(index, item)| {
            let state = state.clone();
            popup_row(&popup, index, item, cx).on_click(move |_, _, cx| {
                state.update(cx, |state, cx| state.pick(index, cx));
            })
        });
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_full()
                .pb_2()
                .child(
                    v_flex()
                        .id("composer-popup")
                        .max_h(px(popup_max(self.room_above())))
                        .overflow_y_scroll()
                        .track_scroll(&self.popup_scroll)
                        .p_1()
                        .gap_y_1()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().popover)
                        .text_color(cx.theme().popover_foreground)
                        .shadow_md()
                        .map(|popup| ensemblr_ui::chrome::floating(popup, cx))
                        .children(rows)
                        .when_some(footer, |list, footer| {
                            list.child(
                                div()
                                    .px_2()
                                    .pt_1()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(footer),
                            )
                        }),
                )
                .into_any_element(),
        )
    }
}

/// `row` as one that can be picked: the pointer, and the hover fill unless
/// it is `selected`. `cx` reads the theme.
fn pickable(row: gpui::Stateful<gpui::Div>, selected: bool, cx: &App) -> gpui::Stateful<gpui::Div> {
    row.cursor_pointer().when(!selected, |row| {
        row.hover(|style| {
            style
                .bg(Fill::Hover.color(cx))
                .text_color(cx.theme().accent_foreground)
        })
    })
}

/// The row of `item`, the `index`th of `popup`: filled while it is the one
/// selected. `cx` reads the theme.
fn popup_row(popup: &Popup, index: usize, item: &PopupItem, cx: &App) -> gpui::Stateful<gpui::Div> {
    let selected = index == popup.selected && popup.has_items();
    let row = h_flex()
        .id(("composer-popup-row", index))
        .aria_label(popup_label(item))
        .flex_none()
        .h(px(POPUP_ROW))
        .px_2()
        .gap_2()
        .rounded(cx.theme().radius.min(px(8.)))
        .text_body()
        .when(selected, |row| {
            row.bg(Fill::Selected.color(cx))
                .text_color(cx.theme().accent_foreground)
        });
    match item {
        PopupItem::Chat(chat) => pickable(row, selected, cx).child(chat_row(chat, cx)),
        PopupItem::File(found) => pickable(row, selected, cx)
            .child(
                if found.dir {
                    ensemblr_ui::file_icon::folder_at(&found.path, false)
                } else {
                    ensemblr_ui::file_icon::file_at(&found.path)
                }
                .render(px(14.)),
            )
            .child(matched(found, cx)),
        PopupItem::Command(command) => pickable(row, selected, cx)
            .child(
                div()
                    .flex_none()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(format!("/{}", command.name)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(command.description.clone()),
            ),
        PopupItem::Reference(reference) => pickable(row, selected, cx)
            .child(reference_mark(reference, cx))
            .child(
                div()
                    .flex_none()
                    .min_w(rems(REFERENCE_ID_LANE))
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(reference.identifier.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(reference.title.clone()),
            )
            .children(reference_host_tag(reference).map(|host| {
                div()
                    .flex_none()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(host)
            }))
            .child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(reference_tag(reference)),
            ),
        PopupItem::Note(note) => row.text_color(cx.theme().muted_foreground).child(*note),
        PopupItem::HeldBack(note) => row
            .text_color(cx.theme().muted_foreground)
            .child(div().min_w_0().truncate().child(note.clone())),
    }
}

/// An `@` row's chat: its tab's icon, a chat's, a Manager's or a Leaf's,
/// its name, and what it is in words, closed or not.
fn chat_row(chat: &ChatRef, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(
            crate::ui::chat::sub_agent::kind_icon(chat.kind)
                .flex_none()
                .size(px(REFERENCE_MARK))
                .text_color(muted),
        )
        .child(div().flex_1().min_w_0().truncate().child(chat.name.clone()))
        .child(
            div()
                .flex_none()
                .text_small()
                .text_color(muted)
                .child(words::chat_tag(chat.kind, chat.closed)),
        )
}

/// Returns the host `reference`'s page is on, or nothing for an address
/// that doesn't read as one.
fn reference_host(reference: &Reference) -> String {
    url::Url::parse(&reference.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Returns the host `reference`'s forge mark can't say, open or closed: a
/// forge issue's self-managed host.
fn reference_host_tag(reference: &Reference) -> Option<String> {
    if !matches!(
        reference.kind,
        ReferenceKind::GithubIssue | ReferenceKind::GitlabIssue
    ) {
        return None;
    }
    let host = reference_host(reference);
    self_managed_host(reference.kind.forge(), &host)
        .filter(|host| !host.is_empty())
        .map(str::to_owned)
}

/// Returns the tag for `reference`: a Tracker issue's organization and state,
/// or a closed forge issue's or a request's state.
fn reference_tag(reference: &Reference) -> SharedString {
    match reference.kind {
        ReferenceKind::KaneoIssue => {
            words::kaneo_tag(reference.organization.as_deref(), &reference.state_name).into()
        }
        ReferenceKind::LinearIssue => {
            words::linear_tag(reference.organization.as_deref(), &reference.state_name).into()
        }
        ReferenceKind::GithubIssue | ReferenceKind::GitlabIssue => {
            if reference.state.is_some_and(IssueState::is_terminal) {
                words::closed_issue_tag(reference.kind.forge()).into()
            } else {
                SharedString::default()
            }
        }
        ReferenceKind::PullRequest(state) | ReferenceKind::MergeRequest(state) => {
            words::pull_request(reference.kind.forge(), state).into()
        }
    }
}

/// Returns the mark for `reference` using theme colours from `cx`: Linear's
/// mark, an open issue's forge, or the pull or merge request's state mark
/// (open, draft, merged, closed) in the tones the sidebar gives it
/// (ADR 0138).
fn reference_mark(reference: &Reference, cx: &App) -> AnyElement {
    use ensemblr_ui::status_mark::{Shape, Tone, glyph, tone_color};
    let icon = |path: &'static str| {
        Icon::default()
            .path(path)
            .flex_none()
            .size(px(REFERENCE_MARK))
            .into_any_element()
    };
    let kind = reference.kind;
    let (shape, tone) = match kind {
        ReferenceKind::LinearIssue => return icon(LINEAR_MARK),
        ReferenceKind::KaneoIssue => return icon("icons/kaneo.svg"),
        ReferenceKind::GithubIssue | ReferenceKind::GitlabIssue => {
            return forge_tag(
                SharedString::from(format!("reference-forge-{}", reference.url)),
                kind.forge(),
                &reference_host(reference),
                cx,
            )
            .into_any_element();
        }
        ReferenceKind::PullRequest(state) | ReferenceKind::MergeRequest(state) => match state {
            PullState::Open => (Shape::PullRequest, Tone::Idle),
            PullState::Draft => (Shape::PullRequestDraft, Tone::Idle),
            PullState::Merged => (Shape::Merged, Tone::Merged),
            PullState::Closed => (Shape::PullRequestClosed, Tone::Idle),
        },
    };
    glyph(shape, REFERENCE_MARK, tone_color(tone, cx))
}

/// How wide a `#` row's mark is, as the other popups' icons.
const REFERENCE_MARK: f32 = 14.;

/// A file's path with the characters the query matched in 600: the file
/// name first, its folder after it in secondary.
fn matched(found: &FileMatch, cx: &App) -> impl IntoElement {
    let path = found.path.to_string_lossy().into_owned();
    // The name's characters start where its folder's end.
    let (folder, name) = match path.rsplit_once('/') {
        Some((folder, name)) => (Some(folder.to_owned()), name.to_owned()),
        None => (None, path.clone()),
    };
    let skip = folder
        .as_ref()
        .map_or(0, |folder| folder.chars().count() + 1);
    let positions: Vec<u32> = found
        .positions
        .iter()
        .filter_map(|at| usize::try_from(*at).ok()?.checked_sub(skip))
        .filter_map(|at| u32::try_from(at).ok())
        .collect();
    let ink = cx.theme().foreground;
    let runs = bold_runs(&name, &positions)
        .into_iter()
        .map(move |(text, bold)| {
            div()
                .flex_none()
                .when(bold, |run| run.font_weight(FontWeight::SEMIBOLD))
                .child(text)
        });
    h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .child(h_flex().flex_none().text_color(ink).children(runs))
        .when_some(folder, |row, folder| {
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(folder),
            )
        })
}

/// `text` cut into runs, bold where `positions` (character indices) say.
fn bold_runs(text: &str, positions: &[u32]) -> Vec<(String, bool)> {
    let mut runs: Vec<(String, bool)> = Vec::new();
    for (at, character) in text.chars().enumerate() {
        let bold = u32::try_from(at).is_ok_and(|at| positions.contains(&at));
        match runs.last_mut() {
            Some((run, same)) if *same == bold => run.push(character),
            _ => runs.push((character.to_string(), bold)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    /// Verifies an own Kaneo issue without Backlog metadata retains its Tracker's name in the menu.
    #[test]
    fn own_kaneo_issue_tag_never_falls_back_to_linear() {
        use ensemblr_core::integrations::KaneoIssueRef;
        use ensemblr_core::{Source, Tracker};
        let source = Source::Issue {
            title: "Own issue".into(),
            url: "https://kaneo.example/acme/task/APP-30".into(),
            tracker: Tracker::Kaneo(Box::new(KaneoIssueRef {
                organization: ensemblr_core::integrations::KaneoOrganizationId::new("org"),
                issue: ensemblr_core::integrations::KaneoIssueId::new("opaque"),
                key: "APP-30".into(),
                project: ensemblr_core::integrations::KaneoProjectId::new("project"),
            })),
        };
        let reference = crate::model::chat::composer::own_issue(&source).unwrap();
        assert_eq!(super::reference_tag(&reference).as_ref(), "Kaneo");
    }

    use super::{bold_runs, sentence_with_reason};

    #[test]
    fn matched_characters_are_cut_into_bold_runs() {
        assert_eq!(
            bold_runs("src/lib.rs", &[4, 5, 6]),
            vec![
                ("src/".to_owned(), false),
                ("lib".to_owned(), true),
                (".rs".to_owned(), false)
            ]
        );
        assert_eq!(bold_runs("", &[0]), Vec::new());
    }

    #[test]
    fn the_strip_puts_the_providers_first_line_after_a_colon_once() {
        let sentence = || "Codex didn't take the model gpt-x.".into();
        assert_eq!(
            sentence_with_reason(sentence(), Some("\n  not offered\nmore")),
            "Codex didn't take the model gpt-x: not offered"
        );
        assert_eq!(
            sentence_with_reason(sentence(), None),
            "Codex didn't take the model gpt-x."
        );
    }
}

#[cfg(test)]
mod tray_tests {
    use super::TrayRoom;

    #[test]
    fn the_tray_keeps_two_rows_and_counts_the_rest_until_opened() {
        // 610 wide holds two cards a row: three cards and the count.
        let closed = TrayRoom {
            width: 610.,
            open: false,
        };
        assert_eq!(closed.split(4), (4, 0));
        assert_eq!(closed.split(5), (3, 2));
        assert_eq!(closed.split(9), (3, 6));
        let open = TrayRoom {
            width: 610.,
            open: true,
        };
        assert_eq!(open.split(9), (9, 0));
        // Unmeasured: one a row.
        assert_eq!(
            TrayRoom {
                width: 0.,
                open: false
            }
            .split(3),
            (1, 2)
        );
        // 1220 wide: five a row.
        assert_eq!(
            TrayRoom {
                width: 1220.,
                open: false
            }
            .split(10),
            (10, 0)
        );
        assert_eq!(
            TrayRoom {
                width: 1220.,
                open: false
            }
            .split(11),
            (9, 2)
        );
    }
}

#[cfg(test)]
mod tag_tests {
    use ensemblr_core::integrations::IssueState;

    use super::{Reference, ReferenceKind, reference_host_tag, reference_tag};

    /// Returns an open forge issue of `kind` whose page is `url`.
    fn open_issue(kind: ReferenceKind, url: &str) -> Reference {
        Reference {
            kind,
            identifier: "#1".to_owned(),
            title: "Title".to_owned(),
            url: url.to_owned(),
            organization: None,
            state: None,
            state_name: String::new(),
        }
    }

    #[test]
    fn an_open_forge_issue_leaves_the_forge_to_its_mark() {
        let public = open_issue(
            ReferenceKind::GithubIssue,
            "https://github.com/a/b/issues/1",
        );
        assert_eq!(reference_tag(&public).as_ref(), "");
        assert_eq!(reference_host_tag(&public), None);
    }

    #[test]
    fn a_self_managed_issue_keeps_its_host_beside_the_state_when_closed() {
        let mut own = open_issue(
            ReferenceKind::GitlabIssue,
            "https://git.acme.dev/a/b/-/issues/1",
        );
        assert_eq!(reference_host_tag(&own).as_deref(), Some("git.acme.dev"));
        own.state = Some(IssueState::Completed);
        assert_eq!(reference_tag(&own).as_ref(), "Closed GitLab issue");
        assert_eq!(reference_host_tag(&own).as_deref(), Some("git.acme.dev"));
    }
}
