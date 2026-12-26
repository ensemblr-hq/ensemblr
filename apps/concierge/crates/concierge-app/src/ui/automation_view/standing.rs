//! What the header's tag says about a saved Automation.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::ParentElement as _;
use gpui_component::Sizable as _;
use gpui_component::tag::Tag;

use crate::model::automations::DISABLED;
use crate::words::msg;

/// The header's tag for a saved Automation, from whether it is `enabled` and,
/// when it is, whether it is `armed`.
pub(super) fn standing_tag(enabled: bool, armed: bool) -> Tag {
    match (enabled, armed) {
        (false, _) => Tag::secondary().child(DISABLED),
        (true, true) => Tag::success()
            .outline()
            .child(msg("automations-standing-listening")),
        (true, false) => Tag::secondary().child(msg("automations-standing-not-listening")),
    }
    .xsmall()
    .text_small()
    .rounded_full()
}
