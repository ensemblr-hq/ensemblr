//! A code block in the agent's answer with the pointer over it, which
//! shows its "Copy code" in the header beside its language: the shared
//! Markdown draws it (`ensemblr_ui::markdown::Answer`), as in Concierge.
//! The `timeline-kinds` scene with the pointer on its TypeScript block,
//! at 1440×900 and 1280×800.

use super::super::Chromes;
use super::super::surface::Surface;
use super::timeline::kinds;

/// The scene's name, the start of each file's.
const NAME: &str = "timeline-code-hovered";

/// The council's 1440×900.
const AT_1440: [(&str, f32, f32); 1] = [("1440x900", 1440., 900.)];

/// The old 1280×800.
const AT_1280: [(&str, f32, f32); 1] = [("1280x800", 1280., 800.)];

/// The scene at each size, the pointer on the TypeScript block away from
/// its button, wherever that size puts it.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    vec![
        Surface {
            name: NAME,
            sizes: &AT_1440,
            chromes: Chromes::Both,
            build: kinds,
            act: Some(|d| d.hover_at(700., 290.)),
        },
        Surface {
            name: NAME,
            sizes: &AT_1280,
            chromes: Chromes::Both,
            build: kinds,
            act: Some(|d| d.hover_at(700., 150.)),
        },
    ]
}
