//! Sync's status in the sidebar footer (phase 16 §3), after the health
//! phrase: a mark and a short label that open a popover with the whole
//! sentence, the Workspaces on other Machines with Move here, Sync now and
//! the Account. Signed out it is one quiet button that opens the Account
//! sheet.

use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::rc::Rc;

use ensemblr_client::LeaseView;
use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    Action as _, Anchor, AnyElement, App, Entity, FontWeight, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use crate::command::sync::{SignInToSync, SyncNow};
use crate::model::status::Tone as MarkTone;
use crate::model::sync::{Tone, line, tone};
use crate::state::app::AppState;
use crate::strings::sync as words;
use crate::ui::status_mark::{color, status_mark};

/// The popover's width.
const POPOVER_WIDTH: f32 = 300.;

/// The most Workspaces from other Machines the popover lists.
const REMOTE_ROWS: usize = 6;

/// A Workspace another Machine has, as the popover lists it.
struct Remote {
    workspace: WorkspaceId,
    name: SharedString,
    line: SharedString,
    movable: bool,
}

/// The footer's sync status, for `app`, whose entity `handle` is.
pub(crate) fn footer(handle: &Entity<AppState>, app: &AppState, cx: &App) -> AnyElement {
    let sync = app.sync();
    if !sync.signed_in() {
        return Button::new("sync-sign-in")
            .ghost()
            .dense()
            .icon(Icon::new(gpui::assets::IconName::Cloud))
            .tip(words::status_detail(sync.status(), now(cx)))
            .on_click(|_, window, cx| window.dispatch_action(SignInToSync.boxed_clone(), cx))
            .into_any_element();
    }
    let status = sync.status();
    let detail: SharedString = words::status_detail(status, now(cx)).into();
    let remote: Rc<Vec<Remote>> = Rc::new(
        sync.remote()
            .into_iter()
            .take(REMOTE_ROWS)
            .map(|(view, record)| Remote {
                workspace: view.workspace,
                name: record.name.as_str().to_owned().into(),
                line: words::remote_line(
                    record.project_name.as_str(),
                    &line(&view.lease).unwrap_or_default(),
                )
                .into(),
                movable: matches!(view.lease, LeaseView::Elsewhere { .. } | LeaseView::Free),
            })
            .collect(),
    );
    // The mark alone: beside the health phrase and the two buttons, a 292
    // px footer has no room for a second phrase. Its tooltip and the
    // popover's first line say it.
    let trigger = Button::new("sync-status")
        .ghost()
        .dense()
        .tip(words::status_label(status))
        .probe("sync-status")
        .child(mark(tone(status), cx));
    let (handle, label) = (handle.clone(), words::status_label(status));
    Popover::new("sync-status-popover")
        .anchor(Anchor::BottomLeft)
        .trigger(trigger)
        .content(move |_, _, cx| panel((label, &detail), &remote, &handle, cx))
        .into_any_element()
}

/// Now, in milliseconds since the Unix epoch, by the clock views read
/// (frozen in snapshots).
fn now(cx: &App) -> i64 {
    i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX)
}

/// The status's mark: the finished dot when synced, the working mark while
/// a round runs, the idle ring signed out or offline, the failed triangle
/// for something to fix.
fn mark(tone: Tone, cx: &App) -> AnyElement {
    use ensemblr_core::activity::Mark;
    match tone {
        Tone::Fine => div()
            .flex_none()
            .size(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(6.))
                    .rounded_full()
                    .bg(color(MarkTone::Finished, cx)),
            )
            .into_any_element(),
        Tone::Busy => status_mark(Mark::Working, cx).into_any_element(),
        Tone::Quiet => status_mark(Mark::Idle, cx).into_any_element(),
        Tone::Problem => status_mark(
            Mark::Failed {
                failure: ensemblr_core::timeline::TurnFailure::Other,
            },
            cx,
        )
        .into_any_element(),
    }
}

/// The popover: the status's sentence, the Workspaces on other Machines,
/// then Sync now and the Account.
fn panel(
    (label, detail): (&'static str, &SharedString),
    remote: &[Remote],
    app: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let rows: Vec<AnyElement> = remote
        .iter()
        .map(|remote| {
            let (app, workspace) = (app.clone(), remote.workspace);
            h_flex()
                .w_full()
                .gap_2()
                .py_1()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(remote.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_small()
                                .text_color(muted)
                                .child(remote.line.clone()),
                        ),
                )
                .children(remote.movable.then(|| {
                    Button::new(SharedString::from(format!("sync-remote-{workspace}")))
                        .dense()
                        .outline()
                        .label(words::MOVE_HERE)
                        .on_click(move |_, window, cx| {
                            super::move_here(&app, workspace, false, window, cx);
                        })
                }))
                .into_any_element()
        })
        .collect();
    v_flex()
        .w(px(POPOVER_WIDTH))
        .gap_3()
        .p_1()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(div().text_body().text_color(muted).child(detail.clone())),
        )
        .children((!rows.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .child(words::ELSEWHERE_TITLE),
                )
                .children(rows)
        }))
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .child({
                    let app = app.clone();
                    Button::new("sync-account")
                        .ghost()
                        .dense()
                        .label(words::ACCOUNT)
                        .on_click(move |_, window, cx| super::open_account(&app, window, cx))
                })
                .child(
                    Button::new("sync-now")
                        .outline()
                        .dense()
                        .icon(Icon::new(gpui::assets::IconName::RefreshCw))
                        .label(words::SYNC_NOW)
                        .on_click(|_, window, cx| {
                            window.dispatch_action(SyncNow.boxed_clone(), cx);
                        }),
                ),
        )
        .into_any_element()
}
