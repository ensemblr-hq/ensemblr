//! The GitHub or GitLab issue open in the detail pane: the Environment it is
//! pinned to, what an edit of it may change and what became of one (ADR 0314).

use ensemblr_client::integrations::{
    Edit, ForgeIssueDetail, ForgeIssueOutcome, ForgeIssuePatch, ForgeIssueRights, IssuePatch,
};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::ForgeIssue;
use ensemblr_core::integrations::{Person, TrackerIssue};

use super::{IssuesModel, OpenIssue};

/// What the open forge issue's detail holds beside [`IssuesModel::detail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeOpen {
    /// The Environment it was read from: edits and pictures go there alone.
    pub(crate) env: EnvironmentId,
    /// The forge's own id.
    pub(crate) id: Option<String>,
    /// Everyone who has it.
    pub(crate) assignees: Vec<Person>,
    /// Who may be given it.
    pub(crate) assignable: Vec<Person>,
    /// What the signed-in user may change.
    pub(crate) may: ForgeIssueRights,
    /// The Environment dropped, or an edit's answer was lost: nothing is
    /// written until the issue was read again.
    pub(crate) stale: bool,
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
            assignees: answer.assignees.clone(),
            assignable: answer.assignable.clone(),
            may: answer.may,
            stale: false,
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
    /// Whether the open detail is the forge issue `answer` is of.
    fn holds_open(&self, answer: &ForgeIssueDetail) -> bool {
        let (Some(open), Some(detail)) = (&self.forge_open, &self.detail) else {
            return false;
        };
        let held = ForgeIssue::new(&detail.issue.url, open.id.clone());
        let next = ForgeIssue::new(&answer.row.issue.url, answer.row.id.clone());
        held.zip(next).is_some_and(|(held, next)| held.is(&next))
    }

    /// Shows the forge issue `answer`, which `env` read, pinned to `env`. A
    /// re-read of the issue held keeps the editor's baseline and the last
    /// edit's outcome, and settles an edit whose answer was lost: saved when
    /// the issue now holds what was sent.
    pub(crate) fn take_forge_detail(&mut self, env: EnvironmentId, answer: &ForgeIssueDetail) {
        let same = self.holds_open(answer);
        let held = self.forge_open.take().filter(|_| same);
        let mut open = ForgeOpen::of(env, answer);
        if let Some(held) = held {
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

    /// Opening the editor: what its fields are filled from is what Save
    /// writes against.
    pub(crate) fn begin_forge_edit(&mut self) {
        let texts = texts(self);
        if let Some(open) = &mut self.forge_open {
            open.base = texts;
        }
    }

    /// Closing the editor forgets its baseline and the last outcome.
    pub(crate) fn end_forge_edit(&mut self) {
        if let Some(open) = &mut self.forge_open {
            open.base = None;
            open.outcome = None;
        }
    }

    /// Whether the open forge issue can be written now: read from an
    /// Environment still there, with no edit on its way.
    pub(crate) fn forge_writable(&self) -> bool {
        self.forge_open
            .as_ref()
            .is_some_and(|open| !open.stale && open.writing.is_none())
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

    /// Marks edit `number` as on its way.
    pub(crate) fn begin_forge_write(&mut self, number: u64) {
        if let Some(open) = &mut self.forge_open {
            open.writing = Some(number);
            open.outcome = None;
            open.interrupted = None;
        }
        self.failure = None;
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
        self.take_forge_detail(env, answer);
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
                open.stale = true;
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
            open.stale = true;
            self.loading = false;
        }
    }

    /// Whether `issue` is the open forge issue, by the forge's id first.
    pub(crate) fn is_open_forge(&self, issue: &TrackerIssue, id: Option<&String>) -> bool {
        let (Some(open), Some(detail)) = (&self.forge_open, &self.detail) else {
            return false;
        };
        let held = ForgeIssue::new(&detail.issue.url, open.id.clone());
        let other = ForgeIssue::new(&issue.url, id.cloned());
        held.zip(other).is_some_and(|(held, other)| held.is(&other))
    }
}
