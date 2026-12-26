//! The checkpoint picker and the restore dialog, both 560 wide (DL §4.1):
//! a title, what a pick means, the list or the files that change and the
//! notes that keep the user's work safe. Each is a view that notifies itself
//! when the daemon answers.

use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_client::{CheckpointInfo, CheckpointPreview, SessionSummary};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::parts::Dense as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::model::agent::files::undo;
use crate::state::agent::files::{Load, Picker, Restore};
use crate::state::app::AppState;
use crate::strings::agent::files as words;

/// A picker row: two lines.
const PICKER_ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;
/// The room between two picker rows.
const PICKER_GAP: f32 = ensemblr_ui::space::TIGHT;
/// The most picker rows that show before the list scrolls.
const PICKER_ROWS: usize = 7;
/// A file's row in the restore dialog.
const FILE_ROW: f32 = ensemblr_ui::space::rows::DENSE;
/// The most file rows that show before the list scrolls.
const FILE_ROWS: usize = 8;

/// Opens `workspace`'s checkpoint picker, its list asked for now.
pub(super) fn open_picker(
    app: Entity<AppState>,
    workspace: WorkspaceId,
    branchable: Option<SessionId>,
    window: &mut Window,
    cx: &mut App,
) {
    let picker = cx.new(|cx| Picker::new(app, workspace, branchable, cx));
    show_picker(&picker, window, cx);
}

/// Opens `picker` as a dialog.
pub(crate) fn show_picker(picker: &Entity<Picker>, window: &mut Window, cx: &mut App) {
    dialog::open(Size::Medium, picker, window, cx);
}

/// Opens the restore dialog of `point`, its preview asked for now.
pub(super) fn open_restore(
    app: Entity<AppState>,
    point: (WorkspaceId, TurnId),
    prompt: Option<String>,
    can_branch: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let restore = cx.new(|cx| Restore::new(app, point, prompt, can_branch, cx));
    show_restore(&restore, window, cx);
}

/// Opens `restore` as a dialog.
pub(crate) fn show_restore(restore: &Entity<Restore>, window: &mut Window, cx: &mut App) {
    dialog::open(Size::Medium, restore, window, cx);
}

/// A line of secondary text.
fn note(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// A failure in a block: its mark and one sentence (DL §4.1).
fn failed(text: SharedString, cx: &App) -> gpui::Div {
    h_flex()
        .gap_2()
        .text_body()
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(px(14.))
                .text_color(cx.theme().danger),
        )
        .child(div().min_w_0().child(text))
}

/// Retry, beside a load that failed.
fn retry(on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static) -> Button {
    Button::new("files-dialog-retry")
        .ghost()
        .dense()
        .label(words::RETRY)
        .on_click(on_click)
}

/// `rows` flat bars at the height of the text they stand for (DL §4.1:
/// no shimmer, no shift).
fn skeleton(rows: usize, height: f32, cx: &App) -> impl IntoElement {
    let bar = cx.theme().skeleton;
    v_flex().children((0..rows).map(move |row| {
        h_flex()
            .h(px(height))
            .child(div().h(px(10.)).rounded_sm().bg(bar).w(px(if row % 2 == 0 {
                300.
            } else {
                220.
            })))
    }))
}

/// The list's bordered well, `rows` rows of `row` tall at most.
fn well(rows: usize, most: usize, row: f32, cx: &App) -> gpui::Div {
    #[expect(clippy::cast_precision_loss, reason = "a handful of rows, as a height")]
    let height = rows.min(most) as f32 * row;
    div()
        .h(px(height + 2.))
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .overflow_hidden()
}

impl Dialog for Picker {
    /// Returns the title, reflecting the last refusal using `cx`.
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::PICKER_TITLE.into())
    }

    /// Returns the action label from the current view and work state in `cx`.
    fn button(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::RESTORE.into())
    }

    /// Returns whether the loaded preview permits submission in `cx`.
    fn ready(&self, _: &Context<'_, Self>) -> bool {
        self.chosen().is_some()
    }

    /// The list, so ↑, ↓ and ↵ work at once.
    fn first(&self, _: &App) -> Option<FocusHandle> {
        Some(self.focus.clone())
    }

    /// Opens the selected checkpoint's restore once the picker has closed.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let Some(info) = self.chosen() else {
            return Task::ready(Ok(false));
        };
        let can_branch = self.branchable.is_some() && self.branchable == info.session;
        let (app, point) = (self.app.clone(), (self.workspace, info.turn));
        let prompt = Some(info.prompt.clone());
        window.defer(cx, move |window, cx| {
            open_restore(app, point, prompt, can_branch, window, cx);
        });
        Task::ready(Ok(true))
    }
}

impl Render for Picker {
    /// Draws the current view in the supplied window and `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let body = match &self.rows {
            Load::Loading => skeleton(3, PICKER_ROW, cx).into_any_element(),
            Load::Failed(text) => failed(text.clone(), cx)
                .child(retry(cx.listener(|this, _, _, cx| this.load(cx))))
                .into_any_element(),
            Load::Ready(rows) if rows.is_empty() => {
                note(words::PICKER_EMPTY, cx).into_any_element()
            }
            Load::Ready(rows) => list_box(rows.len())
                .relative()
                .child(
                    uniform_list("checkpoints", rows.len(), cx.processor(Self::rows))
                        .track_scroll(&self.scroll)
                        .size_full(),
                )
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
                .into_any_element(),
        };
        v_flex()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "up" => this.step(-1),
                    "down" => this.step(1),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .gap_3()
            .child(note(words::PICKER_NOTE, cx))
            .child(body)
    }
}

/// The picker's list: whole rows, [`PICKER_GAP`] apart, at most
/// [`PICKER_ROWS`] before it scrolls; no frame of its own inside the
/// dialog's.
fn list_box(rows: usize) -> gpui::Div {
    #[expect(clippy::cast_precision_loss, reason = "a handful of rows, as a height")]
    let shown = rows.min(PICKER_ROWS) as f32;
    div().h(px(shown * (PICKER_ROW + PICKER_GAP) - PICKER_GAP))
}

impl Picker {
    /// The picker's rows in `range`: the prompt over its chat, its age and
    /// how many files a restore would change.
    fn rows(
        &mut self,
        range: Range<usize>,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let Load::Ready(rows) = &self.rows else {
            return Vec::new();
        };
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let store = self.app.read(cx).store();
        rows.get(range.clone())
            .unwrap_or_default()
            .iter()
            .zip(range)
            .map(|(info, ix)| {
                let summary = info
                    .session
                    .and_then(|session| store.sessions.get(&session));
                let chat = chat_name(info, summary);
                let meta = words::picker_meta(chat.as_deref(), now - info.at, info.files);
                picker_row(ix, info, meta, self, cx)
            })
            .collect()
    }
}

/// What the picker calls the chat of `info`: none for a backup.
fn chat_name(info: &CheckpointInfo, summary: Option<&SessionSummary>) -> Option<String> {
    info.session?;
    Some(
        summary
            .and_then(|summary| summary.name.clone())
            .unwrap_or_else(|| words::NO_CHAT.get().to_owned()),
    )
}

/// One picker row; a click opens its restore dialog in place of the
/// picker.
fn picker_row(
    ix: usize,
    info: &CheckpointInfo,
    meta: String,
    picker: &Picker,
    cx: &Context<'_, Picker>,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let selected = ix == picker.selected;
    let row = v_flex()
        .id(("checkpoint", ix))
        .w_full()
        .h(px(PICKER_ROW))
        .px_3()
        .rounded_md()
        .justify_center()
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected, |row| {
            row.hover(|style| style.bg(Fill::Hover.color(cx)))
        })
        .child(
            div()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(if info.session.is_none() {
                    SharedString::new_static(words::BACKUP.get())
                } else {
                    info.prompt.clone().into()
                }),
        )
        .child(div().truncate().text_small().text_color(muted).child(meta))
        .on_click(cx.listener(move |picker, _, window, cx| {
            picker.selected = ix;
            cx.notify();
            dialog::submit(window, cx);
        }));
    // The gap below every row but the last, inside its slot of the list.
    div()
        .h(px(PICKER_ROW + PICKER_GAP))
        .pb(px(PICKER_GAP))
        .child(row)
        .into_any_element()
}

impl Dialog for Restore {
    /// A restore that failed says so in the title, the reason below.
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(if self.failure.is_some() {
            words::RESTORE_FAILED.into()
        } else {
            words::restore_title(self.prompt.as_deref()).into()
        })
    }

    /// Returns the action label from the current view and work state in `cx`.
    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(if dialog::working(cx.entity_id()) {
            words::RESTORING.into()
        } else {
            words::RESTORE.into()
        })
    }

    /// Returns whether the loaded preview permits submission in `cx`.
    fn ready(&self, _: &Context<'_, Self>) -> bool {
        self.can_restore()
    }

    /// The Enter that picked the checkpoint mustn't also restore it.
    fn variant(&self, _: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Secondary
    }

    /// Submits the confirmed work through `cx`; returns its completion or refusal.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        self.restore(window, cx)
    }
}

impl Render for Restore {
    /// Draws the current view in the supplied window and `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let commits = match &self.preview {
            Load::Ready(preview) => preview.commits_since,
            Load::Loading | Load::Failed(_) => 0,
        };
        let body = match &self.preview {
            Load::Loading => skeleton(4, FILE_ROW, cx).into_any_element(),
            Load::Failed(text) => failed(text.clone(), cx)
                .child(retry(cx.listener(|this, _, _, cx| this.load(cx))))
                .into_any_element(),
            Load::Ready(preview) => files(preview, cx).into_any_element(),
        };
        v_flex()
            .gap_3()
            .child(body)
            .child(note(words::BACKUP_NOTE, cx))
            .when(commits > 0, |column| {
                column.child(note(words::commits_since(commits), cx))
            })
            .when(self.can_branch, |column| {
                column.child(
                    Checkbox::new("restore-branch")
                        .label(words::BRANCH.get())
                        .checked(self.branch)
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.set_branch(*checked, cx);
                        })),
                )
            })
            .when_some(self.failure.clone(), |column, text| {
                column.child(failed(text, cx))
            })
    }
}

/// The files a restore changes: how many, then each with what the restore
/// does to it.
fn files(preview: &CheckpointPreview, cx: &App) -> impl IntoElement + use<> {
    let count = preview.files.len();
    let rows: Vec<(SharedString, &'static str)> = preview
        .files
        .iter()
        .map(|file| (file.path.clone().into(), words::undo(undo(&file.status))))
        .collect();
    let (muted, mono) = (
        cx.theme().muted_foreground,
        cx.theme().mono_font_family.clone(),
    );
    v_flex()
        .gap_1()
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(words::files_change(count)),
        )
        .when(count > 0, |column| {
            column.child(
                well(count, FILE_ROWS, FILE_ROW, cx).child(
                    uniform_list("restore-files", count, move |range, _, _| {
                        rows.get(range)
                            .unwrap_or_default()
                            .iter()
                            .map(|(path, what)| {
                                h_flex()
                                    .w_full()
                                    .h(px(FILE_ROW))
                                    .px_3()
                                    .gap_3()
                                    .child(middle_cut(path, mono.clone()))
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_small()
                                            .text_color(muted)
                                            .child(*what),
                                    )
                            })
                            .collect()
                    })
                    .size_full(),
                ),
            )
        })
}

/// `path` cut in its middle when it runs out of room: the folders give way
/// and the file's name stays whole.
fn middle_cut(path: &SharedString, font: SharedString) -> gpui::Div {
    let (folders, name) = path
        .rfind('/')
        .and_then(|at| path.split_at_checked(at + 1))
        .unwrap_or(("", path.as_ref()));
    h_flex()
        .flex_1()
        .min_w_0()
        .font_family(font)
        .text_small()
        .when(!folders.is_empty(), |row| {
            row.child(div().min_w_0().truncate().child(folders.to_owned()))
        })
        .child(div().flex_none().child(name.to_owned()))
}
