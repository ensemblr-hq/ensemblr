//! Folds scan and Apply replies into the current review.

use ensemblr_client::settings::SettingsFailure;
use ensemblr_client::{ClientError, CutoverFailure, CutoverResponse, Failure};
use gpui::{App, Entity};

use super::{apply_problem, problem, request_root};
use crate::model::cutover::{AppliedCutover, CutoverModel, CutoverStage};
use crate::state::app::AppState;
use crate::strings::{cutover as words, failures};

/// Folds a scan or apply `answer` into the review still owned by `request`.
pub(super) fn finish(
    app: &Entity<AppState>,
    request: u64,
    answer: Result<CutoverResponse, ClientError>,
    cx: &mut App,
) {
    if matches!(
        answer,
        Err(ClientError::Daemon(Failure::Settings(
            SettingsFailure::RootFromEnvironment
        )))
    ) {
        reload_environment_root(app, request, cx);
        return;
    }
    app.update(cx, |state, cx| {
        let model = &mut state.cutover;
        if !model.current(request) {
            return;
        }
        match answer {
            Ok(CutoverResponse::ChooseRoot { suggested_root }) => {
                let fixed = model.root().is_some_and(|(_, fixed)| fixed);
                model.choose_root(
                    suggested_root,
                    fixed,
                    Some(words::ROOT_MISSING.get().to_owned()),
                );
            }
            Err(ClientError::Daemon(Failure::Cutover(CutoverFailure::RootChanged))) => {
                reconfirm(model, words::ROOT_CHANGED.get().to_owned());
            }
            Err(
                error @ ClientError::Daemon(
                    Failure::Cutover(CutoverFailure::UnsafeSource { .. })
                    | Failure::Settings(SettingsFailure::RootRefused { .. }),
                ),
            ) => {
                let fixed = model.root().is_some_and(|(_, fixed)| fixed);
                let failure = if fixed {
                    words::FIXED_ROOT_RECOVERY.get().to_owned()
                } else {
                    failures::of(&error)
                };
                reconfirm(model, failure);
            }
            answer => finish_plan(model, request, answer),
        }
        cx.notify();
    });
}

/// Loads the local daemon's current root after it rejected the folder in `request`.
fn reload_environment_root(app: &Entity<AppState>, request: u64, cx: &mut App) {
    let Some(request) = app.update(cx, |state, cx| {
        if !state.cutover.current(request) {
            return None;
        }
        state.cutover.reset();
        cx.notify();
        Some(state.cutover.request())
    }) else {
        return;
    };
    request_root(app, request, true, cx);
}

/// Returns the review to root confirmation, retaining any partial Apply warning.
fn reconfirm(model: &mut CutoverModel, failure: String) {
    if let Some((root, fixed)) = model.root() {
        let applying = model.stage() == CutoverStage::Applying;
        model.choose_root(root.to_owned(), fixed, Some(failure));
        if applying {
            model.mark_interrupted();
        }
    }
}

/// Records the returned plan, adoption totals or refusal for `request`.
fn finish_plan(
    model: &mut CutoverModel,
    request: u64,
    answer: Result<CutoverResponse, ClientError>,
) {
    let applying = model.stage() == CutoverStage::Applying;
    match answer {
        Ok(CutoverResponse::Plan { plan }) if !applying => {
            model.finish_scan(request, Ok(plan));
        }
        Ok(CutoverResponse::Applied {
            plan,
            adopted_projects,
            adopted_workspaces,
            adopted_sessions,
        }) if applying => {
            model.finish_apply(
                request,
                Ok(AppliedCutover {
                    plan,
                    projects: adopted_projects,
                    workspaces: adopted_workspaces,
                    sessions: adopted_sessions,
                }),
            );
        }
        result => {
            let error = result.err().unwrap_or(ClientError::Unexpected);
            if applying {
                model.finish_apply(request, Err(apply_problem(&error)));
            } else {
                model.finish_scan(request, Err(problem(&error)));
            }
        }
    }
}
