//! App-side orchestration for the reviewed Release cutover.

use std::time::Duration;

use ensemblr_client::settings::SettingsFailure;
use ensemblr_client::{ClientError, CutoverClaim, CutoverFailure, CutoverResponse, Failure};
use ensemblr_core::product::Product;
use ensemblr_core::root::RootSource;
use gpui::{App, Entity, PathPromptOptions};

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

/// How long automatic setup waits for the first offer decision.
pub(crate) const OFFER_WAIT: Duration = Duration::from_secs(2);

/// A claimed offer and the result of identifying whether its root is fixed.
#[derive(Debug)]
struct PendingOffer {
    claim: CutoverClaim,
    root: Option<Result<bool, String>>,
}

/// Whether this app is showing a review or already dismissed its current offer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum ReviewVisit {
    #[default]
    None,
    Open,
    Dismissed,
}

/// The AppState-owned lifetime of an automatic offer and the review it opens.
#[derive(Debug, Default)]
pub(super) struct OfferFlow {
    checked: Option<u64>,
    retried: Option<u64>,
    claiming: bool,
    settled: bool,
    pending: Option<PendingOffer>,
    acknowledging: Option<(u64, String)>,
    visit: ReviewVisit,
    refresh_onboarding: u64,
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
        cx.notify();
    }

    /// Whether a ready Main window needs to check for or present an automatic offer.
    pub(crate) fn cutover_needs_frame(&self) -> bool {
        let Some(connection) = self.cutover_connection() else {
            return false;
        };
        product().is_release_build()
            && ((!self.cutover_offer.claiming && self.cutover_offer.checked != Some(connection))
                || (self.view() != View::Onboarding
                    && self
                        .cutover_offer
                        .pending
                        .as_ref()
                        .is_some_and(|offer| offer.root.is_some())))
    }

    /// The presented token to acknowledge on the ready local connection, if still unsent.
    pub(crate) fn cutover_acknowledgement(&self) -> Option<&str> {
        let connection = self.cutover_connection()?;
        let token = self.cutover.offer()?;
        (!self
            .cutover_offer
            .acknowledging
            .as_ref()
            .is_some_and(|(sent, known)| *sent == connection && known == token))
        .then_some(token)
    }

    /// The closed-review generation when setup may open, or zero for initial Settings.
    /// Returns `None` while an offer or a review owns the first-launch flow.
    pub(crate) fn onboarding_after_cutover(&self) -> Option<u64> {
        if self.view() == View::Onboarding || self.view() == View::Cutover {
            return None;
        }
        let flow = &self.cutover_offer;
        if !product().is_release_build()
            || (flow.settled && flow.visit != ReviewVisit::Open && !self.cutover_needs_frame())
        {
            Some(flow.refresh_onboarding)
        } else {
            None
        }
    }
}

/// Checks for an offer and presents any retained answer after a ready Main frame.
pub(crate) fn main_ready(app: &Entity<AppState>, cx: &mut App) {
    claim(app, false, cx);
    show_claim(app, cx);
    let state = app.read(cx);
    if state.cutover_offer.visit == ReviewVisit::Dismissed
        && let Some(token) = state.cutover.offer().map(str::to_owned)
    {
        acknowledge(app, token, cx);
    }
}

/// Claims once per ready local connection, plus one retry for a refused token.
fn claim(app: &Entity<AppState>, retry: bool, cx: &mut App) {
    let Some(connection) = app.update(cx, |state, _| {
        let connection = state.cutover_connection()?;
        let flow = &mut state.cutover_offer;
        if flow.claiming {
            return None;
        }
        if retry {
            if flow.retried == Some(connection) {
                return None;
            }
            flow.retried = Some(connection);
        } else {
            if flow.checked == Some(connection) {
                return None;
            }
            flow.checked = Some(connection);
            flow.settled = false;
            if flow.visit == ReviewVisit::Dismissed
                && flow.pending.is_none()
                && state.cutover.offer().is_none()
            {
                flow.visit = ReviewVisit::None;
            }
        }
        flow.claiming = true;
        Some(connection)
    }) else {
        return;
    };
    let review = app.clone();
    if !ask_with(
        app,
        AppState::cutover_client,
        move |client| async move {
            if retry {
                client.claim_cutover_review().await
            } else {
                client.take_cutover_review_pending().await
            }
        },
        cx,
        move |answer, cx| claimed(&review, connection, answer, cx),
    ) {
        claimed(app, connection, Err(ClientError::Disconnected), cx);
        return;
    }
    let review = app.downgrade();
    let timer = cx.background_executor().timer(OFFER_WAIT);
    cx.spawn(async move |cx| {
        timer.await;
        if let Some(app) = review.upgrade() {
            cx.update(|cx| settle_offer(&app, connection, cx));
        }
    })
    .detach();
}

/// Ends setup's wait for this connection without cancelling a late claim.
fn settle_offer(app: &Entity<AppState>, connection: u64, cx: &mut App) {
    app.update(cx, |state, cx| {
        let flow = &mut state.cutover_offer;
        if flow.checked == Some(connection) && !flow.settled {
            flow.settled = true;
            cx.notify();
        }
    });
}

/// Retains a successful claim before fetching root Settings, irrespective of
/// which window or subscription is current when the answer arrives.
fn claimed(
    app: &Entity<AppState>,
    connection: u64,
    answer: Result<Option<CutoverClaim>, ClientError>,
    cx: &mut App,
) {
    app.update(cx, |state, cx| {
        state.cutover_offer.claiming = false;
        cx.notify();
    });
    let claim = match answer {
        Ok(Some(claim)) => claim,
        answer => {
            if let Err(error) = answer {
                tracing::debug!(%error, "couldn't claim the cutover review");
            }
            settle_offer(app, connection, cx);
            return;
        }
    };
    let token = claim.token.clone();
    let reply_token = token.clone();
    app.update(cx, |state, _| {
        state.cutover_offer.pending = Some(PendingOffer { claim, root: None });
    });
    let review = app.clone();
    if !ask_with(
        app,
        AppState::client,
        |client| async move {
            tokio::time::timeout(OFFER_WAIT, client.subscribe_config())
                .await
                .map_err(|_| ClientError::Disconnected)?
                .map(|config| config.current().root.source == RootSource::Environment)
        },
        cx,
        move |answer, cx| offer_root(&review, &reply_token, answer, cx),
    ) {
        offer_root(app, &token, Err(ClientError::Disconnected), cx);
    }
}

/// Records the root source answer for the retained offer identified by `token`.
fn offer_root(
    app: &Entity<AppState>,
    token: &str,
    answer: Result<bool, ClientError>,
    cx: &mut App,
) {
    app.update(cx, |state, cx| {
        let flow = &mut state.cutover_offer;
        if let Some(offer) = &mut flow.pending
            && offer.claim.token == token
        {
            offer.root = Some(answer.map_err(|error| failures::of(&error)));
            cx.notify();
        }
    });
}

/// Attaches a pending offer to the existing review or opens its root step.
fn show_claim(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |state, cx| {
        if state.view() == View::Onboarding || state.cutover_client().is_none() {
            return;
        }
        let visible = state.view() == View::Cutover;
        let flow = &mut state.cutover_offer;
        if flow
            .pending
            .as_ref()
            .is_none_or(|offer| offer.root.is_none())
        {
            return;
        }
        let Some(PendingOffer {
            claim,
            root: Some(root),
        }) = flow.pending.take()
        else {
            return;
        };
        flow.settled = true;
        state.cutover.set_offer(claim.token);
        cx.notify();
        if flow.visit == ReviewVisit::Dismissed {
            return;
        }
        if flow.visit != ReviewVisit::Open && !visible && !state.cutover.mutating() {
            let warning = claim
                .offer
                .evidence_problem
                .map(|_| words::EVIDENCE.get().to_owned());
            state.cutover.choose_root(
                claim.offer.suggested_root,
                root.as_ref().copied().unwrap_or(true),
                warning,
            );
            if let Err(error) = root {
                state.cutover.root_failed(error);
            }
        }
        state.cutover_offer.visit = ReviewVisit::Open;
        state.show(View::Cutover, cx);
    });
}

/// Acknowledges `token` after presentation, even if the review has since closed.
pub(crate) fn acknowledge(app: &Entity<AppState>, token: String, cx: &mut App) {
    let Some(connection) = app.update(cx, |state, _| {
        let connection = state.cutover_connection()?;
        let pending = (connection, token.clone());
        if state.cutover.offer() != Some(token.as_str())
            || state.cutover_offer.acknowledging.as_ref() == Some(&pending)
        {
            return None;
        }
        state.cutover_offer.acknowledging = Some(pending);
        Some(connection)
    }) else {
        return;
    };
    let review = app.clone();
    let sent = token.clone();
    ask_with(
        app,
        AppState::cutover_client,
        move |client| async move { client.acknowledge_cutover_review(sent).await },
        cx,
        move |answer, cx| acknowledged(&review, connection, &token, &answer, cx),
    );
}

/// Clears a settled token and retries once if the daemon no longer recognizes it.
fn acknowledged(
    app: &Entity<AppState>,
    connection: u64,
    token: &str,
    answer: &Result<(), ClientError>,
    cx: &mut App,
) {
    let refused = matches!(
        answer,
        Err(ClientError::Daemon(Failure::Cutover(
            CutoverFailure::ClaimRefused
        )))
    );
    if let Err(error) = answer {
        tracing::debug!(%error, "couldn't acknowledge the visible cutover review");
    }
    if !(answer.is_ok() || refused) {
        return;
    }
    let current = app.update(cx, |state, cx| {
        if state.cutover.offer() != Some(token) {
            return false;
        }
        state.cutover.clear_offer(token);
        cx.notify();
        state.cutover_connection() == Some(connection)
    });
    if current && refused {
        claim(app, true, cx);
    }
}

/// Opens the manual review for `app`, preserving the current visit if it is still open.
pub(crate) fn open(app: &Entity<AppState>, cx: &mut App) {
    let state = app.read(cx);
    if state.cutover_offer.visit == ReviewVisit::Open || state.view() == View::Cutover {
        app.update(cx, |state, cx| state.show(View::Cutover, cx));
    } else {
        load_root(app, cx);
    }
}

/// Refreshes the suggested root for `app` without disturbing a pending mutation.
pub(crate) fn load_root(app: &Entity<AppState>, cx: &mut App) {
    let Some(request) = app.update(cx, |state, cx| {
        state.cutover_offer.visit = ReviewVisit::Open;
        state.show(View::Cutover, cx);
        if state.cutover.mutating() {
            return None;
        }
        state.cutover.reset();
        cx.notify();
        Some(state.cutover.request())
    }) else {
        return;
    };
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
    if model.mutating() || model.root().is_none_or(|(_, fixed)| fixed) {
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
                    if state.view() == View::Cutover
                        && state.cutover.current(request)
                        && !state.cutover.mutating()
                    {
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
            Err(ClientError::Daemon(Failure::Settings(SettingsFailure::RootFromEnvironment))) => {
                model.reset();
                model.root_failed(words::FIXED_ROOT_RECOVERY.get().to_owned());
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

/// Closes a successfully declined review, or records the failure for `request`.
fn finish_decline(app: &Entity<AppState>, request: u64, failure: Option<String>, cx: &mut App) {
    app.update(cx, |state, cx| {
        let success = failure.is_none();
        if state.cutover.finish_decline(request, failure) && success {
            if let Some(token) = state.cutover.offer().map(str::to_owned) {
                state.cutover.clear_offer(&token);
            }
            state.end_cutover(cx);
        }
        cx.notify();
    });
}

/// Leaves the review shown by `app`, or cancels the decline question.
pub(crate) fn close(app: &Entity<AppState>, cx: &mut App) {
    let token = app.update(cx, |state, cx| {
        if state.cutover.mutating() {
            return None;
        }
        if state.cutover.confirming_decline() {
            state.cutover.confirm_decline(false);
            cx.notify();
            return None;
        }
        let token = state.cutover.offer().map(str::to_owned);
        state.end_cutover(cx);
        token
    });
    if let Some(token) = token {
        acknowledge(app, token, cx);
    }
}

impl AppState {
    /// Ends the current review, keeping its token so the visible offer can be acknowledged.
    fn end_cutover(&mut self, cx: &mut gpui::Context<'_, Self>) {
        let flow = &mut self.cutover_offer;
        flow.visit = ReviewVisit::Dismissed;
        flow.refresh_onboarding = flow.refresh_onboarding.wrapping_add(1);
        self.cutover.reset();
        if self.view() == View::Cutover {
            self.back(cx);
        }
    }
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

/// Preserves partial-progress recovery unless `error` identifies a refusal before any write.
fn apply_problem(error: &ClientError) -> CutoverProblem {
    match error {
        ClientError::Daemon(Failure::Cutover(
            CutoverFailure::LegacyRunning
            | CutoverFailure::StalePlan { .. }
            | CutoverFailure::WrongChannel { .. }
            | CutoverFailure::UnsupportedPlatform,
        )) => problem(error),
        _ => CutoverProblem::Interrupted(failures::of(error)),
    }
}
