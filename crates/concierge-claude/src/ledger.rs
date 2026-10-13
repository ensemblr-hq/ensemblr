//! A way for the daemon to learn which process groups it started are
//! running, so the next daemon can find the ones this one leaves behind.

use std::fmt::{self, Debug};

/// Told of every process group of its own that the daemon starts for a
/// Task: each `claude`, and each Connector's program it runs on the host.
///
/// Both run in a group of their own, which is what stops what they started
/// along with them. When the daemon dies, a launchd agent takes only its own
/// group down, and a Seatbelt sandbox has nothing like bubblewrap's
/// `--die-with-parent`, so the group outlives it. Whoever implements this
/// writes the groups down where the next daemon reads them.
pub trait GroupLedger: Send + Sync + Debug {
    /// A process started in the group `group`, its leader's pid.
    ///
    /// The returned [`Registration`] is dropped once the process has been
    /// reaped, or whatever owns it dropped, whichever comes first: it is
    /// where the entry goes away.
    fn started(&self, group: u32) -> Registration;
}

/// What a [`GroupLedger`] keeps for one running group; dropping it takes
/// the group off the ledger.
pub struct Registration {
    /// Only held, for its drop.
    _held: Box<dyn Send + Sync>,
}

impl Registration {
    /// A registration that lasts as long as `held`, whose drop takes the
    /// group off the ledger.
    #[must_use]
    pub fn new(held: impl Send + Sync + 'static) -> Self {
        Self {
            _held: Box::new(held),
        }
    }
}

impl Debug for Registration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registration").finish_non_exhaustive()
    }
}
