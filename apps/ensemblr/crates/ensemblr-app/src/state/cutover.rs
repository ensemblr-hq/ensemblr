//! App-side orchestration for the reviewed Release cutover.

use std::path::PathBuf;

use ensemblr_client::{ClientError, CutoverFailure, CutoverResponse, Failure};
use ensemblr_core::product::Product;
#[cfg(any(test, feature = "ui-snapshots"))]
use gpui::Context;
use gpui::{App, Entity, PathPromptOptions};

use crate::model::cutover::{AppliedCutover, CutoverModel, CutoverProblem, CutoverStage};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::strings::failures;

impl AppState {
    /// The review the cutover overlay renders.
    pub(crate) const fn cutover(&self) -> &CutoverModel {
        &self.cutover
    }

    /// A deterministic review for view tests and snapshot scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_cutover_fixture(&mut self, model: CutoverModel, cx: &mut Context<'_, Self>) {
        self.cutover = model;
        self.show(View::Cutover, cx);
    }
}

/// Confirms a source folder for `app`, or shows the apply already in progress.
pub(crate) fn open(app: &Entity<AppState>, cx: &mut App) {
    if app.read(cx).cutover.stage() == CutoverStage::Applying {
        app.update(cx, |state, cx| state.show(View::Cutover, cx));
        return;
    }
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some(crate::strings::settings_rows::ROOT_PICK.into()),
    });
    let app = app.downgrade();
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        if let Some((app, root)) = app.upgrade().zip(paths.into_iter().next()) {
            cx.update(|cx| review(&app, root, cx));
        }
    })
    .detach();
}

/// Opens `app`'s overlay and scans the explicitly selected `root`.
fn review(app: &Entity<AppState>, root: PathBuf, cx: &mut App) {
    let request = app.update(cx, |state, cx| {
        state.show(View::Cutover, cx);
        (state.cutover.stage() != CutoverStage::Applying)
            .then(|| state.cutover.begin_scan(root.clone()))
    });
    let Some(request) = request else {
        return;
    };
    let asked = crate::state::ask::ask(
        app,
        move |client| async move { client.review_cutover(Some(root)).await },
        cx,
        {
            let app = app.clone();
            move |answer, cx| {
                let answer = answer
                    .map_err(|error| problem(&error))
                    .and_then(|response| match response {
                        CutoverResponse::Plan { plan } => Ok(plan),
                        CutoverResponse::ChooseRoot { .. } => Err(choose_root()),
                        _ => Err(problem(&ClientError::Unexpected)),
                    });
                app.update(cx, |state, cx| {
                    if state.cutover.finish_scan(request, answer) {
                        cx.notify();
                    }
                });
            }
        },
    );
    if !asked {
        app.update(cx, |state, cx| {
            state.cutover.finish_scan(
                request,
                Err(CutoverProblem::Message(
                    crate::strings::tr("commands-reason-disconnected").to_owned(),
                )),
            );
            cx.notify();
        });
    }
}

/// Applies the fingerprint on screen for the source folder confirmed in `app`.
pub(crate) fn apply(app: &Entity<AppState>, cx: &mut App) {
    let Some((request, root, fingerprint)) = app.update(cx, |state, cx| {
        if !state
            .cutover
            .can_apply(Product::built(), state.connection() == Connection::Ready)
        {
            return None;
        }
        let applying = state.cutover.begin_apply();
        if applying.is_some() {
            cx.notify();
        }
        applying
    }) else {
        return;
    };
    let asked = crate::state::ask::ask(
        app,
        move |client| async move { client.apply_cutover_review(root, fingerprint).await },
        cx,
        {
            let app = app.clone();
            move |answer, cx| {
                let answer = answer.map_err(|error| problem(&error)).and_then(applied);
                app.update(cx, |state, cx| {
                    if state.cutover.finish_apply(request, answer) {
                        cx.notify();
                    }
                });
            }
        },
    );
    if !asked {
        app.update(cx, |state, cx| {
            state.cutover.finish_apply(
                request,
                Err(CutoverProblem::Message(
                    crate::strings::tr("commands-reason-disconnected").to_owned(),
                )),
            );
            cx.notify();
        });
    }
}

/// Converts an apply `response` into the plan and totals shown by the overlay.
fn applied(response: CutoverResponse) -> Result<AppliedCutover, CutoverProblem> {
    let CutoverResponse::Applied {
        plan,
        adopted_projects,
        adopted_workspaces,
        adopted_sessions,
    } = response
    else {
        return Err(match response {
            CutoverResponse::ChooseRoot { .. } => choose_root(),
            _ => problem(&ClientError::Unexpected),
        });
    };
    Ok(AppliedCutover {
        plan,
        projects: adopted_projects,
        workspaces: adopted_workspaces,
        sessions: adopted_sessions,
    })
}

/// Prompts for another root if the folder disappeared before review or apply.
fn choose_root() -> CutoverProblem {
    CutoverProblem::Message(crate::strings::tr("settings-rows-root-pick").to_owned())
}

/// Maps a client `error` to an overlay problem, keeping Ensemblr 0.2 running distinct.
fn problem(error: &ClientError) -> CutoverProblem {
    if matches!(
        error,
        ClientError::Daemon(Failure::Cutover(CutoverFailure::LegacyRunning))
    ) {
        CutoverProblem::LegacyRunning
    } else {
        CutoverProblem::Message(failures::of(error))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, CutoverFailure, Failure};

    use super::problem;
    use crate::model::cutover::CutoverProblem;

    #[test]
    fn the_running_legacy_app_is_a_distinct_blocker() {
        assert_eq!(
            problem(&ClientError::Daemon(Failure::Cutover(
                CutoverFailure::LegacyRunning,
            ))),
            CutoverProblem::LegacyRunning
        );
        assert!(matches!(
            problem(&ClientError::Disconnected),
            CutoverProblem::Message(message) if message.contains("daemon")
        ));
    }
}
