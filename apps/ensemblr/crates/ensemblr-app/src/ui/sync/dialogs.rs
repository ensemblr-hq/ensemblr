//! Phase 16's smaller dialogs: the Workspace's Orphaned refs with the
//! command that shows each one's changes; the Projects other Machines
//! opened, to clone here or map to a clone the user has; and the sign-out
//! confirmation, which warns when it is the Account's last Machine and
//! offers to sign out anyway when changes haven't gone up.

use ensemblr_ui::tooltip::Tipped as _;
use std::collections::BTreeMap;

use ensemblr_client::{ClientError, Failure, OrphanedRef, SyncFailure};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_ui::settings_parts::{group, note};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, FontWeight, IntoElement,
    ParentElement as _, PathPromptOptions, Render, SharedString, Styled as _, Subscription, Window,
    div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};

use crate::state::app::AppState;
use crate::state::sync::{ask, said, toast};
use crate::strings::sync as words;

/// The dialogs' width.
const WIDTH: f32 = 560.;

/// The least room a dialog leaves at the window's sides.
const SIDES: f32 = 48.;

/// The Orphaned refs of one Workspace, as the overview has them.
pub(crate) struct OrphanedList {
    app: Entity<AppState>,
    workspace: WorkspaceId,
    _app: Subscription,
}

/// Opens `workspace`'s Orphaned refs.
pub(super) fn open_orphaned(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    show_orphaned(app, workspace, window, cx);
}

/// Opens them and answers the view, for the scenes.
pub(crate) fn show_orphaned(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<OrphanedList> {
    let list = cx.new(|cx| OrphanedList {
        _app: cx.observe(app, |_, _, cx| cx.notify()),
        app: app.clone(),
        workspace,
    });
    let shown = list.clone();
    let width = px(WIDTH).min(window.viewport_size().width - px(SIDES));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(words::ORPHANED_TITLE)
            .w(width)
            .p(px(20.))
            .child(shown.clone())
    });
    list
}

/// One Orphaned ref: where it came from, its name, and the command that
/// shows its changes with Copy.
fn orphan_row(orphan: &OrphanedRef, now: i64, index: usize, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let command = words::orphaned_command(&orphan.name);
    let copied = command.clone();
    v_flex()
        .px_3()
        .py_2()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(words::orphaned_from(
                    &words::machine_name(&orphan.machine),
                    &words::ago(orphan.at, now),
                )),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(SharedString::from(command)),
                )
                .child(
                    Button::new(SharedString::from(format!("sync-orphan-copy-{index}")))
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Copy))
                        .tip(words::COPY)
                        .on_click(move |_, window, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                            toast(window.window_handle(), words::COPIED.into(), false, cx);
                        }),
                ),
        )
        .into_any_element()
}

impl Render for OrphanedList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let orphaned: Vec<OrphanedRef> = self
            .app
            .read(cx)
            .sync()
            .workspace(self.workspace)
            .map(|view| view.orphaned.clone())
            .unwrap_or_default();
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let body = if orphaned.is_empty() {
            note(words::NO_ORPHANED, cx).text_sm().into_any_element()
        } else {
            group(
                orphaned
                    .iter()
                    .rev()
                    .enumerate()
                    .map(|(index, orphan)| orphan_row(orphan, now, index, cx))
                    .collect(),
                cx,
            )
            .into_any_element()
        };
        v_flex()
            .w_full()
            .gap_4()
            .child(note(words::ORPHANED_LINE, cx).text_sm())
            .child(body)
            .child(done_row())
    }
}

/// Done, at the right.
fn done_row() -> impl IntoElement {
    h_flex().w_full().pt_1().justify_end().child(
        Button::new("sync-dialog-done")
            .ghost()
            .small()
            .label(words::DONE)
            .on_click(|_, window, cx| window.close_dialog(cx)),
    )
}

/// The Projects other Machines opened, that this one hasn't.
pub(crate) struct ProjectsList {
    app: Entity<AppState>,
    _app: Subscription,
}

/// Opens the Projects from other Machines.
pub(super) fn open_projects(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let list = cx.new(|cx| ProjectsList {
        _app: cx.observe(app, |_, _, cx| cx.notify()),
        app: app.clone(),
    });
    let width = px(WIDTH).min(window.viewport_size().width - px(SIDES));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(words::MAP_TITLE)
            .w(width)
            .p(px(20.))
            .child(list.clone())
    });
}

impl ProjectsList {
    /// Each Project another Machine's Workspaces are in that has no clone
    /// here, by name.
    fn missing(&self, cx: &App) -> Vec<(ProjectId, String)> {
        let app = self.app.read(cx);
        let mut missing = BTreeMap::new();
        for (_, remote) in app.sync().remote() {
            if app.store().project(remote.project).is_none() {
                missing.insert(remote.project, remote.project_name.as_str().to_owned());
            }
        }
        let mut missing: Vec<_> = missing.into_iter().collect();
        missing.sort_by_key(|(_, name)| name.to_lowercase());
        missing
    }
}

/// Clones `project` from its remote into the root.
fn clone_here(app: &Entity<AppState>, project: ProjectId, window: &Window, cx: &mut App) {
    let handle = window.window_handle();
    ask(
        app,
        move |client| async move { client.clone_project_here(project).await },
        cx,
        move |outcome, cx| match outcome {
            Ok(_) => toast(handle, words::PROJECT_HERE.into(), false, cx),
            Err(error) => toast(handle, said(&error), true, cx),
        },
    );
}

/// Asks for a clone of `project` on this Machine, then maps it.
fn map_to_folder(app: &Entity<AppState>, project: ProjectId, window: &Window, cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    let (app, handle) = (app.clone(), window.window_handle());
    cx.spawn(async move |cx| {
        let picked = paths.await.ok().and_then(Result::ok).flatten();
        let Some(path) = picked.and_then(|paths| paths.into_iter().next()) else {
            return;
        };
        cx.update(|cx| {
            ask(
                &app,
                move |client| async move { client.map_project(project, path).await },
                cx,
                move |outcome, cx| match outcome {
                    Ok(_) => toast(handle, words::PROJECT_HERE.into(), false, cx),
                    Err(error) => toast(handle, said(&error), true, cx),
                },
            );
        });
    })
    .detach();
}

impl Render for ProjectsList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let missing = self.missing(cx);
        let body = if missing.is_empty() {
            note(words::NOTHING_TO_MAP, cx).text_sm().into_any_element()
        } else {
            group(
                missing
                    .into_iter()
                    .map(|(project, name)| {
                        let (clone_app, map_app) = (self.app.clone(), self.app.clone());
                        h_flex()
                            .px_3()
                            .py_2()
                            .gap_2()
                            .child(div().flex_1().min_w_0().truncate().text_sm().child(name))
                            .child(
                                Button::new(SharedString::from(format!("sync-map-{project}")))
                                    .ghost()
                                    .small()
                                    .label(words::MAP_TO_FOLDER)
                                    .on_click(move |_, window, cx| {
                                        map_to_folder(&map_app, project, window, cx);
                                    }),
                            )
                            .child(
                                Button::new(SharedString::from(format!("sync-clone-{project}")))
                                    .outline()
                                    .small()
                                    .label(words::CLONE_HERE)
                                    .on_click(move |_, window, cx| {
                                        clone_here(&clone_app, project, window, cx);
                                    }),
                            )
                            .into_any_element()
                    })
                    .collect(),
                cx,
            )
            .into_any_element()
        };
        v_flex()
            .w_full()
            .gap_4()
            .child(note(words::MAP_LINE, cx).text_sm())
            .child(body)
            .child(done_row())
    }
}

/// Asks before signing out, warning when this is the Account's last
/// Machine of either app; `anyway` signs out with changes unsent.
pub(crate) fn confirm_sign_out(
    app: &Entity<AppState>,
    anyway: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let last = app
        .read(cx)
        .sync()
        .overview
        .as_ref()
        .and_then(|overview| overview.account.as_ref())
        .is_some_and(|account| account.machines.len() <= 1);
    let app = app.clone();
    window.open_alert_dialog(cx, move |alert, _, _| {
        let app = app.clone();
        let mut line = words::SIGN_OUT_LINE.to_owned();
        if last {
            line = format!("{line} {}", words::LAST_MACHINE_LINE);
        }
        alert
            .width(px(420.))
            .title(words::SIGN_OUT_TITLE)
            .description(SharedString::from(line))
            .show_cancel(true)
            .cancel_text(words::CANCEL)
            .ok_text(if anyway {
                words::SIGN_OUT_ANYWAY
            } else {
                words::SIGN_OUT_CONFIRM
            })
            .when(last || anyway, |alert| {
                alert.ok_variant(ButtonVariant::Danger)
            })
            .on_ok(move |_, window, cx| {
                sign_out(&app, anyway, window, cx);
                true
            })
    });
}

/// Signs out; changes that haven't gone up ask again, to sign out anyway.
fn sign_out(app: &Entity<AppState>, anyway: bool, window: &Window, cx: &mut App) {
    let handle = window.window_handle();
    let again = app.clone();
    ask(
        app,
        move |client| async move { client.sign_out(anyway).await },
        cx,
        move |outcome, cx| match outcome {
            Ok(deleted) => {
                let said = if deleted {
                    words::ACCOUNT_DELETED
                } else {
                    words::SIGNED_OUT
                };
                toast(handle, said.into(), false, cx);
            }
            Err(ClientError::Daemon(Failure::Sync(SyncFailure::UnsentChanges { .. })))
                if !anyway =>
            {
                let _closed = handle.update(cx, |_, window, cx| {
                    confirm_sign_out(&again, true, window, cx);
                });
            }
            Err(error) => toast(handle, said(&error), true, cx),
        },
    );
}
