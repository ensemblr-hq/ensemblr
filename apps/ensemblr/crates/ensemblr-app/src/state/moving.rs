//! Moving a Workspace to another Environment (phase 19, part C4): the Moves
//! that run, the ones that wait for their target, and the requests that
//! start, cancel and finish them. The work runs on the I/O runtime, behind
//! `ensemblr_client::move_workspace`; the app only shows where it is.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use ensemblr_client::move_workspace::{self, FinishedArrival, MoveError, MoveStep, finish_pending};
use ensemblr_client::{Client, MoveState, WorkspaceSummary};
use ensemblr_core::{EnvironmentId, WorkspaceId};
use gpui::{AnyWindowHandle, Context, Task};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;

use super::app::AppState;
use super::toast;
use crate::model::environment::WsKey;
use crate::model::environment_picker::environment_name;
use crate::model::moving::{MoveProgress, Unfinished};
use crate::strings::moving as words;

/// A Move on the I/O runtime.
struct Running {
    progress: MoveProgress,
    /// Follows the runtime's answers; dropping it stops following.
    _follow: Task<()>,
    /// Stops the Move itself; a fixture has none.
    abort: Option<AbortHandle>,
}

/// Every Move the app drives or waits on, by the Workspace on its source.
#[derive(Default)]
pub(crate) struct Moves {
    running: BTreeMap<WsKey, Running>,
    unfinished: BTreeMap<WsKey, Unfinished>,
    /// The targets whose arrivals are being finished now.
    settling: BTreeSet<EnvironmentId>,
}

impl Moves {
    /// Where `key`'s Move is, while it runs.
    pub(crate) fn progress(&self, key: WsKey) -> Option<&MoveProgress> {
        self.running.get(&key).map(|running| &running.progress)
    }

    /// Whether a Move of `key` runs.
    pub(crate) fn runs(&self, key: WsKey) -> bool {
        self.running.contains_key(&key)
    }

    /// The Move of `key` that archived here and waits for its target.
    pub(crate) fn unfinished(&self, key: WsKey) -> Option<&Unfinished> {
        self.unfinished.get(&key)
    }

    /// The Workspaces whose Move runs.
    pub(crate) fn running_keys(&self) -> impl Iterator<Item = WsKey> + '_ {
        self.running.keys().copied()
    }

    /// Shows a Move at `step` without running one, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show(&mut self, key: WsKey, progress: MoveProgress) {
        self.running.insert(
            key,
            Running {
                progress,
                _follow: Task::ready(()),
                abort: None,
            },
        );
    }

    /// Shows a Move that waits for `machine`, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_unfinished(&mut self, key: WsKey, machine: &str) {
        self.unfinished.insert(
            key,
            Unfinished {
                mv: ensemblr_core::MoveId::from_uuid(uuid::Uuid::nil()),
                machine: machine.to_owned(),
            },
        );
    }
}

/// What the runtime tells the app about a Move.
enum Event {
    Step(MoveStep),
    Done(Box<Result<WorkspaceSummary, MoveError>>),
}

impl AppState {
    /// Every Move the app drives or waits on.
    pub(crate) const fn moves(&self) -> &Moves {
        &self.moves
    }

    pub(crate) const fn moves_mut(&mut self) -> &mut Moves {
        &mut self.moves
    }

    /// Where `workspace`'s Move is, while it runs.
    pub(crate) fn move_progress(&self, workspace: WorkspaceId) -> Option<&MoveProgress> {
        self.moves().progress(self.key(workspace))
    }

    /// The Move of `workspace` that waits for its target.
    pub(crate) fn move_unfinished(&self, workspace: WorkspaceId) -> Option<&Unfinished> {
        self.moves().unfinished(self.key(workspace))
    }

    /// Starts moving `workspace` to `to`. The dialog has checked it, so
    /// this only refuses what would make the Move meaningless.
    pub(crate) fn start_move(
        &mut self,
        workspace: WorkspaceId,
        to: EnvironmentId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        let key = self.key(workspace);
        if key.env == to || self.moves().runs(key) {
            return;
        }
        let (Some(from), Some(target), Some(io)) = (
            self.client_for(key.env).cloned(),
            self.client_for(to).cloned(),
            self.io.clone(),
        ) else {
            return;
        };
        let machine = environment_name(&self.environments, to);
        let begin = MoveProgress::begin(machine.clone());
        let name = self
            .store()
            .workspace(workspace)
            .map(|summary| summary.name.as_str().to_owned())
            .unwrap_or_default();
        let (sender, mut feed) = mpsc::unbounded_channel();
        let job = io.handle().spawn(async move {
            let steps = sender.clone();
            let done = move_workspace::move_workspace(&from, workspace, &target, to, move |step| {
                let _gone = steps.send(Event::Step(step));
            })
            .await;
            let _gone = sender.send(Event::Done(Box::new(done)));
        });
        let follow = cx.spawn(async move |this, cx| {
            while let Some(event) = feed.recv().await {
                let ended = this
                    .update(cx, |app, cx| {
                        app.moved(key, to, (&name, &machine), event, window, cx)
                    })
                    .unwrap_or(true);
                if ended {
                    return;
                }
            }
        });
        self.moves_mut().running.insert(
            key,
            Running {
                progress: begin,
                _follow: follow,
                abort: Some(job.abort_handle()),
            },
        );
        cx.notify();
    }

    /// One word from the runtime: a step, or the end. Whether it was the
    /// end.
    fn moved(
        &mut self,
        key: WsKey,
        to: EnvironmentId,
        (name, machine): (&str, &str),
        event: Event,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let done = match event {
            Event::Step(step) => {
                if let Some(running) = self.moves_mut().running.get_mut(&key) {
                    running.progress.step = step;
                    cx.notify();
                }
                return false;
            }
            Event::Done(done) => *done,
        };
        self.moves_mut().running.remove(&key);
        match done {
            Ok(summary) => {
                tell(
                    window,
                    |window, cx| {
                        toast::info(window, words::moved(name, machine), cx);
                    },
                    cx,
                );
                Self::follow_moved(summary.id, to, cx);
            }
            Err(MoveError::Unfinished { mv, machine }) => {
                self.moves_mut()
                    .unfinished
                    .insert(key, Unfinished { mv, machine });
            }
            Err(MoveError::Refused(failure)) => {
                let text = words::refused(&failure, name, machine);
                tell(window, |window, cx| toast::error(window, text, cx), cx);
            }
            Err(MoveError::Client(error)) => {
                tell(
                    window,
                    |window, cx| toast::push(window, toast::refusal(&error), cx),
                    cx,
                );
            }
            Err(other) => {
                let text = other.to_string();
                tell(window, |window, cx| toast::error(window, text, cx), cx);
            }
        }
        cx.notify();
        true
    }

    /// Selects `workspace` once its new Environment has told the app of it:
    /// the Move came through and the user follows it.
    fn follow_moved(workspace: WorkspaceId, to: EnvironmentId, cx: &mut Context<'_, Self>) {
        cx.spawn(async move |this, cx| {
            for _ in 0..40 {
                let here = this
                    .update(cx, |app, cx| {
                        let there = app.key(workspace).env == to;
                        if there {
                            app.select(workspace, cx);
                        }
                        there
                    })
                    .unwrap_or(true);
                if here {
                    return;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
            }
        })
        .detach();
    }

    /// Stops the Move of `workspace` while it can still be stopped, and
    /// puts both ends back as they were.
    pub(crate) fn cancel_move(
        &mut self,
        workspace: WorkspaceId,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        let key = self.key(workspace);
        let cancellable = self
            .moves()
            .progress(key)
            .is_some_and(MoveProgress::can_cancel);
        if !cancellable {
            return;
        }
        let Some(running) = self.moves_mut().running.remove(&key) else {
            return;
        };
        if let Some(abort) = &running.abort {
            abort.abort();
        }
        let name = self
            .store()
            .workspace(workspace)
            .map(|summary| summary.name.as_str().to_owned())
            .unwrap_or_default();
        let target = running.progress.machine.clone();
        let to = self
            .environments
            .all()
            .find(|(_, conn)| conn.name.as_deref() == Some(target.as_str()))
            .and_then(|(_, conn)| conn.id);
        if let (Some(from), Some(to), Some(io)) = (
            self.client_for(key.env).cloned(),
            to.and_then(|to| self.client_for(to).cloned()),
            self.io.clone(),
        ) {
            io.handle().spawn(undo(from, to, workspace));
        }
        tell(
            window,
            |window, cx| toast::info(window, words::cancelled(&name), cx),
            cx,
        );
        cx.notify();
    }

    /// Asks every Ready Environment for the arrivals it holds from another
    /// Ready one and finishes or discards each, with a toast for each that
    /// goes live: what a connection that makes two Environments Ready does.
    pub(crate) fn finish_pending_moves(&mut self, cx: &mut Context<'_, Self>) {
        let ready: Vec<EnvironmentId> = self.environments.stores().map(|(env, _)| env).collect();
        if ready.len() < 2 {
            return;
        }
        let Some(io) = self.io.clone() else {
            return;
        };
        let window = cx.windows().first().copied();
        for target in ready {
            if self.moves().settling.contains(&target) {
                continue;
            }
            let Some(client) = self.client_for(target).cloned() else {
                continue;
            };
            let sources: Vec<(EnvironmentId, Client)> = self
                .environments
                .stores()
                .filter(|(env, _)| *env != target)
                .filter_map(|(env, _)| Some((env, self.client_for(env)?.clone())))
                .collect();
            self.moves_mut().settling.insert(target);
            let mut feed = io.forward(move |sender| settle(client, sources, sender));
            cx.spawn(async move |this, cx| {
                while let Some(done) = feed.recv().await {
                    let _gone = this.update(cx, |app, cx| {
                        app.settled(target, done, window, cx);
                    });
                }
                let _gone = this.update(cx, |app, _| {
                    app.moves_mut().settling.remove(&target);
                });
            })
            .detach();
        }
    }

    /// One arrival of `target` that was finished or discarded.
    fn settled(
        &mut self,
        target: EnvironmentId,
        done: FinishedArrival,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        match done {
            FinishedArrival::Committed(summary) => {
                let machine = environment_name(&self.environments, target);
                let text = words::finished(summary.name.as_str(), &machine);
                tell(window, |window, cx| toast::info(window, text, cx), cx);
                self.moves_mut()
                    .unfinished
                    .retain(|key, _| key.id != summary.id);
            }
            FinishedArrival::Discarded(mv) => {
                self.moves_mut()
                    .unfinished
                    .retain(|_, waiting| waiting.mv != mv);
            }
        }
        cx.notify();
    }

    /// Asks `workspace`'s waiting Move to finish again. Its marker stays
    /// until settlement commits or discards it: a source still archiving
    /// answers `Prepared`, and the user can ask again.
    pub(crate) fn retry_move(&mut self, workspace: WorkspaceId, cx: &mut Context<'_, Self>) {
        let key = self.key(workspace);
        if self.moves().unfinished.contains_key(&key) {
            self.finish_pending_moves(cx);
        }
    }
}

/// Runs `show` in `window`, when there is one.
fn tell<T: 'static>(
    window: Option<AnyWindowHandle>,
    show: impl FnOnce(AnyWindowHandle, &mut gpui::App),
    cx: &mut Context<'_, T>,
) {
    if let Some(window) = window {
        show(window, cx);
    }
}

/// What the runtime does to finish `client`'s arrivals from `sources`.
async fn settle(
    client: Client,
    sources: Vec<(EnvironmentId, Client)>,
    sender: mpsc::UnboundedSender<FinishedArrival>,
) {
    for (from_env, from) in sources {
        match finish_pending(&from, from_env, &client).await {
            Ok(done) => {
                for arrival in done {
                    let _gone = sender.send(arrival);
                }
            }
            Err(error) => tracing::warn!(%error, "couldn't finish a Move that waited"),
        }
    }
}

/// Puts both ends back after the user cancelled: the arrival the target
/// holds for `workspace` is discarded and its source lifts the hold, unless
/// the source finished in the meantime, which the next connection settles.
async fn undo(from: Client, to: Client, workspace: WorkspaceId) {
    let Ok(arrivals) = to.move_pending().await else {
        return;
    };
    for arrival in arrivals
        .into_iter()
        .filter(|arrival| arrival.manifest.workspace == workspace)
    {
        let mv = arrival.manifest.mv;
        if matches!(from.move_status(mv).await, Ok(MoveState::Finished)) {
            continue;
        }
        let _gone = to.move_discard(mv).await;
        let _gone = from.move_abandon(mv).await;
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::move_workspace::FinishedArrival;
    use ensemblr_core::MoveId;
    use gpui::{AppContext as _, TestAppContext};

    use super::AppState;
    use crate::model::moving::Unfinished;
    use crate::model::workspaces::testing::workspace_id;

    #[gpui::test]
    fn a_retry_keeps_the_marker_until_settlement_discards_its_move(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let mv = MoveId::from_uuid(uuid::Uuid::from_u128(7));
        let other = MoveId::from_uuid(uuid::Uuid::from_u128(8));
        app.update(cx, |app, cx| {
            let key = app.key(workspace_id(1));
            let machine = "Studio server".to_owned();
            app.moves_mut()
                .unfinished
                .insert(key, Unfinished { mv, machine });

            app.retry_move(workspace_id(1), cx);
            assert!(app.move_unfinished(workspace_id(1)).is_some());

            app.settled(key.env, FinishedArrival::Discarded(other), None, cx);
            assert!(app.move_unfinished(workspace_id(1)).is_some());

            app.settled(key.env, FinishedArrival::Discarded(mv), None, cx);
            assert!(app.move_unfinished(workspace_id(1)).is_none());
        });
    }
}
