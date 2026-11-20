//! A code block in the agent's answer with the pointer over it, which
//! shows its "Copy code" in the header beside its language: the shared
//! Markdown draws it (`ensemblr_ui::markdown::Answer`), as in Concierge.
//! The `timeline-kinds` scene with the pointer on its TypeScript block,
//! at 1440×900 and 1280×800.

use super::super::Chromes;
use super::super::surface::Surface;
use super::timeline::kinds;

/// The council's 1440×900 and the old 1280×800.
const SIZES: [(&str, f32, f32); 2] = [("1440x900", 1440., 900.), ("1280x800", 1280., 800.)];

/// The scene: the pointer on the TypeScript block's header, away from its
/// button, and that block's "Copy code" the one it shows.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    vec![Surface {
        name: "timeline-code-hovered",
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: kinds,
        act: Some(|d| {
            d.hover("code-block-ts");
            d.find("copy-code-ts");
        }),
    }]
}
