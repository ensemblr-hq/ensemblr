//! The GitHub or GitLab issue open in the detail pane: the Environment it is
//! pinned to, what an edit of it may change and what became of one (ADR 0314).

use ensemblr_client::integrations::{
    Edit, ForgeIssueDetail, ForgeIssueOutcome, ForgeIssuePatch, ForgeIssueRights, IssuePatch,
};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::ForgeIssue;
use ensemblr_core::integrations::Person;

use super::{IssuesModel, OpenIssue};

/// A forge issue as a row, a link or a Workspace names it: its page, and the
/// forge's own id where one is known (ADR 0271).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeRef {
    /// Its page.
    pub(crate) url: String,
    /// The forge's own id.
    pub(crate) id: Option<String>,
}

impl ForgeRef {
    /// Returns the issue as it can be compared, or `None` when the page is no
    /// issue's.
    pub(crate) fn key(&self) -> Option<ForgeIssue> {
        ForgeIssue::new(&self.url, self.id.clone())
    }

    /// Returns whether `id`, of an answer for this page, says it is another
    /// issue: both ids are known and they differ.
    pub(crate) fn conflicts(&self, id: Option<&String>) -> bool {
        self.id
            .as_ref()
            .zip(id)
            .is_some_and(|(held, answered)| held != answered)
    }
}

/// Why the open forge issue can't be written, though its draft stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block {
    /// The Environment dropped, an edit's answer was lost or one was refused:
    /// nothing is written until the issue was read again.
    Stale,
    /// Another issue answers at its page now.
    Replaced,
    /// Somebody else is signed in: the user the latest read came as.
    SignIn(Option<String>),
}

/// What the open forge issue's detail holds beside [`IssuesModel::detail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeOpen {
    /// The Environment it was read from: edits and pictures go there alone.
    pub(crate) env: EnvironmentId,
    /// The forge's own id.
    pub(crate) id: Option<String>,
    /// The signed-in user it was opened as, the only one it is written as
    /// (ADR 0314).
    pub(crate) viewer: Option<String>,
    /// Everyone who has it.
    pub(crate) assignees: Vec<Person>,
    /// Who may be given it.
    pub(crate) assignable: Vec<Person>,
    /// What the signed-in user may change.
    pub(crate) may: ForgeIssueRights,
    /// Why it can't be written now.
    pub(crate) block: Option<Block>,
    /// The number of the edit on its way; a second one waits for its answer.
    pub(crate) writing: Option<u64>,
    /// What the last edit left undone: a conflict or dropped fields.
    pub(crate) outcome: Option<ForgeIssueOutcome>,
    /// The title and description the editor's fields were filled from, which
    /// is what an edit is made against.
    base: Option<(String, String)>,
    /// An edit whose answer was lost, and the draft it was made from.
    interrupted: Option<(ForgeIssuePatch, u64)>,
}

impl ForgeOpen {
    /// Returns the open issue as `answer` of `env` has it, with nothing edited.
    fn of(env: EnvironmentId, answer: &ForgeIssueDetail) -> Self {
        Self {
            env,
            id: answer.row.id.clone(),
            viewer: answer.detail.issue.viewer.clone(),
            assignees: answer.assignees.clone(),
            assignable: answer.assignable.clone(),
            may: answer.may,
            block: None,
            writing: None,
            outcome: None,
            base: None,
            interrupted: None,
        }
    }
}

/// The title and description of the detail held in `model`, "" for none.
fn texts(model: &IssuesModel) -> Option<(String, String)> {
    model.detail.as_ref().map(|detail| {
        (
            detail.issue.title.clone(),
            detail.description.clone().unwrap_or_default(),
        )
    })
}

/// Whether `detail` already holds everything `patch` asked for.
fn holds(detail: &ForgeIssueDetail, patch: &ForgeIssuePatch) -> bool {
    let issue = &detail.row.issue;
    let description = detail.detail.description.as_deref().unwrap_or_default();
    patch
        .title
        .as_ref()
        .is_none_or(|edit| edit.to == issue.title)
        && patch
            .description
            .as_ref()
            .is_none_or(|edit| edit.to == description)
        && patch
            .open
            .is_none_or(|open| open != issue.state.is_terminal())
        && patch.assignee.as_ref().is_none_or(|tick| {
            tick.assigned == detail.assignees.iter().any(|held| held.id == tick.id)
        })
}

impl IssuesModel {
    /// The forge issue the pane holds.
    pub(crate) fn held_forge(&self) -> Option<ForgeRef> {
        let (open, detail) = self.forge_open.as_ref().zip(self.detail.as_ref())?;
        Some(ForgeRef {
            url: detail.issue.url.clone(),
            id: open.id.clone(),
        })
    }

    /// Whether the pane holds `issue`.
    pub(crate) fn holds_forge(&self, issue: &ForgeRef) -> bool {
        self.held_forge()
            .and_then(|held| held.key())
            .zip(issue.key())
            .is_some_and(|(held, issue)| held.is(&issue))
    }

    /// Shows the forge issue `answer`, which `env` read, pinned to `env` and
    /// to the user it was read as. A read of the issue already held keeps the
    /// editor's baseline, the last edit's outcome and the id, and settles an
    /// edit whose answer was lost: saved when the issue now holds what was
    /// sent.
    pub(crate) fn take_forge_detail(&mut self, env: EnvironmentId, answer: &ForgeIssueDetail) {
        let same = self.holds_forge(&ForgeRef {
            url: answer.row.issue.url.clone(),
            id: answer.row.id.clone(),
        });
        let held = self.forge_open.take().filter(|_| same);
        let mut open = ForgeOpen::of(env, answer);
        if let Some(held) = held {
            open.id = open.id.or(held.id);
            open.base = held.base;
            open.outcome = held.outcome;
            open.writing = held.writing;
            if let Some((patch, draft)) = held.interrupted
                && holds(answer, &patch)
            {
                self.failure = None;
                if draft == self.draft && (patch.title.is_some() || patch.description.is_some()) {
                    self.editing = false;
                    open.base = None;
                }
            }
        } else {
            self.assets.clear();
        }
        self.detail = Some(answer.detail.clone());
        if self.editing && open.base.is_none() {
            open.base = texts(self);
        }
        self.open = Some(OpenIssue {
            account: None,
            identifier: answer.row.issue.url.clone(),
        });
        self.forge_open = Some(open);
    }

    /// A later read of the issue held, through `env`. Another issue at its
    /// page, or another signed-in user, replaces nothing: what is shown, the
    /// editor's baseline and the draft stay, and writing stops.
    pub(crate) fn reread_forge_detail(&mut self, env: EnvironmentId, answer: &ForgeIssueDetail) {
        let held = self.held_forge();
        if let Some(open) = &mut self.forge_open {
            if held.is_some_and(|held| held.conflicts(answer.row.id.as_ref())) {
                open.block = Some(Block::Replaced);
                return;
            }
            if open.viewer != answer.detail.issue.viewer {
                open.block = Some(Block::SignIn(answer.detail.issue.viewer.clone()));
                return;
            }
        }
        self.take_forge_detail(env, answer);
    }

    /// The row the issue was opened from was read as `listed`: when the detail
    /// came as somebody else, it stays bound to `listed` and isn't written.
    pub(crate) fn bind_forge_viewer(&mut self, listed: Option<&String>) {
        if let (Some(listed), Some(open)) = (listed, &mut self.forge_open)
            && open.viewer.as_ref() != Some(listed)
        {
            open.block = Some(Block::SignIn(open.viewer.clone()));
            open.viewer = Some(listed.clone());
        }
    }

    /// Another issue answers at the page of the one held: it isn't written.
    pub(crate) fn replace_forge_open(&mut self) {
        if let Some(open) = &mut self.forge_open {
            open.block = Some(Block::Replaced);
        }
    }

    /// The forge refused to write the issue as read: nothing more is written
    /// until it was read again, which says why.
    pub(crate) fn doubt_forge_open(&mut self) {
        if let Some(open) = &mut self.forge_open {
            open.block = Some(Block::Stale);
        }
    }

    /// Whether an edit of the text is on its way, which keeps the editor and
    /// its issue in place until it answers.
    pub(crate) fn forge_save_pending(&self) -> bool {
        self.forge_open
            .as_ref()
            .and_then(|open| open.writing)
            .zip(self.saving)
            .is_some_and(|(writing, saving)| saving.request == writing)
    }

    /// Opening the editor: what its fields are filled from is what Save
    /// writes against.
    pub(crate) fn begin_forge_edit(&mut self) {
        let texts = texts(self);
        if let Some(open) = &mut self.forge_open {
            open.base = texts;
        }
    }

    /// Closing the editor forgets its baseline and the last outcome. After a
    /// switch of sign-in it starts over: the next read binds the issue to the
    /// user signed in now.
    pub(crate) fn end_forge_edit(&mut self) {
        if let Some(open) = &mut self.forge_open {
            open.base = None;
            open.outcome = None;
            if let Some(Block::SignIn(now)) = &open.block {
                open.viewer.clone_from(now);
            }
        }
    }

    /// Whether the open forge issue can be written now: nothing blocks it and
    /// no edit is on its way.
    pub(crate) fn forge_writable(&self) -> bool {
        self.forge_open
            .as_ref()
            .is_some_and(|open| open.block.is_none() && open.writing.is_none())
    }

    /// The edit the editor's `patch` of title and description asks for: a
    /// field is written only when it differs from what the editor was filled
    /// with, so a change somebody else made to an untouched field stays.
    pub(crate) fn forge_patch(&self, patch: &IssuePatch) -> ForgeIssuePatch {
        let base = self
            .forge_open
            .as_ref()
            .and_then(|open| open.base.clone())
            .or_else(|| texts(self));
        let Some((title, description)) = base else {
            return ForgeIssuePatch::default();
        };
        ForgeIssuePatch {
            title: patch
                .title
                .as_ref()
                .filter(|to| to.trim() != title.trim())
                .map(|to| Edit {
                    from: title,
                    to: to.clone(),
                }),
            description: patch
                .description
                .as_ref()
                .filter(|to| **to != description)
                .map(|to| Edit {
                    from: description,
                    to: to.clone(),
                }),
            ..ForgeIssuePatch::default()
        }
    }

    /// Marks edit `number` as on its way. A quiet read sent before it no
    /// longer counts, since it may answer with the issue as it was.
    pub(crate) fn begin_forge_write(&mut self, number: u64) {
        if let Some(open) = &mut self.forge_open {
            open.writing = Some(number);
            open.outcome = None;
            open.interrupted = None;
        }
        self.failure = None;
        self.quiet_detail_request = self.quiet_detail_request.wrapping_add(1);
    }

    /// Takes the answer of an edit that sent `patch`: the issue as the forge
    /// has it now, and what of the edit it took. The editor closes only when
    /// all of its text was saved and nothing was typed since; the fields it
    /// sent are now made against the forge's text, so saving again after a
    /// conflict overwrites it knowingly.
    ///
    /// # Arguments
    ///
    /// * `outcome` - What the daemon says of the edit.
    /// * `answer` - The issue as it is now.
    /// * `patch` - What was sent.
    /// * `draft` - The draft's number when it was, for an edit of its text.
    pub(crate) fn take_forge_saved(
        &mut self,
        outcome: ForgeIssueOutcome,
        answer: &ForgeIssueDetail,
        patch: &ForgeIssuePatch,
        draft: Option<u64>,
    ) {
        let Some(env) = self.forge_open.as_ref().map(|open| open.env) else {
            return;
        };
        if let Some(open) = &mut self.forge_open {
            open.writing = None;
        }
        self.reread_forge_detail(env, answer);
        if !self.forge_writable() {
            return;
        }
        let fresh = texts(self);
        let saved = outcome == ForgeIssueOutcome::Saved;
        let closes = saved && draft.is_some_and(|draft| draft == self.draft);
        let Some(open) = &mut self.forge_open else {
            return;
        };
        open.outcome = (!saved).then_some(outcome);
        if let (Some((title, description)), Some((fresh_title, fresh_description))) =
            (&mut open.base, fresh)
        {
            if patch.title.is_some() {
                *title = fresh_title;
            }
            if patch.description.is_some() {
                *description = fresh_description;
            }
        }
        if closes {
            open.base = None;
            self.editing = false;
        }
    }

    /// An edit that sent `patch` failed. When its answer was `lost`, the forge
    /// may or may not have it: the issue is read again and compared, and the
    /// edit is never sent twice.
    pub(crate) fn fail_forge_write(
        &mut self,
        patch: ForgeIssuePatch,
        draft: Option<u64>,
        lost: bool,
    ) {
        if let Some(open) = &mut self.forge_open {
            open.writing = None;
            if lost {
                open.block = Some(Block::Stale);
                open.interrupted = Some((patch, draft.unwrap_or(self.draft)));
            }
        }
    }

    /// The Environment `env` left: nothing is written to the issue it listed
    /// until it was read again. The draft stays.
    pub(crate) fn lose_forge_env(&mut self, env: EnvironmentId) {
        if let Some(open) = &mut self.forge_open
            && open.env == env
        {
            open.block = Some(Block::Stale);
            self.loading = false;
        }
    }
}
