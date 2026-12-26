//! "Move to…" (phase 19, part C4): the dialog that asks where a Workspace
//! goes and says what the Move will do, the progress it shows on a row or
//! card, and the lines History keeps for a copy that moved away. The Move
//! itself runs in `state::moving`.

use std::rc::Rc;

use ensemblr_client::{ClientError, Failure, HarnessInfo, MoveCheck};
use ensemblr_core::{EnvironmentId, SessionId, WorkspaceId};
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div,
};
use gpui_component::{ActiveTheme as _, v_flex};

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
    let title = words::title(&name).into();
    let view =
        cx.new(|cx| MoveView::new(app.clone(), workspace, title, (from, targets), sessions, cx));
    dialog::open(Size::Medium, &view, window, cx);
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
    title: SharedString,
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
        title: SharedString,
        (from, targets): (EnvironmentId, Vec<Choice>),
        sessions: Vec<(SessionId, String)>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let first = targets.iter().find(|choice| choice.ready).map(|c| c.id);
        let mut view = Self {
            app,
            workspace,
            title,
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
                    Some(Err(error)) => Stage::Failed(this.refused(&error, cx)),
                    None => Stage::Failed(words::CHECK_FAILED.to_string()),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// What a failed check says: a Move refusal names the Workspace and the
    /// computer, which the dialog knows. `error` is the failure and `cx` reads
    /// the Workspace's name. Returns the sentence.
    fn refused(&self, error: &ClientError, cx: &App) -> String {
        let ClientError::Daemon(Failure::Move(failure)) = error else {
            return crate::strings::failures::of(error);
        };
        let workspace = self.app.read(cx).store().workspace(self.workspace);
        crate::strings::moving::refused(
            failure,
            workspace.map_or("", |workspace| workspace.name.as_str()),
            self.machine(),
        )
    }

    /// The chosen computer's name, or what to call it before it is known.
    fn machine(&self) -> &str {
        self.target()
            .map_or(crate::strings::moving::THE_TARGET.get(), |t| {
                t.name.as_str()
            })
    }

    fn said(&self, check: &MoveCheck, harnesses: &[HarnessInfo]) -> Stage {
        Stage::Checked(verdict(check, harnesses, self.machine(), &self.sessions))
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
}

impl Render for MoveView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let pick: list::OnPick = Rc::new(move |id, cx| {
            let _gone = this.update(cx, |this, cx| this.choose(id, cx));
        });
        let machine = self.target().map(|target| target.name.clone());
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
    }
}

impl Dialog for MoveView {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.title.clone())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        let machine = self.target().map(|target| target.name.as_str());
        let label = match (machine, self.can_move()) {
            (Some(machine), true) => words::confirm(machine),
            _ => words::CONFIRM_PLAIN.to_string(),
        };
        Some(label.into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.selected.is_some() && self.can_move()
    }

    /// Hands the Move to its progress on the row and closes.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let Some(target) = self.selected else {
            return Task::ready(Ok(false));
        };
        let (app, workspace) = (self.app.clone(), self.workspace);
        let handle = window.window_handle();
        cx.defer(move |cx| {
            app.update(cx, |app, cx| {
                app.start_move(workspace, target, Some(handle), cx);
            });
        });
        Task::ready(Ok(true))
    }
}

#[cfg(test)]
mod tests;
