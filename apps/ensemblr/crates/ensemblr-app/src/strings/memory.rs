//! Settings › Memory's words (ADR 0318): the list, its rows and its dialogs.

use ensemblr_core::memory::{DraftProblem, MemoryKind};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// The daemon that keeps the memories doesn't answer.
pub(crate) const UNANSWERED: Msg = msg("memory-unanswered");
/// Over the list, or in place of an empty one, while the switch is off.
pub(crate) const OFF: Msg = msg("memory-off");
/// Adds a memory.
pub(crate) const ADD: Msg = msg("memory-add");
/// The Add dialog's title.
pub(crate) const ADD_TITLE: Msg = msg("memory-add-title");
/// The Edit dialog's title.
pub(crate) const EDIT_TITLE: Msg = msg("memory-edit-title");
/// The Add and Edit dialogs' button.
pub(crate) const SAVE: Msg = msg("memory-save");
/// The name's label.
pub(crate) const NAME: Msg = msg("memory-name");
/// The type's label.
pub(crate) const TYPE: Msg = msg("memory-type");
/// The description's label.
pub(crate) const DESCRIPTION: Msg = msg("memory-description");
/// What the empty description field shows.
pub(crate) const DESCRIPTION_HINT: Msg = msg("memory-description-hint");
/// The text's label.
pub(crate) const TEXT: Msg = msg("memory-text");
/// What the empty text field shows.
pub(crate) const TEXT_HINT: Msg = msg("memory-text-hint");
/// The label of where a memory applies.
pub(crate) const PLACE: Msg = msg("memory-place");
/// The place that is every repository, and its group's title.
pub(crate) const ALL: Msg = msg("memory-all");
/// What a page says with nothing remembered there.
pub(crate) const EMPTY: Msg = msg("memory-empty");
/// What the list says before the daemon answers.
pub(crate) const LOADING: Msg = msg("memory-loading");
/// The row and dialog of what no repository page shows.
pub(crate) const UNSORTED: Msg = msg("memory-unsorted");
/// Why sorting them is optional.
pub(crate) const UNSORTED_LINE: Msg = msg("memory-unsorted-line");
/// The name of a Project that is no longer here.
pub(crate) const REMOVED_PROJECT: Msg = msg("memory-removed-project");
/// Edits a memory.
pub(crate) const EDIT: Msg = msg("memory-edit");
/// Moves a memory, or a folder's.
pub(crate) const MOVE: Msg = msg("memory-move");
/// Deletes a memory.
pub(crate) const DELETE: Msg = msg("memory-delete");
/// The delete question's title.
pub(crate) const DELETE_TITLE: Msg = msg("memory-delete-title");
/// The Move dialog's button.
pub(crate) const MOVE_BUTTON: Msg = msg("memory-move-button");
/// What the Move dialog's picker shows before a choice.
pub(crate) const CHOOSE: Msg = msg("memory-choose");

/// A memory's type.
pub(crate) fn kind(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::User => tr("memory-kind-user"),
        MemoryKind::Feedback => tr("memory-kind-feedback"),
        MemoryKind::Project => tr("memory-kind-project"),
        MemoryKind::Reference => tr("memory-kind-reference"),
    }
}

/// The Move dialog's title for `count` memories.
pub(crate) fn move_title(count: usize) -> String {
    tr_with("memory-move-title", &[("count", count.into())])
}

/// What a screen reader calls a row's menu, about the memory `name`.
pub(crate) fn actions_for(name: &str) -> String {
    tr_with("memory-actions-for", &[("name", name.into())])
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

/// A row's tooltip: its type, then who saved it.
pub(crate) fn row_line(kind: &str, by: &str) -> String {
    tr_with(
        "memory-row-line",
        &[("kind", kind.into()), ("by", by.into())],
    )
}

/// Why the daemon refused a draft.
pub(crate) fn invalid(problem: DraftProblem) -> &'static str {
    match problem {
        DraftProblem::Name => tr("memory-failure-name"),
        DraftProblem::Description => tr("memory-failure-description"),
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
