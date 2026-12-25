//! The question before Never ask starts, wherever the Approval mode is
//! picked: the Task's header, an Automation's form and Settings' defaults.
//! "Use Never ask" goes ahead with the pick; Cancel, Escape or clicking away
//! leaves the mode as it was (ADR 0084).

use ensemblr_ui::dialog::{self, Question};
use gpui::{App, Window};
use gpui_component::button::ButtonVariant;

use crate::model::approval::NeverAskQuestion;

/// Asks `question`, and runs `on_use` when the user says yes.
pub(crate) fn confirm_never_ask(
    question: NeverAskQuestion,
    window: &mut Window,
    cx: &mut App,
    on_use: impl FnOnce(&mut App) + 'static,
) {
    dialog::confirm(
        Question {
            title: question.title.into(),
            description: question.detail.into(),
            ok: question.confirm.into(),
            variant: ButtonVariant::Primary,
        },
        on_use,
        window,
        cx,
    );
}
