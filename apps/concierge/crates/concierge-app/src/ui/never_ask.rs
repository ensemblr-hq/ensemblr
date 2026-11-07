//! The question before Never ask starts, wherever the Approval mode is
//! picked: the Task's header, an Automation's form and Settings' defaults.
//! "Use Never ask" goes ahead with the pick; Cancel, Escape or clicking away
//! leaves the mode as it was (ADR 0084).

use ensemblr_ui::dialog::{self, Size};
use gpui::{App, Window};

use crate::model::approval::NeverAskQuestion;

/// Asks `question`, and runs `on_use` when the user says yes.
pub(crate) fn confirm_never_ask(
    question: NeverAskQuestion,
    window: &mut Window,
    cx: &mut App,
    on_use: impl Fn(&mut App) + 'static,
) {
    let on_use = std::rc::Rc::new(on_use);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let on_use = on_use.clone();
        alert
            .confirm()
            .title(question.title)
            .description(question.detail)
            .ok_text(question.confirm)
            .on_ok(move |_, _, cx| {
                on_use(cx);
                true
            })
    });
}
