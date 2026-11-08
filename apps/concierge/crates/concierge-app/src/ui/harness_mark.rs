//! The marks of the programs a Task runs on (ADR 0087, ADR 0089), drawn
//! by `ensemblr_ui::harness_mark`, which Ensemblr shares: Claude's and
//! Codex's in their brands' colours, Pi's in the text colour around it.

use concierge_core::Harness;
use gpui_component::Icon;

use crate::model::picker::mark;

/// `harness`'s mark, in its brand's colour.
pub(crate) fn harness_mark(harness: Harness) -> Icon {
    mark(harness).icon()
}

#[cfg(test)]
mod tests {
    use concierge_core::Harness;
    use gpui::AssetSource as _;

    use crate::model::picker::mark;
    use crate::ui::assets::Assets;

    #[test]
    fn every_harness_has_a_mark_the_app_bundles() {
        for harness in Harness::ALL {
            let path = mark(harness).path();
            assert!(Assets.load(path).unwrap().is_some(), "{path}");
        }
    }
}
