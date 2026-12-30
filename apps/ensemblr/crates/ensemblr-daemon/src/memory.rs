//! The shared memory in the daemon. Only its switch so far.

use crate::shared::Shared;

/// Whether the user turned Shared memory on: its only reader.
///
/// Takes the daemon's `shared` state.
#[expect(
    dead_code,
    reason = "the launch that reads it comes with the next package"
)]
pub(crate) fn on(shared: &Shared) -> bool {
    shared.state.user_config().shared_memory
}
