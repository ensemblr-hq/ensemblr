//! A code block in the agent's answer with the pointer over it, which
//! shows its "Copy code" in the header beside its language: the shared
//! Markdown draws it (`ensemblr_ui::markdown::Answer`), as in Concierge.
//! The `timeline-kinds` scene with the pointer on its TypeScript block,
//! at every size.

use ensemblr_ui::snapshots::SIZES;

use super::super::Chromes;
use super::super::surface::Surface;
use super::timeline::kinds;

/// The scene: the pointer on the TypeScript block's header, away from its
/// button, and that block's "Copy code" the one it shows.
pub(in crate::ui::snapshots) fn surfaces() -> Vec<Surface> {
    vec![Surface {
        name: "timeline-code-hovered",
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: kinds,
        act: Some(|d| {
            // The smallest window may hold the block below the fold.
            d.scroll_into_view("code-block-ts", "chat-timeline");
            d.hover("code-block-ts");
            d.find("copy-code-ts");
        }),
    }]
}
