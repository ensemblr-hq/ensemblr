//! The Issues view's list reads, and Linear's quiet ones: the list and the
//! open issue read again with no spinner, no failure shown, and nothing under
//! the user's hands replaced (ADR 0238). The quiet ones run on the timer, on
//! the window's activation, on the daemon's push and when the editor closes.

use ensemblr_client::ClientError;
use std::collections::BTreeSet;

use ensemblr_client::integrations::{IssueComment, IssueDetail, LinearList, TrackerProblem};
use ensemblr_core::integrations::{LinearIssueId, TrackerKey};
use gpui::Context;

use super::{AppState, View, failures};
use crate::model::issues::pacing;
use crate::model::issues::reads::ListRead;

impl AppState {
    /// Reads the list and the open issue again, quietly: what the timer
    /// and a window's activation do while the Issues view shows.
    ///
    /// # Arguments
    ///
    /// * `cx` - The app state's context.
    pub(crate) fn refresh_issues_quietly(&mut self, cx: &mut Context<'_, Self>) {
        self.read_lists(ListRead::Quiet, cx);
        self.refresh_open_issue(cx);
    }

    /// Reads the accounts' list as `read` says, and each Environment's forge
    /// issues, which only a forced shown read syncs; `cx` applies the answers.
    pub(super) fn read_lists(&mut self, read: ListRead, cx: &mut Context<'_, Self>) {
        self.read_list(read, cx);
        let force = read == (ListRead::Shown { force: true });
        self.read_forge_lists((force, matches!(read, ListRead::Shown { .. })), cx);
    }

    /// Takes the daemon's push that Linear's cache changed: while the
    /// Issues view shows, reloads the list from the cache and refreshes the
    /// open issue when it is one of the `written` issues.
    ///
    /// # Arguments
    ///
    /// * `written` - The issues changed by a write through Ensemblr.
    /// * `cx` - The app state's context.
    pub(super) fn linear_cache_changed(
        &mut self,
        written: &[LinearIssueId],
        cx: &mut Context<'_, Self>,
    ) {
        if self.view() != View::Issues {
            return;
        }
        self.read_list(ListRead::Cached, cx);
        let open_was_written = self.issues.detail.as_ref().is_some_and(|detail| {
            matches!(&detail.issue.key, TrackerKey::Linear { issue, .. } if written.contains(issue))
        });
        if open_was_written {
            self.refresh_open_issue(cx);
        }
    }

    /// Reads the list for the filters as `read` says and applies the answer
    /// through `cx`, unless [`ListReads`](crate::model::issues::reads::ListReads)
    /// lets the running read win or a later one replaces this one. A quiet or
    /// cache read asks only while a Tracker account is connected, ends no
    /// spinner and shows no failure. A `Cached` read turned away meanwhile runs
    /// after this answer, while the Issues view still shows.
    pub(super) fn read_list(&mut self, read: ListRead, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        let shown = matches!(read, ListRead::Shown { .. });
        if !shown && !self.issues.connected() {
            return;
        }
        let Some(number) = self.issues.reads.begin(read) else {
            return;
        };
        if shown {
            self.issues.failure = None;
        }
        let filter = self.issues.filter.clone();
        let asked = io.run({
            let client = client.clone();
            async move {
                match read {
                    ListRead::Shown { force: true } => client.linear_issues_synced(filter).await,
                    ListRead::Shown { force: false } => client.linear_issues(filter).await,
                    ListRead::Quiet => client.linear_issues_quiet(filter).await,
                    ListRead::Cached => client.linear_issues_cached(filter).await,
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if !app.issues.reads.end(number) {
                    return;
                }
                app.take_list_answer(read, answer, cx);
                if app.issues.reads.take_waiting() && app.view() == View::Issues {
                    app.read_list(ListRead::Cached, cx);
                }
            });
        })
        .detach();
    }

    /// Applies the daemon's `answer` to `read`, notifying through `cx`: a
    /// shown read takes the rows or says why it failed, a quiet one takes the
    /// rows if they changed.
    fn take_list_answer(
        &mut self,
        read: ListRead,
        answer: Result<LinearList, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        let shown = matches!(read, ListRead::Shown { .. });
        match answer {
            Ok(list) if shown => {
                self.issues.set_list(list.issues, list.narrowed);
                cx.notify();
            }
            Ok(list) => self.take_quiet_list(list, read == ListRead::Cached, cx),
            Err(error) if shown => {
                self.issues.failure = Some(failures::of(&error).clone());
                cx.notify();
            }
            Err(error) => tracing::debug!(%error, "Linear's list could not be read again"),
        }
    }

    /// Takes the refreshed `list` and notifies `cx` if it changed.
    /// A `cache_only` answer keeps the exclusions from the last read, and
    /// hides the rows of an excluded account unless its failure only paces
    /// the reads or the last answer that asked Linear kept them. An answer
    /// that asks Linear keeps the rows shown of an account it left out for a
    /// problem that may pass, which is every one but a sign-in that must be
    /// redone, and remembers which accounts that was. `cx` is notified when
    /// the list changes.
    fn take_quiet_list(
        &mut self,
        mut list: LinearList,
        cache_only: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if cache_only {
            let carried: Vec<_> = self
                .issues
                .narrowed
                .iter()
                .filter(|failure| {
                    !list
                        .narrowed
                        .iter()
                        .any(|row| row.account == failure.account)
                })
                .cloned()
                .collect();
            list.narrowed.extend(carried);
            list.issues.retain(|row| {
                !list.narrowed.iter().any(|failure| {
                    Some(failure.account) == row.account
                        && !pacing(&failure.problem)
                        && !self.issues.kept.contains(&failure.account)
                })
            });
        } else {
            let mut kept = BTreeSet::new();
            for failure in &list.narrowed {
                let answered = list
                    .issues
                    .iter()
                    .any(|row| row.account == Some(failure.account));
                if failure.problem == TrackerProblem::ReconnectRequired || answered {
                    continue;
                }
                kept.insert(failure.account);
                let held: Vec<_> = self
                    .issues
                    .issues
                    .iter()
                    .filter(|row| row.account == Some(failure.account))
                    .cloned()
                    .collect();
                list.issues.extend(held);
            }
            self.issues.kept = kept;
        }
        if self.issues.take_list(list.issues, list.narrowed) {
            cx.notify();
        }
    }

    /// Reads the open issue again, without the spinner, keeping the images
    /// shown, the editor's request and the failure. Nothing happens while
    /// the editor is open or a Save is on its way, and an answer that
    /// arrives after either began, or after another edit or another issue,
    /// is dropped: Save compares the fields with the detail, so a detail
    /// replaced under them would send fields the user never changed.
    pub(crate) fn refresh_open_issue(&mut self, cx: &mut Context<'_, Self>) {
        if self.issues.forge_open.is_some() {
            self.refresh_open_forge_issue(cx);
            return;
        }
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        let Some(detail) = self.issues.detail.as_ref().filter(|detail| {
            self.issues
                .open
                .as_ref()
                .is_some_and(|open| open.is(&detail.issue))
        }) else {
            return;
        };
        if self.issues.editing || self.issues.saving.is_some() {
            return;
        }
        let (account, identifier) = (
            detail.issue.account,
            crate::model::issues::OpenIssue::reference(&detail.issue),
        );
        let key = detail.issue.key.clone();
        self.issues.quiet_detail_request = self.issues.quiet_detail_request.wrapping_add(1);
        let quiet_request = self.issues.quiet_detail_request;
        let (detail_request, edit_request) = (self.issues.detail_request, self.issues.edit_request);
        let asked = io.run({
            let client = client.clone();
            async move { super::read_issue(&client, account, &identifier).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                let unchanged = app.issues.quiet_detail_request == quiet_request
                    && app.issues.detail_request == detail_request
                    && app.issues.edit_request == edit_request
                    && !app.issues.editing
                    && app.issues.saving.is_none()
                    && app
                        .issues
                        .detail
                        .as_ref()
                        .is_some_and(|held| held.issue.key == key);
                if !unchanged {
                    return;
                }
                match answer {
                    Ok(fresh) => app.take_fresh_detail(fresh, detail_request, cx),
                    Err(error) => tracing::debug!(%error, "Linear's issue could not be read again"),
                }
            });
        })
        .detach();
    }

    /// Shows `fresh` in the detail pane if it differs from the detail held,
    /// reading only the images not yet held. A complete answer is shown as
    /// returned, so a deleted comment goes. An answer that says more
    /// comments follow is merged with the comments shown, by comment id.
    /// An answer for an account that can no longer be read is dropped.
    fn take_fresh_detail(
        &mut self,
        mut fresh: IssueDetail,
        request: u64,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.issues.allows(fresh.issue.account) {
            return;
        }
        if let Some(held) = &self.issues.detail {
            if fresh.comments_incomplete {
                fresh.comments = merge_comments(&held.comments, fresh.comments);
            }
            if *held == fresh {
                return;
            }
        }
        self.issues.detail = Some(fresh.clone());
        self.load_issue_assets(&fresh, request, false, cx);
        cx.notify();
    }
}

/// `held` and `fresh` as one list, oldest first: a comment in both is the
/// fresh one, and one only in `held` stays.
pub(super) fn merge_comments(held: &[IssueComment], fresh: Vec<IssueComment>) -> Vec<IssueComment> {
    let kept: Vec<IssueComment> = held
        .iter()
        .filter(|comment| !fresh.iter().any(|new| new.id == comment.id))
        .cloned()
        .collect();
    let mut merged: Vec<IssueComment> = kept.into_iter().chain(fresh).collect();
    merged.sort_by(|a, b| a.created_at.cmp(&b.created_at));
    merged
}
