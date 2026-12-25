//! "Move to…" (phase 19, part C4): the dialog that asks where a Workspace
//! goes and says what the Move will do, the progress it shows on a row or
//! card, and the lines History keeps for a copy that moved away. The Move
//! itself runs in `state::moving`.

use std::rc::Rc;

use ensemblr_client::{ClientError, HarnessInfo, MoveCheck};
use ensemblr_core::{EnvironmentId, SessionId, WorkspaceId};
use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};

use crate::model::moving::{Verdict, verdict};
use crate::state::app::AppState;
use crate::state::environments::list::Choice;
use crate::strings::moving as words;

pub(crate) mod banner;
mod lines;
mod list;
pub(crate) mod progress;

/// Opens the dialog for `workspace`. `None` while there is nowhere to move
/// it to.
pub(crate) fn open(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<MoveView>> {
    let state = app.read(cx);
    let name = state.store().workspace(workspace)?.name.as_str().to_owned();
    let from = state.key(workspace).env;
    let targets: Vec<Choice> = state
        .environment_choices()
        .into_iter()
        .filter(|choice| choice.id != from)
        .collect();
    if !targets.iter().any(|choice| choice.ready) {
        return None;
    }
    let sessions = state
        .store()
        .sessions_of(workspace)
        .map(|session| (session.id, session.name.clone().unwrap_or_default()))
        .filter(|(_, name)| !name.is_empty())
        .collect();
    let view = cx.new(|cx| MoveView::new(app.clone(), workspace, from, targets, sessions, cx));
    let shown = view.clone();
    let title = words::title(&name);
    dialog::open(Kind::Form, Size::Medium, window, cx, move |dialog, _, _| {
        let enter = shown.clone();
        let dialog = dialog.child(shown.clone()).on_ok(move |_, window, cx| {
            enter.update(cx, |view, cx| view.confirm(window, cx));
            false
        });
        (title.clone().into(), dialog)
    });
    Some(view)
}

/// What the dialog knows about the target it has asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The source and the target are being asked.
    Checking,
    /// They answered.
    Checked(Verdict),
    /// One of them couldn't.
    Failed(String),
}

/// What the dialog holds.
pub(crate) struct MoveView {
    app: Entity<AppState>,
    workspace: WorkspaceId,
    from: EnvironmentId,
    targets: Vec<Choice>,
    selected: Option<EnvironmentId>,
    stage: Stage,
    sessions: Vec<(SessionId, String)>,
    /// Which request the stage answers: an older answer is dropped.
    asked: u32,
}

impl MoveView {
    fn new(
        app: Entity<AppState>,
        workspace: WorkspaceId,
        from: EnvironmentId,
        targets: Vec<Choice>,
        sessions: Vec<(SessionId, String)>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let first = targets.iter().find(|choice| choice.ready).map(|c| c.id);
        let mut view = Self {
            app,
            workspace,
            from,
            targets,
            selected: None,
            stage: Stage::Checking,
            sessions,
            asked: 0,
        };
        if let Some(first) = first {
            view.choose(first, cx);
        }
        view
    }

    fn target(&self) -> Option<&Choice> {
        self.targets
            .iter()
            .find(|choice| Some(choice.id) == self.selected)
    }

    /// Picks `target` and asks the source and the target about the Move.
    fn choose(&mut self, target: EnvironmentId, cx: &mut Context<'_, Self>) {
        self.selected = Some(target);
        self.stage = Stage::Checking;
        self.asked += 1;
        let asked = self.asked;
        let (from, to, ssh) = {
            let app = self.app.read(cx);
            (
                app.client_for(self.from).cloned(),
                app.client_for(target).cloned(),
                app.ssh_places(),
            )
        };
        let (Some(from), Some(to), Some(ssh)) = (from, to, ssh) else {
            self.stage = Stage::Failed(words::CHECK_FAILED.to_string());
            cx.notify();
            return;
        };
        let workspace = self.workspace;
        let running = ssh.io.run(async move {
            let check = from.move_check(workspace).await?;
            let harnesses = to.list_harnesses().await?;
            Ok::<_, ClientError>((check, harnesses))
        });
        cx.spawn(async move |this, cx| {
            let answer = running.await;
            let _gone = this.update(cx, |this, cx| {
                if this.asked != asked {
                    return;
                }
                this.stage = match answer {
                    Some(Ok((check, harnesses))) => this.said(&check, &harnesses),
                    Some(Err(error)) => Stage::Failed(crate::strings::failures::of(&error)),
                    None => Stage::Failed(words::CHECK_FAILED.to_string()),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn said(&self, check: &MoveCheck, harnesses: &[HarnessInfo]) -> Stage {
        let machine = self
            .target()
            .map_or(crate::strings::moving::THE_TARGET.get(), |t| {
                t.name.as_str()
            });
        Stage::Checked(verdict(check, harnesses, machine, &self.sessions))
    }

    /// Shows `check` and `harnesses` as the answers, without asking: for
    /// fixtures and tests.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn answered(
        &mut self,
        check: &MoveCheck,
        harnesses: &[HarnessInfo],
        cx: &mut Context<'_, Self>,
    ) {
        self.asked += 1;
        self.stage = self.said(check, harnesses);
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn stage(&self) -> &Stage {
        &self.stage
    }

    fn can_move(&self) -> bool {
        matches!(&self.stage, Stage::Checked(said) if said.can_move())
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Some(target), true) = (self.selected, self.can_move()) else {
            return;
        };
        let (app, workspace) = (self.app.clone(), self.workspace);
        let handle = window.window_handle();
        window.close_dialog(cx);
        cx.defer(move |cx| {
            app.update(cx, |app, cx| {
                app.start_move(workspace, target, Some(handle), cx);
            });
        });
    }
}

impl Render for MoveView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let pick: list::OnPick = Rc::new(move |id, cx| {
            let _gone = this.update(cx, |this, cx| this.choose(id, cx));
        });
        let machine = self.target().map(|target| target.name.clone());
        let label = match (&machine, self.can_move()) {
            (Some(machine), true) => words::confirm(machine),
            _ => words::CONFIRM_PLAIN.to_string(),
        };
        v_flex()
            .debug_selector(|| "move-to-dialog".to_owned())
            .gap_4()
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::BODY),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::MOVE_TARGET),
                    )
                    .child(list::list(&self.targets, self.selected, &pick, cx)),
            )
            .child(lines::lines(
                &self.stage,
                machine.as_deref().unwrap_or_default(),
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("move-to-cancel")
                            .dense()
                            .outline()
                            .label(words::CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("move-to-ok")
                            .dense()
                            .primary()
                            .label(label)
                            .disabled(!self.can_move())
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
                    )
                    .children(dialog::footer_mark()),
            )
    }
}

#[cfg(test)]
mod tests;
