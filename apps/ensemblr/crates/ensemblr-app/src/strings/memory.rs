//! Settings › Memory's words (ADR 0318): the list, its rows and its dialogs.

use ensemblr_core::memory::DraftProblem;
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The daemon that keeps the memories doesn't answer.
pub(crate) const UNANSWERED: Msg = msg("memory-unanswered");
/// The switch's label.
pub(crate) const SWITCH: Msg = msg("memory-switch");
/// What the switch turns on, and what off does.
pub(crate) const SWITCH_LINE: Msg = msg("memory-switch-line");
/// Under the switch while it is off: running chats go on as they were.
pub(crate) const RESTART: Msg = msg("memory-restart");
/// On a repository's page while the switch is off.
pub(crate) const OFF: Msg = msg("memory-off");
/// In place of an empty list on You while the switch is off.
pub(crate) const NOTHING: Msg = msg("memory-nothing");
/// Adds a memory.
pub(crate) const ADD: Msg = msg("memory-add");
/// The Add dialog's title.
pub(crate) const ADD_TITLE: Msg = msg("memory-add-title");
/// The Edit dialog's title.
pub(crate) const EDIT_TITLE: Msg = msg("memory-edit-title");
/// The Add and Edit dialogs' button.
pub(crate) const SAVE: Msg = msg("memory-save");
/// The summary's label.
pub(crate) const SUMMARY: Msg = msg("memory-summary");
/// What the empty summary field shows.
pub(crate) const SUMMARY_HINT: Msg = msg("memory-summary-hint");
/// The label of the details, which may stay empty.
pub(crate) const DETAILS: Msg = msg("memory-details");
/// What the empty details field shows.
pub(crate) const DETAILS_HINT: Msg = msg("memory-details-hint");
/// The label of where a memory applies.
pub(crate) const PLACE: Msg = msg("memory-place");
/// The place that is every repository, and its group's title.
pub(crate) const ALL: Msg = msg("memory-all");
/// The place that is one repository, where its name isn't known.
pub(crate) const THIS_REPOSITORY: Msg = msg("memory-this-repository");
/// What a repository's page says while none is picked.
pub(crate) const NO_REPOSITORY: Msg = msg("memory-no-repository");
/// What a page says with nothing remembered there.
pub(crate) const EMPTY: Msg = msg("memory-empty");
/// What the list says before the daemon answers.
pub(crate) const LOADING: Msg = msg("memory-loading");
/// The row and dialog of the folders no repository matched.
pub(crate) const UNSORTED: Msg = msg("memory-unsorted");
/// What they are and why sorting them is optional.
pub(crate) const UNSORTED_LINE: Msg = msg("memory-unsorted-line");
/// What they are, while the switch is off.
pub(crate) const UNSORTED_LINE_OFF: Msg = msg("memory-unsorted-line-off");
/// Edits a memory.
pub(crate) const EDIT: Msg = msg("memory-edit");
/// Moves a folder's memories.
pub(crate) const MOVE: Msg = msg("memory-move");
/// Deletes a memory.
pub(crate) const DELETE: Msg = msg("memory-delete");
/// The delete question's title.
pub(crate) const DELETE_TITLE: Msg = msg("memory-delete-title");

/// What a screen reader calls a row's menu, about the memory `summary`.
pub(crate) fn actions_for(summary: &str) -> String {
    tr_with("memory-actions-for", &[("name", summary.into())])
}

/// What a screen reader calls a folder's Move to…, about `folder`.
pub(crate) fn move_folder(folder: &str) -> String {
    tr_with("memory-move-folder", &[("folder", folder.into())])
}

/// How many memories the Unsorted row's button stands for.
pub(crate) fn count(count: usize) -> String {
    tr_with("memory-count", &[("count", count.into())])
}

/// Who saved a memory and `when`: `who` is a Harness's name, or [`you`].
pub(crate) fn by(who: &str, when: &str) -> String {
    tr_with("memory-by", &[("who", who.into()), ("when", when.into())])
}

/// The user, as a row names who saved it.
pub(crate) fn you() -> &'static str {
    tr("memory-you")
}

/// Who saved an imported memory.
pub(crate) fn imported() -> &'static str {
    tr("memory-imported")
}

/// Why the daemon refused a draft.
pub(crate) fn invalid(problem: DraftProblem) -> &'static str {
    match problem {
        DraftProblem::Name | DraftProblem::Description => tr("memory-failure-description"),
        DraftProblem::Text => tr("memory-failure-text"),
    }
}

/// Why the daemon refused: it was deleted or moved.
pub(crate) fn gone() -> &'static str {
    tr("memory-failure-gone")
}

/// Why the daemon refused: it holds a secret.
pub(crate) fn secret() -> &'static str {
    tr("memory-failure-secret")
}
