//! What History says about a copy a Move left behind: where it went, or
//! that the Move waits for its target, with Retry; and the question Restore
//! asks of such a copy. History's rows have a fixed height, so both go on
//! the line that names the Project and branch, after them.

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::WorkspaceId;
use ensemblr_ui::dialog::{self, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::theme::hues;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    App, Div, ElementId, Entity, InteractiveElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Icon, IconName, Sizable as _, h_flex};

use crate::state::app::AppState;
use crate::strings::moving as words;

/// The piece after an archived Workspace's branch in History when a Move
/// left it: "Move waiting" with Retry (its tip says for whom), else "Moved
/// to Studio", whole in its tip when the row cuts it short.
pub(crate) fn history_line(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    cx: &App,
) -> Option<Div> {
    let state = app.read(cx);
    if let Some(waiting) = state.move_unfinished(workspace) {
        let retry = app.clone();
        let ink = hues(cx).attention_text;
        return Some(
            h_flex()
                .min_w_0()
                .gap_1()
                .items_center()
                .text_color(ink)
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .flex_none()
                        .text_color(ink),
                )
                .child(
                    div()
                        .id(ElementId::from(SharedString::from(format!(
                            "move-waiting-{workspace}"
                        ))))
                        .flex_none()
                        .tip(words::waiting(&waiting.machine))
                        .child(words::WAITING_SHORT),
                )
                .child(
                    Button::new(ElementId::from(SharedString::from(format!(
                        "move-retry-{workspace}"
                    ))))
                    .dense()
                    .ghost()
                    // History's rows have a fixed height: the 28 px target
                    // overhangs the line, not the row.
                    .my(px(-6.))
                    .label(words::RETRY)
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        retry.update(cx, |app, cx| app.retry_move(workspace, cx));
                    }),
                ),
        );
    }
    let moved = state.store().workspace(workspace)?.moved_to.as_ref()?;
    Some(
        h_flex()
            .min_w_0()
            .gap_1()
            .items_center()
            .child(Icon::new(IconName::ArrowRight).small().flex_none())
            .child(
                div()
                    .id(ElementId::from(SharedString::from(format!(
                        "moved-to-{workspace}"
                    ))))
                    .min_w_0()
                    .truncate()
                    .tip(words::moved_to(&moved.machine))
                    .child(words::moved_to(&moved.machine)),
            ),
    )
}

/// Asks before restoring a copy whose Workspace lives elsewhere now, and
/// restores it when the user confirms. Whether it asked: `false` for a copy
/// no Move left.
pub(crate) fn restore_ask(
    app: &Entity<AppState>,
    summary: &WorkspaceSummary,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(moved) = summary.moved_to.as_ref() else {
        return false;
    };
    let title = words::restore_ask(summary.name.as_str(), &moved.machine);
    let (app, id) = (app.clone(), summary.id);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let app = app.clone();
        alert
            .confirm()
            .title(title.clone())
            .ok_text(words::RESTORE_ANYWAY)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| app.restore(id, handle, cx).detach());
                true
            })
    });
    true
}
