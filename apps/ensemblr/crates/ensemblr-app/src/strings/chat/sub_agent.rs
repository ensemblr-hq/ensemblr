//! A sub-agent's chat tab: the read-only strip in its composer's place,
//! and why the composer's commands don't run there.

/// The strip's button.
pub(crate) const PROMOTE: &str = "Promote to Orchestrator";

/// Its tooltip.
pub(crate) const PROMOTE_TOOLTIP: &str = "Gives this sub-agent a composer. A turn that runs stops, \
    it carries on as an Orchestrator with your next message, and the agent that started it stops \
    steering it.";

/// Between the model and the context gauge.
pub(crate) const BETWEEN: &str = "·";

/// Why a composer command doesn't run on a sub-agent's tab.
pub(crate) const NO_COMPOSER: &str =
    "Another agent steers this one. Promote it to an Orchestrator to message it.";
