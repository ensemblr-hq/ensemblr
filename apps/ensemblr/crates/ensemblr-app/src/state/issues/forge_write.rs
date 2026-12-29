//! Edits of the open GitHub or GitLab issue (ADR 0314), written through the
//! Environment it is pinned to as the user it was opened as.

use ensemblr_client::ClientError;
use ensemblr_client::integrations::{
    AssigneeTick, ForgeIssuePatch, ForgeIssueRefusal, ForgeIssueRights, ForgeIssueSaved, IssuePatch,
};
use ensemblr_core::EnvironmentId;
use gpui::Context;

use super::{AppState, failures, forge::refusal};
use crate::model::issues::Saving;

/// Whether the connection was lost with the request on its way, so the daemon
/// may or may not have carried it out.
fn lost(error: &ClientError) -> bool {
    matches!(error, ClientError::Disconnected | ClientError::Protocol(_))
}

/// Whether `may` allows everything `patch` changes.
fn allows(may: ForgeIssueRights, patch: &ForgeIssuePatch) -> bool {
    let text = patch.title.is_some() || patch.description.is_some();
    (!text || may.text)
        && (patch.open.is_none() || may.state)
        && (patch.assignee.is_none() || may.assignees)
}

/// One edit on its way.
struct Write {
    /// The Environment it goes through.
    env: EnvironmentId,
    /// Its number, which the open issue holds until the answer.
    number: u64,
    patch: ForgeIssuePatch,
    /// The editor's draft number, for an edit of the text.
    draft: Option<u64>,
}

impl AppState {
    /// Writes what the editor's `patch` changed of the title and description,
    /// and closes the editor when nothing differs from what it opened with.
    pub(super) fn save_forge_text(&mut self, patch: &IssuePatch, cx: &mut Context<'_, Self>) {
        let patch = self.issues.forge_patch(patch);
        if patch == ForgeIssuePatch::default() {
            self.edit_linear(false, cx);
            return;
        }
        let draft = self.issues.draft;
        self.write_forge_issue(patch, Some(draft), cx);
    }

    /// Opens or closes the open forge issue; closing it means completed.
    pub(crate) fn set_forge_issue_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        let patch = ForgeIssuePatch {
            open: Some(open),
            ..ForgeIssuePatch::default()
        };
        self.write_forge_issue(patch, None, cx);
    }

    /// Gives the open forge issue to the person `id`, or takes it off them;
    /// nobody else is touched.
    pub(crate) fn tick_forge_assignee(
        &mut self,
        id: String,
        assigned: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let patch = ForgeIssuePatch {
            assignee: Some(AssigneeTick { id, assigned }),
            ..ForgeIssuePatch::default()
        };
        self.write_forge_issue(patch, None, cx);
    }

    /// Writes `patch` to the open forge issue, if it can be written and the
    /// user may. Nothing on screen changes before the answer. `draft` is the
    /// editor's draft number, for an edit of the text.
    fn write_forge_issue(
        &mut self,
        patch: ForgeIssuePatch,
        draft: Option<u64>,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.issues.forge_writable() {
            return;
        }
        let (Some(open), Some(detail), Some(io)) =
            (&self.issues.forge_open, &self.issues.detail, &self.io)
        else {
            return;
        };
        if !allows(open.may, &patch) {
            return;
        }
        let env = open.env;
        let (url, id) = (detail.issue.url.clone(), open.id.clone());
        let viewer = open.viewer.clone();
        let Some(client) = self.forge_client(env) else {
            return;
        };
        let asked = io.run({
            let patch = patch.clone();
            async move { client.update_forge_issue(&url, id, viewer, patch).await }
        });
        self.issues.edit_request = self.issues.edit_request.wrapping_add(1);
        let write = Write {
            env,
            number: self.issues.edit_request,
            patch,
            draft,
        };
        self.drop_pending_detail();
        self.issues.begin_forge_write(write.number);
        if let Some(draft) = draft {
            self.issues.saving = Some(Saving {
                request: write.number,
                draft,
            });
        }
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| app.answer_forge_write(write, answer, cx));
        })
        .detach();
        cx.notify();
    }

    /// Takes the `answer` to `write`: a saved row reaches the list whatever
    /// the pane shows by now, the rest only the issue still waiting for it.
    fn answer_forge_write(
        &mut self,
        write: Write,
        answer: Result<ForgeIssueSaved, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Ok(saved) = &answer {
            self.issues.forges.take_saved(write.env, &saved.detail.row);
        }
        cx.notify();
        let waiting = self
            .issues
            .forge_open
            .as_ref()
            .and_then(|open| open.writing);
        if waiting != Some(write.number) {
            return;
        }
        match answer {
            Ok(saved) => {
                self.issues.take_forge_saved(
                    saved.outcome,
                    &saved.detail,
                    &write.patch,
                    write.draft,
                );
                if self.forge_client(write.env).is_none() {
                    self.issues.lose_forge_env(write.env);
                }
                self.load_forge_assets(cx);
            }
            Err(error) => self.refuse_forge_write(write, &error, cx),
        }
    }

    /// Says why `write` failed with `error`, and reads the issue again. After
    /// a refusal of who asked or of which issue, nothing more is written
    /// until that read says where it stands.
    fn refuse_forge_write(
        &mut self,
        write: Write,
        error: &ClientError,
        cx: &mut Context<'_, Self>,
    ) {
        tracing::warn!(%error, "a forge issue could not be saved");
        self.issues
            .fail_forge_write(write.patch, write.draft, lost(error));
        if matches!(
            refusal(error),
            Some(ForgeIssueRefusal::SignInChanged | ForgeIssueRefusal::NotFound)
        ) {
            self.issues.doubt_forge_open();
        }
        self.issues.failure = Some(failures::of(error));
        self.refresh_open_forge_issue(cx);
    }
}
