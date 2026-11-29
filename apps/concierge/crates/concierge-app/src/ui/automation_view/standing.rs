//! What the header's tag says about a saved Automation.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::ParentElement as _;
use gpui_component::Sizable as _;
use gpui_component::tag::Tag;

use crate::model::automations::DISABLED;
use crate::words::msg;

/// What the header's tag says about a saved Automation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Standing {
    Armed,
    NotArmed,
    Disabled,
}

impl Standing {
    pub(super) const fn of(enabled: bool, armed: bool) -> Self {
        match (enabled, armed) {
            (false, _) => Self::Disabled,
            (true, true) => Self::Armed,
            (true, false) => Self::NotArmed,
        }
    }

    pub(super) fn tag(self) -> Tag {
        match self {
            Self::Armed => Tag::success()
                .outline()
                .child(msg("automations-standing-listening")),
            Self::NotArmed => Tag::secondary().child(msg("automations-standing-not-listening")),
            Self::Disabled => Tag::secondary().child(DISABLED),
        }
        .xsmall()
        .text_small()
        .rounded_full()
    }
}
