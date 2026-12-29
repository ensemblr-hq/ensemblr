//! Opening a GitHub or GitLab issue, from a row or a link (ADR 0314): the one
//! open on its way, what ends it and what its answer may still do.

use ensemblr_client::ClientError;
use ensemblr_client::integrations::{ForgeIssueDetail, ForgeIssueRefusal, SourceProblem};
use ensemblr_core::EnvironmentId;
use ensemblr_ui::markdown::is_web;
use gpui::Context;

use super::{AppState, View, failures, forge::refusal};
use crate::model::issues::OpenIssue;
use crate::model::issues::forge_open::ForgeRef;
use crate::model::issues::opening::{ForgeAsk, Opening, Place};
use crate::model::issues::reads::ListRead;
use crate::strings::integrations::forge_issues as words;

impl AppState {
    /// Begins an open, which ends the one before: only its answer may replace
    /// what the pane holds.
    ///
    /// # Returns
    ///
    /// Its number.
    pub(super) fn begin_open(&mut self, forge: Option<ForgeAsk>) -> u64 {
        let request = self.issues.detail_request.wrapping_add(1);
        self.issues.detail_request = request;
        self.issues.pending = Some(Opening { request, forge });
        request
    }

    /// Ends the open on its way, if any, so its answer replaces nothing: the
    /// pane keeps what it holds, and a row's highlight goes back to it.
    pub(super) fn end_opening(&mut self) {
        let ended = self.issues.pending.take();
        if ended.is_some_and(|opening| opening.link().is_none()) {
            self.keep_held_open();
        }
    }

    /// Ends a clicked link's open once its user moved to another view or
    /// Workspace. This is the one check of that: a move makes it, and so does
    /// an answer before it is used.
    pub(in crate::state) fn end_left_link(&mut self) {
        let here = self.here();
        self.issues
            .pending
            .take_if(|opening| opening.link().is_some_and(|at| at != here));
    }

    /// The view on screen and the Workspace selected.
    fn here(&self) -> Place {
        (self.view(), self.selected)
    }

    /// Takes the open numbered `request` to use its answer, `None` when
    /// something else was asked for since or its user moved on.
    pub(super) fn take_opening(&mut self, request: u64) -> Option<Opening> {
        self.end_left_link();
        self.issues
            .pending
            .take_if(|opening| opening.request == request)
    }

    /// The page of the chip or title band clicked whose issue is still being
    /// read.
    pub(crate) fn pending_link(&self) -> Option<&str> {
        self.issues.pending.as_ref().and_then(Opening::linked_page)
    }

    /// Whether the issue at `url` is being read for such a click.
    pub(crate) fn link_pending(&self, url: &str) -> bool {
        self.pending_link() == Some(url)
    }

    /// Highlights in the list what the pane holds.
    pub(super) fn keep_held_open(&mut self) {
        self.issues.open = self.issues.detail.as_ref().map(|detail| OpenIssue {
            account: detail.issue.account,
            identifier: OpenIssue::reference(&detail.issue),
        });
    }

    /// Opens `issue`, as a row names it: from the Environment that lists it,
    /// else one with its repository. While its draft is open it is read from
    /// the Environment it is pinned to alone. Nothing is opened while a text
    /// save of another is on its way.
    pub(crate) fn open_forge_issue(&mut self, issue: ForgeRef, cx: &mut Context<'_, Self>) {
        if self.issues.forge_save_pending() {
            return;
        }
        self.take_forge_environments();
        let highlighted = OpenIssue {
            account: None,
            identifier: issue.url.clone(),
        };
        self.issues.failure = None;
        let asked = self.forge_ask(issue, None);
        let envs = self.environments_for(&asked);
        let request = self.begin_open(Some(asked));
        self.issues.open = Some(highlighted);
        self.read_forge_detail(envs, request, cx);
        cx.notify();
    }

    /// Follows `issue` from a chip or the title band: asks for it, whether or
    /// not the Issues view was ever opened, and shows it there once read,
    /// unless the user moved on meanwhile. The browser opens the page when no
    /// Environment serves it.
    pub(super) fn follow_forge_link(&mut self, issue: ForgeRef, cx: &mut Context<'_, Self>) {
        if self.issues.forge_save_pending() {
            self.show(View::Issues, cx);
            return;
        }
        self.take_forge_environments();
        self.end_opening();
        let asked = self.forge_ask(issue, Some(self.here()));
        let envs = self.environments_for(&asked);
        if envs.is_empty() {
            cx.open_url(&asked.issue.url);
        } else {
            let request = self.begin_open(Some(asked));
            self.read_forge_detail(envs, request, cx);
        }
        cx.notify();
    }

    /// What an open of `issue` knows now: its row's Environment and viewer.
    fn forge_ask(&self, issue: ForgeRef, link: Option<Place>) -> ForgeAsk {
        let listed = self.issues.forges.row_of(&issue);
        let listed = listed.map(|row| (row.env, row.issue.viewer.clone()));
        ForgeAsk {
            issue,
            listed,
            link,
        }
    }

    /// The Environments to ask for what `asked` names: the one its open draft
    /// is pinned to, else the one that listed it, else whichever may have it.
    fn environments_for(&self, asked: &ForgeAsk) -> Vec<EnvironmentId> {
        let draft = self
            .issues
            .forge_open
            .as_ref()
            .filter(|_| self.issues.editing && self.issues.holds_forge(&asked.issue))
            .map(|open| open.env);
        let pinned = draft.or_else(|| asked.listed.as_ref().map(|(env, _)| *env));
        pinned.map_or_else(
            || self.issues.forges.candidates(&asked.issue),
            |env| vec![env],
        )
    }

    /// Reads the issue of the open numbered `request` from the first of `envs`
    /// that has its repository. With none to ask, the open ends.
    fn read_forge_detail(
        &mut self,
        mut envs: Vec<EnvironmentId>,
        request: u64,
        cx: &mut Context<'_, Self>,
    ) {
        let url = self
            .issues
            .pending
            .as_ref()
            .filter(|opening| opening.request == request)
            .and_then(|opening| opening.forge.as_ref())
            .map(|forge| forge.issue.url.clone());
        let env = (!envs.is_empty()).then(|| envs.remove(0));
        let client = env.and_then(|env| self.environments.client(env).cloned());
        let (Some(url), Some(env), Some(client), Some(io)) = (url, env, client, &self.io) else {
            self.end_opening();
            return;
        };
        let asked = io.run(async move { client.forge_issue(&url).await });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                app.answer_forge_detail((env, envs), request, answer, cx);
            });
        })
        .detach();
    }

    /// Takes `env`'s `answer` to the open numbered `request`, while it still
    /// counts; `rest` are the Environments still to try.
    fn answer_forge_detail(
        &mut self,
        (env, rest): (EnvironmentId, Vec<EnvironmentId>),
        request: u64,
        answer: Result<ForgeIssueDetail, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(opening) = self.take_opening(request) else {
            return;
        };
        let Some(asked) = opening.forge.clone() else {
            return;
        };
        let refused = answer.as_ref().err().and_then(refusal);
        let elsewhere = matches!(refused, Some(ForgeIssueRefusal::UnknownRepository))
            || refused.is_some_and(|refused| self.unplaced(env, &asked, refused));
        if elsewhere && !rest.is_empty() {
            self.issues.pending = Some(opening);
            self.read_forge_detail(rest, request, cx);
            return;
        }
        let not_served = elsewhere || matches!(refused, Some(ForgeIssueRefusal::NotAnIssue));
        cx.notify();
        if asked.link.is_some() && not_served && is_web(&asked.issue.url) {
            cx.open_url(&asked.issue.url);
            return;
        }
        match answer {
            Ok(detail) if self.forge_client(env).is_some() => {
                self.show_forge_detail(env, &detail, &asked, cx);
                if self.issues.forges.doubts(env, &detail.row.issue) {
                    self.read_forge_again(env, cx);
                }
            }
            Ok(_) => {}
            Err(error) => self.refuse_opening(&asked, failures::of(&error), cx),
        }
    }

    /// Returns whether `refused` only says that `env` couldn't tell yet whose
    /// page an unlisted link names: a Machine still naming repositories
    /// answers so, and it says nothing of a repository its list doesn't name.
    fn unplaced(&self, env: EnvironmentId, asked: &ForgeAsk, refused: &ForgeIssueRefusal) -> bool {
        let failed = matches!(
            refused,
            ForgeIssueRefusal::Unread {
                problem: SourceProblem::GhFailed | SourceProblem::GlabFailed,
            }
        );
        failed
            && asked.link.is_some()
            && asked.listed.is_none()
            && !self.issues.forges.names(env, &asked.issue)
    }

    /// Says why the issue `asked` for did not open, over what the pane holds.
    /// A followed link shows the Issues view for it, and loads the list
    /// quietly: the answer of a read the user waits for would erase the words.
    fn refuse_opening(&mut self, asked: &ForgeAsk, why: String, cx: &mut Context<'_, Self>) {
        if asked.link.is_some() {
            self.show(View::Issues, cx);
            self.read_lists(ListRead::Quiet, cx);
        }
        self.keep_held_open();
        self.issues.failure = Some(why);
    }

    /// Shows `detail`, which `env` read for what was `asked`. Another issue at
    /// the page asked for is said, and never shown in its place. An open draft
    /// stays bound to the user it was opened as; anything else is bound to the
    /// user its row was listed as.
    fn show_forge_detail(
        &mut self,
        env: EnvironmentId,
        detail: &ForgeIssueDetail,
        asked: &ForgeAsk,
        cx: &mut Context<'_, Self>,
    ) {
        if asked.issue.conflicts(detail.row.id.as_ref()) {
            if self.issues.holds_forge(&asked.issue) {
                self.issues.replace_forge_open();
            }
            self.refuse_opening(asked, words::REPLACED.get().to_owned(), cx);
            return;
        }
        if asked.link.is_some() {
            self.show_issues(cx);
        }
        if self.issues.editing && self.issues.holds_forge(&asked.issue) {
            self.issues.reread_forge_detail(env, detail);
        } else {
            let listed = asked.listed.as_ref().filter(|(of, _)| *of == env);
            self.issues.take_forge_detail(env, detail);
            self.issues
                .bind_forge_viewer(listed.and_then(|(_, viewer)| viewer.as_ref()));
        }
        self.load_forge_assets(cx);
    }
}
