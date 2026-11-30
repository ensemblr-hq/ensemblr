//! App-side orchestration for the reviewed Release cutover.

use ensemblr_client::settings::SettingsFailure;
use ensemblr_client::{ClientError, CutoverFailure, CutoverResponse, Failure};
use ensemblr_core::product::Product;
use ensemblr_core::root::RootSource;
use gpui::{AnyWindowHandle, App, Entity, PathPromptOptions};

use crate::model::cutover::{AppliedCutover, CutoverModel, CutoverProblem, CutoverStage};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::ask::ask_with;
use crate::strings::{cutover as words, failures};

/// The real build's cutover policy, or Release for fake-daemon tests.
pub(crate) fn product() -> Product {
    #[cfg(test)]
    {
        preview_product()
    }
    #[cfg(not(test))]
    {
        Product::built()
    }
}

/// The release policy used for fixture rendering and fake-daemon tests.
#[cfg(any(test, feature = "ui-snapshots"))]
const fn preview_product() -> Product {
    Product {
        channel: ensemblr_core::product::Channel::Release,
        update_policy: ensemblr_core::product::UpdatePolicy::SelfUpdating,
    }
}

impl AppState {
    /// The review the cutover view renders.
    pub(crate) const fn cutover(&self) -> &CutoverModel {
        &self.cutover
    }

    /// The local client only while its first or replacement subscription is ready.
    pub(crate) fn cutover_client(&self) -> Option<&ensemblr_client::Client> {
        (self.environments.own.connection == Connection::Ready)
            .then(|| self.client())
            .flatten()
    }

    /// Identifies the ready local connection, including subscription reconnects.
    pub(crate) fn cutover_connection(&self) -> Option<u64> {
        self.cutover_client().map(|_| self.cutover_connection)
    }

    /// The policy and local connection shown by the review's controls.
    pub(crate) fn cutover_controls(&self) -> (Product, bool) {
        #[cfg(feature = "ui-snapshots")]
        if self.cutover_preview {
            return (preview_product(), true);
        }
        (product(), self.cutover_client().is_some())
    }

    /// A deterministic review for view tests and snapshot scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_cutover_fixture(
        &mut self,
        model: CutoverModel,
        cx: &mut gpui::Context<'_, Self>,
    ) {
        #[cfg(feature = "ui-snapshots")]
        {
            self.cutover_preview = true;
        }
        self.cutover = model;
        self.show(View::Cutover, cx);
    }
}

/// Checks the welcome offer for `app` after the Main window's first frame.
pub(crate) fn claim(app: &Entity<AppState>, window: AnyWindowHandle, cx: &mut App) {
    let shown = app.read(cx);
    if shown.view() == View::Cutover {
        return;
    }
    let connection = shown.cutover_connection();
    let review = app.downgrade();
    ask_with(
        app,
        AppState::cutover_client,
        |client| async move {
            let Some(claim) = client.take_cutover_review_pending().await? else {
                return Ok(None);
            };
            let root = client
                .subscribe_config()
                .await
                .map(|config| config.current().root.clone());
            Ok(Some((claim, root)))
        },
        cx,
        move |answer, cx| match answer {
            Ok(Some((claim, root))) => {
                let _ = window.update(cx, |_, _, cx| {
                    if let Some(app) = review.upgrade()
                        && app.read(cx).cutover_connection() == connection
                    {
                        show_claim(&app, claim, root, cx);
                    }
                });
            }
            Ok(None) => {}
            Err(error) => tracing::debug!(%error, "couldn't claim the cutover review"),
        },
    );
}

/// Opens the root step for the claimed offer and its Settings root source.
fn show_claim(
    app: &Entity<AppState>,
    claim: ensemblr_client::CutoverClaim,
    root: Result<ensemblr_core::root::RootInfo, ClientError>,
    cx: &mut App,
) {
    app.update(cx, |state, cx| {
        if state.view() != View::Cutover {
            let fixed = root
                .as_ref()
                .map_or(true, |root| root.source == RootSource::Environment);
            let warning = claim
                .offer
                .evidence_problem
                .as_ref()
                .map(|_| words::EVIDENCE.get().to_owned());
            state
                .cutover
                .choose_root(claim.offer.suggested_root, fixed, warning);
            if let Err(error) = root {
                state.cutover.root_failed(failures::of(&error));
            }
            state.show(View::Cutover, cx);
        }
        state.cutover.set_offer(claim.token);
        cx.notify();
    });
}

/// Acknowledges `token` after the frame showing the review has rendered.
pub(crate) fn acknowledge(app: &Entity<AppState>, token: String, cx: &mut App) {
    let shown = app.read(cx);
    if shown.view() != View::Cutover || shown.cutover.offer() != Some(token.as_str()) {
        return;
    }
    let review = app.downgrade();
    let sent = token.clone();
    ask_with(
        app,
        AppState::cutover_client,
        move |client| async move { client.acknowledge_cutover_review(sent).await },
        cx,
        move |answer, cx| {
            let Some(app) = review.upgrade() else { return };
            if let Err(error) = &answer {
                tracing::debug!(%error, "couldn't acknowledge the visible cutover review");
            }
            let refused = matches!(
                answer,
                Err(ClientError::Daemon(Failure::Cutover(
                    CutoverFailure::ClaimRefused
                )))
            );
            if answer.is_ok() || refused {
                app.update(cx, |state, cx| {
                    state.cutover.clear_offer(&token);
                    cx.notify();
                });
            }
        },
    );
}

/// Opens the manual review at root confirmation for `app`.
pub(crate) fn open(app: &Entity<AppState>, cx: &mut App) {
    if app.read(cx).view() == View::Cutover {
        return;
    }
    load_root(app, cx);
}

/// Refreshes the suggested root and its source without confirming it.
pub(crate) fn load_root(app: &Entity<AppState>, cx: &mut App) {
    let request = app.update(cx, |state, cx| {
        state.cutover.reset();
        state.show(View::Cutover, cx);
        cx.notify();
        state.cutover.request()
    });
    let review = app.clone();
    let asked = ask_with(
        app,
        AppState::cutover_client,
        |client| async move {
            let root = client.subscribe_config().await?.current().root.clone();
            let CutoverResponse::ChooseRoot { suggested_root } =
                client.review_cutover(None).await?
            else {
                return Err(ClientError::Unexpected);
            };
            Ok((suggested_root, root.source == RootSource::Environment))
        },
        cx,
        move |answer, cx| {
            review.update(cx, |state, cx| {
                if !state.cutover.current(request) {
                    return;
                }
                match answer {
                    Ok((root, fixed)) => state.cutover.choose_root(root, fixed, None),
                    Err(error) => state.cutover.root_failed(failures::of(&error)),
                }
                cx.notify();
            });
        },
    );
    if !asked {
        app.update(cx, |state, cx| {
            state.cutover.root_failed(disconnected());
            cx.notify();
        });
    }
}

/// Lets the user choose a different folder without confirming it.
pub(crate) fn pick(app: &Entity<AppState>, cx: &mut App) {
    let model = app.read(cx).cutover();
    if model.root().is_none_or(|(_, fixed)| fixed) {
        return;
    }
    let request = model.request();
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
            cx.update(|cx| {
                app.update(cx, |state, cx| {
                    if state.view() == View::Cutover && state.cutover.current(request) {
                        state.cutover.choose_root(root, false, None);
                        cx.notify();
                    }
                });
            });
        }
    })
    .detach();
}

/// Scans the explicitly confirmed folder shown in `app`.
pub(crate) fn review(app: &Entity<AppState>, cx: &mut App) {
    let model = app.read(cx).cutover();
    if model.confirming_decline()
        || !matches!(
            model.stage(),
            CutoverStage::ChooseRoot | CutoverStage::Failed | CutoverStage::BlockedRunning
        )
    {
        return;
    }
    let Some((root, _)) = model.root() else {
        return;
    };
    let root = root.to_owned();
    let request = app.update(cx, |state, cx| {
        let request = state.cutover.begin_scan(root.clone());
        cx.notify();
        request
    });
    let review = app.clone();
    if !ask_with(
        app,
        AppState::cutover_client,
        move |client| async move { client.review_cutover(Some(root)).await },
        cx,
        move |answer, cx| finish(&review, request, answer, cx),
    ) {
        finish(app, request, Err(ClientError::Disconnected), cx);
    }
}

/// Applies the exact fingerprint and confirmed folder shown in `app`.
pub(crate) fn apply(app: &Entity<AppState>, cx: &mut App) {
    let Some((request, root, fingerprint)) = app.update(cx, |state, cx| {
        if !state
            .cutover
            .can_apply(product(), state.cutover_client().is_some())
        {
            return None;
        }
        let applying = state.cutover.begin_apply();
        cx.notify();
        applying
    }) else {
        return;
    };
    let review = app.clone();
    if !ask_with(
        app,
        AppState::cutover_client,
        move |client| async move { client.apply_cutover_review(root, fingerprint).await },
        cx,
        move |answer, cx| finish(&review, request, answer, cx),
    ) {
        finish(app, request, Err(ClientError::Disconnected), cx);
    }
}

/// Folds a scan or apply `answer` into the review still owned by `request`.
fn finish(
    app: &Entity<AppState>,
    request: u64,
    answer: Result<CutoverResponse, ClientError>,
    cx: &mut App,
) {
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
                error
                @ ClientError::Daemon(Failure::Settings(SettingsFailure::RootFromEnvironment)),
            ) => {
                model.reset();
                model.root_failed(failures::of(&error));
            }
            Err(
                error @ ClientError::Daemon(
                    Failure::Cutover(CutoverFailure::UnsafeSource { .. })
                    | Failure::Settings(SettingsFailure::RootRefused { .. }),
                ),
            ) => {
                reconfirm(model, failures::of(&error));
            }
            answer => finish_plan(model, request, answer),
        }
        cx.notify();
    });
}

/// Returns to root confirmation and shows why that root needs another review.
fn reconfirm(model: &mut CutoverModel, failure: String) {
    if let Some((root, fixed)) = model.root() {
        model.choose_root(root.to_owned(), fixed, Some(failure));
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

/// Opens or cancels the permanent decline question in `app`.
pub(crate) fn confirm_decline(app: &Entity<AppState>, open: bool, cx: &mut App) {
    app.update(cx, |state, cx| {
        state.cutover.confirm_decline(open);
        cx.notify();
    });
}

/// Records the explicitly confirmed permanent decline for `app`.
pub(crate) fn decline(app: &Entity<AppState>, cx: &mut App) {
    let Some(request) = app.update(cx, |state, cx| {
        let request = state.cutover.begin_decline();
        cx.notify();
        request
    }) else {
        return;
    };
    let review = app.clone();
    if !ask_with(
        app,
        AppState::cutover_client,
        |client| async move { client.decline_cutover_review().await },
        cx,
        move |answer, cx| {
            finish_decline(
                &review,
                request,
                answer.err().map(|error| failures::of(&error)),
                cx,
            );
        },
    ) {
        finish_decline(app, request, Some(disconnected()), cx);
    }
}

/// Closes the review after a saved decline, or displays its failure for `request`.
fn finish_decline(app: &Entity<AppState>, request: u64, failure: Option<String>, cx: &mut App) {
    app.update(cx, |state, cx| {
        let success = failure.is_none();
        if state.cutover.finish_decline(request, failure) && success {
            if let Some(token) = state.cutover.offer().map(str::to_owned) {
                state.cutover.clear_offer(&token);
            }
            state.cutover.reset();
            state.back(cx);
        }
        cx.notify();
    });
}

/// Leaves the review for this daemon run, or cancels the decline question.
pub(crate) fn close(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |state, cx| {
        let model = &mut state.cutover;
        if model.stage() == CutoverStage::Applying || model.declining() {
            return;
        }
        if model.confirming_decline() {
            model.confirm_decline(false);
            cx.notify();
        } else {
            if let Some(token) = model.offer().map(str::to_owned) {
                model.clear_offer(&token);
            }
            model.reset();
            state.back(cx);
        }
    });
}

/// The local daemon's disconnected message.
fn disconnected() -> String {
    words::NOT_CONNECTED.get().to_owned()
}

/// Maps client `error` to the review's localized refusal.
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

/// Adds partial-progress recovery when the daemon or connection failed during Apply.
fn apply_problem(error: &ClientError) -> CutoverProblem {
    if matches!(
        error,
        ClientError::Daemon(Failure::Cutover(CutoverFailure::Apply { .. }) | Failure::Internal)
            | ClientError::Disconnected
    ) {
        CutoverProblem::Interrupted(failures::of(error))
    } else {
        problem(error)
    }
}
