//! The model catalogue (ADR 0110; Concierge ADR 0091, 0094): every model
//! the Ready Harnesses offer, grouped by provider, each with its reasoning
//! ladder. The app picks a model and never names a Harness; the daemon
//! finds the Harness from the model id.

use ensemblr_base::ThinkingLevel;
use serde::{Deserialize, Serialize};

use crate::session::HarnessId;

/// One model a Harness offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// The id a Session is opened with, as the Harness takes it: a Claude
    /// Code alias or `claude-*`, a bare Codex `gpt-*`, a Pi
    /// `<provider>/<id>`. Ids don't collide across Harnesses.
    pub id: String,
    /// The Harness that runs it.
    pub harness: HarnessId,
    /// Its provider, a code the app labels: `anthropic`, `openai`, or
    /// Pi's provider.
    pub provider: String,
    /// What the Harness calls it.
    pub display_name: String,
    /// The thinking levels it offers, quickest first; empty when it takes
    /// none.
    pub levels: Vec<ThinkingLevel>,
    /// The level it runs at when none is picked.
    pub default_level: Option<ThinkingLevel>,
    /// Its Harness opens on it by default.
    pub is_default: bool,
    /// Its context window in tokens, where the Harness says.
    pub context_window: Option<u64>,
}

/// The models of one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderGroup {
    /// The provider's code.
    pub provider: String,
    /// Its models, in the Harness's order.
    pub models: Vec<ModelEntry>,
}

/// Every model the Ready Harnesses offer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalogue {
    /// By provider: `anthropic`, then `openai`, then Pi's in its order.
    pub groups: Vec<ProviderGroup>,
}

/// The Harness that runs `model`: `<harness word>/<model>` names it
/// ([`crate::session::resolve`]), otherwise `catalogue` does. `None` for
/// an id found nowhere.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 6 step 0: Builder A implements")]
pub fn harness_for_model(model: &str, catalogue: &Catalogue) -> Option<HarnessId> {
    let _ = (model, catalogue);
    unimplemented!("phase 6, Builder A")
}
