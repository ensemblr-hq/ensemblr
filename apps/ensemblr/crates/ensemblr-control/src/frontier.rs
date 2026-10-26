//! The frontier tier (phase 12's §3.8 and Q19; Builder B): a named
//! frontier model confirms with the user once per Workspace and model for
//! the daemon's run, and a default never picks one. Classified from the
//! catalogue row's id and display name, never the bare id alone.

/// Whether the model `id`, shown as `display`, is of the frontier tier.
/// Step 0: none is.
#[must_use]
pub fn is_frontier(id: &str, display: Option<&str>) -> bool {
    let _ = (id, display);
    false
}
