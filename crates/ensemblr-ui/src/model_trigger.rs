//! The composer's model control, the same in both apps: the Harness's
//! mark, then the model, then its thinking level after a dot ("Opus 5.5 ·
//! High"), with a caret. It opens [`crate::model_picker`]; the caller adds
//! the tooltip, the loading state and what a click opens.

use gpui::prelude::FluentBuilder as _;
use gpui::{ElementId, SharedString};
use gpui_component::button::{Button, ButtonVariants as _};

use crate::harness_mark::Mark;

/// The control: a ghost button with `mark`, `label` and a caret.
#[must_use]
pub fn model_trigger(
    id: impl Into<ElementId>,
    mark: Option<Mark>,
    label: impl Into<SharedString>,
) -> Button {
    Button::new(id)
        .ghost()
        .when_some(mark, |button, mark| button.icon(mark.icon()))
        .label(label)
        .dropdown_caret(true)
}

/// What the control says: `model`, then `level` after a dot when there is
/// one, as in "Opus 5.5 · High".
#[must_use]
pub fn trigger_label(model: &str, level: Option<&str>) -> String {
    match level {
        Some(level) => format!("{model} · {level}"),
        None => model.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::trigger_label;

    #[test]
    fn the_label_is_the_model_then_its_level_after_a_dot() {
        assert_eq!(trigger_label("Opus 5.5", Some("High")), "Opus 5.5 · High");
        assert_eq!(trigger_label("GPT-6", None), "GPT-6");
    }
}
