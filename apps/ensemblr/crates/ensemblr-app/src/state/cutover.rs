//! App-side orchestration for the reviewed Release cutover.

use ensemblr_client::{ClientError, CutoverFailure, CutoverResponse, Failure};
use ensemblr_core::product::Product;
#[cfg(any(test, feature = "ui-snapshots"))]
use gpui::Context;
use gpui::{App, Entity};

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

/// Opens the overlay and starts a fresh dry run, unless an apply runs:
/// then it shows that apply, whose answer a new scan would discard.
pub(crate) fn open(app: &Entity<AppState>, cx: &mut App) {
    let request = app.update(cx, |state, cx| {
        state.show(View::Cutover, cx);
        (state.cutover.stage() != CutoverStage::Applying).then(|| state.cutover.begin_scan())
    });
    let Some(request) = request else {
        return;
    };
    let asked = crate::state::ask::ask(
        app,
        |client| async move { client.cutover_dry_run().await },
        cx,
        {
            let app = app.clone();
            move |answer, cx| {
                app.update(cx, |state, cx| {
                    if state
                        .cutover
                        .finish_scan(request, answer.map_err(|error| problem(&error)))
                    {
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

/// Applies exactly the fingerprint on screen.
pub(crate) fn apply(app: &Entity<AppState>, cx: &mut App) {
    let Some((request, fingerprint)) = app.update(cx, |state, cx| {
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
        move |client| async move { client.apply_cutover(fingerprint).await },
        cx,
        {
            let app = app.clone();
            move |answer, cx| {
                let answer = answer.and_then(applied).map_err(|error| problem(&error));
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

fn applied(response: CutoverResponse) -> Result<AppliedCutover, ClientError> {
    let CutoverResponse::Applied {
        plan,
        adopted_projects,
        adopted_workspaces,
        adopted_sessions,
    } = response
    else {
        return Err(ClientError::Unexpected);
    };
    Ok(AppliedCutover {
        plan,
        projects: adopted_projects,
        workspaces: adopted_workspaces,
        sessions: adopted_sessions,
    })
}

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
