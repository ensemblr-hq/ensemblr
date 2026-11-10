//! The open Workspace while it is busy or its worktree is gone
//! (`model::work_state`): a cover over the content panel while it is being
//! archived, restored, deleted or made, so nothing under it takes a click
//! until it settles (its commands wait in `command::busy`); a banner over
//! the centre, with Restore and Archive, while its worktree is missing.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use crate::command::{CommandId, handlers};
use crate::model::work_state::Busy;
use crate::state::app::AppState;
use crate::strings::work_state as words;

/// How much of the panel shows through the cover.
const COVER_DIM: f32 = 0.8;

/// The cover over the content panel while `busy` runs: a spinner, what
/// runs and what that means, on a card in its middle.
pub(super) fn cover(busy: Busy, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    div()
        .id("workspace-busy")
        .absolute()
        .inset_0()
        // Nothing under it takes the pointer, the wheel or a click.
        .occlude()
        .bg(cx.theme().background.opacity(COVER_DIM))
        .flex()
        .items_center()
        .justify_center()
        .child(
            h_flex()
                .max_w(px(420.))
                .items_start()
                .gap_3()
                .px_4()
                .py_3()
                .rounded_lg()
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .child(
                    div()
                        .flex_none()
                        .pt_0p5()
                        .child(ensemblr_ui::status_mark::spinner(14., muted)),
                )
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(words::doing(busy)),
                        )
                        .child(
                            div()
                                .text_small()
                                .text_color(muted)
                                .child(words::cover_line(busy)),
                        ),
                ),
        )
}

/// The banner over the centre while `workspace`'s worktree is gone:
/// Restore, the one action, in the neutral primary, and Archive as an
/// icon. It keeps the same room
/// above and below it, and the hairline under it is the chat tab strip's
/// top edge while it shows.
pub(super) fn missing(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &Window,
    cx: &App,
) -> impl IntoElement {
    let (restore, archive) = (app.clone(), app.clone());
    let body = h_flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(words::MISSING),
        )
        .child(crate::ui::review::parts::neutral_primary(
            Button::new("missing-restore")
                .dense()
                .flex_none()
                .label(crate::strings::commands::label(CommandId::RestoreWorkspace))
                .tip(words::RESTORE_TIP)
                .on_click(move |_, window, cx| {
                    handlers::run(CommandId::RestoreWorkspace, &restore, workspace, window, cx);
                }),
            true,
            cx,
        ))
        .child(
            Button::new("missing-archive")
                .ghost()
                .dense()
                .flex_none()
                .icon(Icon::default().path("icons/archive.svg"))
                .tip(words::ARCHIVE_TIP)
                .on_click(move |_, window, cx| {
                    handlers::run(CommandId::ArchiveWorkspace, &archive, workspace, window, cx);
                }),
        );
    crate::ui::review::parts::hairline_bottom(div().flex_none().px_3().py_2(), window, cx)
        .child(crate::ui::review::parts::failed_banner(body, cx))
}
