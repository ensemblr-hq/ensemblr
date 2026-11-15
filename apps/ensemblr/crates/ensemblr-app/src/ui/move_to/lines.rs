//! What the Move dialog says about the Workspace and the target once they
//! have answered: what is busy, what the target can't run, how much moves
//! and what stays behind.

use ensemblr_ui::settings_parts::{alert, alert_of, note};
use ensemblr_ui::theme::hues;
use gpui::{AnyElement, App, IntoElement as _, ParentElement as _, Styled as _, div};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::Stage;
use crate::model::moving::Verdict;
use crate::strings::moving as words;

/// The dialog's lines for `stage`, under the list of targets.
pub(super) fn lines(stage: &Stage, machine: &str, cx: &App) -> AnyElement {
    match stage {
        Stage::Checking => h_flex()
            .gap_2()
            .items_center()
            .child(ensemblr_ui::status_mark::spinner(
                14.,
                cx.theme().muted_foreground,
            ))
            .child(note(words::checking(machine), cx))
            .into_any_element(),
        Stage::Failed(text) => alert(IconName::TriangleAlert, hues(cx).failed, text.clone(), cx),
        Stage::Checked(said) => checked(said, cx),
    }
}

fn checked(said: &Verdict, cx: &App) -> AnyElement {
    let hues = hues(cx);
    let mut column = v_flex().gap_2();
    if !said.busy.is_empty() {
        let body = v_flex()
            .gap_1()
            .child(
                div()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(words::BUSY_TITLE),
            )
            .children(said.busy.iter().map(|line| {
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(line.clone())
            }));
        column = column.child(alert_of(IconName::Info, hues.attention, body, cx));
    }
    if let Some(blocker) = &said.blocker {
        column = column.child(alert(
            IconName::TriangleAlert,
            hues.failed,
            blocker.clone(),
            cx,
        ));
    }
    column = column.children(
        said.warnings
            .iter()
            .map(|line| alert(IconName::TriangleAlert, hues.attention, line.clone(), cx)),
    );
    column = column.children(said.size.iter().map(|size| note(size.clone(), cx)));
    column.child(note(words::STAYS, cx)).into_any_element()
}
