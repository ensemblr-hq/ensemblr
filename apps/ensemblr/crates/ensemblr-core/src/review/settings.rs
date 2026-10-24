//! The settings phase 10 reads, through every layer: committed `[git]`,
//! then `config.json`'s repository rules and defaults, then `app.git`
//! (Builder B; the guide's chapter 12, "Layering"; settings.schema.json
//! `git.*`, config.schema.json `appSettings.git.*`). None of them has a
//! personal layer.
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder B writes these; delete this with the last stub"
)]

use crate::layers::Layers;

/// Whether a merged Workspace is archived (default off). An agent's merge
/// never archives, whatever this says.
#[must_use]
pub fn archive_after_merge(layers: &Layers<'_>) -> bool {
    unimplemented!("{layers:?}")
}

/// Whether the close-out fast-forwards the local Base branch (default on).
#[must_use]
pub fn update_base_after_merge(layers: &Layers<'_>) -> bool {
    unimplemented!("{layers:?}")
}

/// Whether Push branch sets the upstream when there is none (default on).
#[must_use]
pub fn set_upstream_on_push(layers: &Layers<'_>) -> bool {
    unimplemented!("{layers:?}")
}
