//! Linear's quiet reads: the list and the open issue read again with no
//! spinner, no failure shown, and nothing under the user's hands replaced
//! (ADR 0238). They run on the timer, on the window's activation, on the
//! daemon's push and when the editor closes.

use ensemblr_client::ClientError;
use ensemblr_client::integrations::{LinearIssueDetail, LinearList};
use ensemblr_core::integrations::{LinearIssueId, TrackerKey};
use gpui::Context;

use super::{AppState, View};

impl AppState {
    /// Reads the list and the open issue again, quietly: what the timer
    /// and a window's activation do while the Linear view shows.
    ///
    /// # Arguments
    ///
    /// * `cx` - The app state's context.
    pub(crate) fn refresh_linear_quietly(&mut self, cx: &mut Context<'_, Self>) {
        self.read_linear_quietly(false, cx);
        self.refresh_open_linear_issue(cx);
    }

    /// Takes the daemon's push that Linear's cache changed: while the
    /// Linear view shows, reloads the list from the cache and refreshes the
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
        if self.view() != View::Linear {
            return;
        }
        self.read_linear_quietly(true, cx);
        let open_was_written = self.linear.detail.as_ref().is_some_and(|detail| {
            matches!(&detail.issue.key, TrackerKey::Linear { issue, .. } if written.contains(issue))
        });
        if open_was_written {
            self.refresh_open_linear_issue(cx);
        }
    }

    /// Reads the list for the filters again without the spinner, without
    /// asking for the organizations' choices or re-running the search, and
    /// without a failure replacing the list shown. A read the user started
    /// since, or one still on its way, wins. A `cache_only` read uses the
    /// daemon's cache. `cx` applies the result to this app state.
    fn read_linear_quietly(&mut self, cache_only: bool, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        if !self.linear.connected() || self.linear.refreshing {
            return;
        }
        self.linear.quiet_request = self.linear.quiet_request.wrapping_add(1);
        let (request, listed) = (self.linear.quiet_request, self.linear.list_request);
        let filter = self.linear.filter.clone();
        let asked = io.run({
            let client = client.clone();
            async move {
                if cache_only {
                    client.linear_issues_cached(filter).await
                } else {
                    client.linear_issues_quiet(filter).await
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.linear.quiet_request != request || app.linear.list_request != listed {
                    return;
                }
                match answer {
                    Ok(list) => app.take_quiet_linear_list(list, cache_only, cx),
                    Err(error) => tracing::debug!(%error, "Linear's list could not be read again"),
                }
            });
        })
        .detach();
    }

    /// Takes the refreshed `list` and notifies `cx` if it changed.
    /// A `cache_only` answer keeps the exclusions from the last read.
    fn take_quiet_linear_list(
        &mut self,
        mut list: LinearList,
        cache_only: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if cache_only {
            for failure in &self.linear.narrowed {
                if !list
                    .narrowed
                    .iter()
                    .any(|row| row.account == failure.account)
                {
                    list.narrowed.push(failure.clone());
                }
            }
            list.issues.retain(|row| {
                !list
                    .narrowed
                    .iter()
                    .any(|failure| Some(failure.account) == row.account)
            });
        }
        if self.linear.take_list(list.issues, list.narrowed) {
            cx.notify();
        }
    }

    /// Reads the open issue again, without the spinner, keeping the images
    /// shown, the editor's request and the failure. Nothing happens while
    /// the editor is open or a Save is on its way, and an answer that
    /// arrives after either began, or after another edit or another issue,
    /// is dropped: Save compares the fields with the detail, so a detail
    /// replaced under them would send fields the user never changed.
    pub(crate) fn refresh_open_linear_issue(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        let Some(detail) = self.linear.detail.as_ref().filter(|detail| {
            self.linear
                .open
                .as_ref()
                .is_some_and(|open| open.is(&detail.issue))
        }) else {
            return;
        };
        if self.linear.editing || self.linear.saving.is_some() {
            return;
        }
        let (account, identifier) = (detail.issue.account, detail.issue.identifier.clone());
        let key = detail.issue.key.clone();
        let (detail_request, edit_request) = (self.linear.detail_request, self.linear.edit_request);
        let asked = io.run({
            let client = client.clone();
            async move { client.linear_issue(account, &identifier).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                let unchanged = app.linear.detail_request == detail_request
                    && app.linear.edit_request == edit_request
                    && !app.linear.editing
                    && app.linear.saving.is_none()
                    && app
                        .linear
                        .detail
                        .as_ref()
                        .is_some_and(|held| held.issue.key == key);
                if !unchanged {
                    return;
                }
                match answer {
                    Ok(fresh) => app.take_fresh_linear_detail(&fresh, detail_request, cx),
                    Err(error) => tracing::debug!(%error, "Linear's issue could not be read again"),
                }
            });
        })
        .detach();
    }

    /// Shows `fresh` in the detail pane if it differs from the detail held,
    /// reading only the images not yet held.
    fn take_fresh_linear_detail(
        &mut self,
        fresh: &LinearIssueDetail,
        request: u64,
        cx: &mut Context<'_, Self>,
    ) {
        if self.linear.detail.as_ref() == Some(fresh) {
            return;
        }
        self.linear.detail = Some(fresh.clone());
        self.load_linear_assets(fresh, request, false, cx);
        cx.notify();
    }
}
