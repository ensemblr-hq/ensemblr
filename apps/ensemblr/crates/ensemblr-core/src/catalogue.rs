//! The model catalogue (ADR 0110; Concierge ADR 0091, 0094): every model
//! the Ready Harnesses offer, grouped by provider, each with its reasoning
//! ladder. The app picks a model and never names a Harness; the daemon
//! finds the Harness from the model id.

use ensemblr_base::ThinkingLevel;
use serde::{Deserialize, Serialize};

use crate::session::{HarnessId, resolve};

/// One model a Harness offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelEntry {
    /// The id a Session is opened with, as the Harness takes it: a Claude
    /// Code alias or `claude-*`, a bare Codex `gpt-*`, a Pi
    /// `<provider>/<id>`. Ids don't collide across Harnesses.
    pub id: String,
    /// The Harness that runs it.
    pub harness: HarnessId,
    /// Its provider, a code the app labels: `anthropic`, `openai`, `meta`,
    /// or Pi's provider.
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
    /// By provider: `anthropic`, then `openai`, then `meta`, then Pi's in its
    /// order.
    pub groups: Vec<ProviderGroup>,
}

/// The Harness that runs `model`: `<harness word>/<model>` names it
/// ([`crate::session::resolve`]), otherwise `catalogue` does. `None` for
/// an id found nowhere.
#[must_use]
pub fn harness_for_model(model: &str, catalogue: &Catalogue) -> Option<HarnessId> {
    resolve(model).map(|(harness, _)| harness).or_else(|| {
        catalogue
            .groups
            .iter()
            .flat_map(|group| &group.models)
            .find(|entry| entry.id == model)
            .map(|entry| entry.harness)
    })
}

impl Catalogue {
    /// `models` grouped by provider: `anthropic`, then `openai`, then
    /// `meta`, then the others in the order they first come; each group's models in the
    /// order they come.
    #[must_use]
    pub fn of(models: impl IntoIterator<Item = ModelEntry>) -> Self {
        let mut groups: Vec<ProviderGroup> = Vec::new();
        for entry in models {
            match groups
                .iter_mut()
                .find(|group| group.provider == entry.provider)
            {
                Some(group) => group.models.push(entry),
                None => groups.push(ProviderGroup {
                    provider: entry.provider.clone(),
                    models: vec![entry],
                }),
            }
        }
        groups.sort_by_key(|group| rank(&group.provider));
        Self { groups }
    }
}

/// Where a provider's group goes: Claude Code's, then Codex's, then Muse
/// Code's, then Pi's.
fn rank(provider: &str) -> u8 {
    match provider {
        ANTHROPIC => 0,
        OPENAI => 1,
        META => 2,
        _ => 3,
    }
}

/// The provider of Claude Code's models.
pub const ANTHROPIC: &str = "anthropic";

/// The provider of Codex's models.
pub const OPENAI: &str = "openai";

/// The provider of Muse Code's models.
pub const META: &str = "meta";

#[cfg(test)]
mod tests {
    use super::{Catalogue, ModelEntry, harness_for_model};
    use crate::session::HarnessId;

    /// Returns a bare [`ModelEntry`] of `harness` and `provider`, shown by
    /// its `id`.
    fn entry(id: &str, harness: HarnessId, provider: &str) -> ModelEntry {
        crate::text_generation::tests::entry(id, harness, provider, id)
    }

    fn catalogue() -> Catalogue {
        Catalogue::of([
            entry("mistral/devstral", HarnessId::Pi, "mistral"),
            entry("gpt-6", HarnessId::Codex, "openai"),
            entry("openai/gpt-6", HarnessId::Pi, "openai"),
            entry("opus", HarnessId::ClaudeCode, "anthropic"),
            entry("mistral/glm", HarnessId::Pi, "mistral"),
        ])
    }

    #[test]
    fn models_group_by_provider_claude_codes_first_then_codexs() {
        let catalogue = catalogue();

        let groups: Vec<(&str, Vec<&str>)> = catalogue
            .groups
            .iter()
            .map(|group| {
                let ids = group.models.iter().map(|m| m.id.as_str()).collect();
                (group.provider.as_str(), ids)
            })
            .collect();
        assert_eq!(
            groups,
            [
                ("anthropic", vec!["opus"]),
                ("openai", vec!["gpt-6", "openai/gpt-6"]),
                ("mistral", vec!["mistral/devstral", "mistral/glm"]),
            ]
        );
    }

    #[test]
    fn a_model_names_its_harness_by_prefix_or_through_the_catalogue() {
        let catalogue = catalogue();

        assert_eq!(
            harness_for_model("gpt-6", &catalogue),
            Some(HarnessId::Codex)
        );
        assert_eq!(
            harness_for_model("openai/gpt-6", &catalogue),
            Some(HarnessId::Pi)
        );
        assert_eq!(
            harness_for_model("fake/mix-a", &catalogue),
            Some(HarnessId::Fake)
        );
        assert_eq!(harness_for_model("gpt-unknown", &catalogue), None);
    }
}
