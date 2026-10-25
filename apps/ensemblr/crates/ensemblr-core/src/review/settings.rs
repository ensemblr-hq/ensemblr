//! The settings phase 10 reads, through every layer: committed `[git]`,
//! then `config.json`'s repository rules and defaults, then `app.git`
//! (Builder B; the guide's chapter 12, "Layering"; settings.schema.json
//! `git.*`, config.schema.json `appSettings.git.*`). None of them has a
//! personal layer.
use crate::config::RepoLayer;
use crate::layers::Layers;

/// `committed`, else the first of `config.json`'s layers that sets `key`,
/// else `app`.
fn layered(
    committed: Option<bool>,
    layers: &Layers<'_>,
    key: impl Fn(&RepoLayer) -> Option<bool>,
    app: bool,
) -> bool {
    committed
        .or_else(|| layers.user(key).map(|(value, _)| value))
        .unwrap_or(app)
}

/// Whether a merged Workspace is archived (default off). An agent's merge
/// never archives, whatever this says.
#[must_use]
pub fn archive_after_merge(layers: &Layers<'_>) -> bool {
    layered(
        layers.committed.git.archive_after_merge,
        layers,
        |layer| layer.archive_after_merge,
        layers.config.git.archive_after_merge,
    )
}

/// Whether the close-out fast-forwards the local Base branch (default on).
#[must_use]
pub fn update_base_after_merge(layers: &Layers<'_>) -> bool {
    layered(
        layers.committed.git.update_base_after_merge,
        layers,
        |layer| layer.update_base_after_merge,
        layers.config.git.update_base_after_merge,
    )
}

/// Whether Push branch sets the upstream when there is none (default on).
#[must_use]
pub fn set_upstream_on_push(layers: &Layers<'_>) -> bool {
    layered(
        layers.committed.git.set_upstream_on_push,
        layers,
        |layer| layer.set_upstream_on_push,
        layers.config.git.set_upstream_on_push,
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{archive_after_merge, set_upstream_on_push, update_base_after_merge};
    use crate::config::{RepoLayer, RepoRule, RuleMatch, UserConfig};
    use crate::layers::{Layers, PersonalSettings};
    use crate::settings::RepoSettings;

    fn layers<'a>(
        committed: &'a RepoSettings,
        personal: &'a PersonalSettings,
        config: &'a UserConfig,
    ) -> Layers<'a> {
        Layers {
            committed,
            personal,
            config,
            project_path: Path::new("/root/repos/api"),
        }
    }

    #[test]
    fn with_nothing_set_the_schemas_defaults_hold() {
        let (committed, personal, config) = Default::default();
        let layers = layers(&committed, &personal, &config);

        assert!(!archive_after_merge(&layers));
        assert!(update_base_after_merge(&layers));
        assert!(set_upstream_on_push(&layers));
    }

    #[test]
    fn committed_beats_a_rule_beats_the_defaults_beats_app_git() {
        let mut config = UserConfig::default();
        config.git.archive_after_merge = true;
        config.git.set_upstream_on_push = false;
        config.repository_defaults = RepoLayer {
            update_base_after_merge: Some(false),
            set_upstream_on_push: Some(true),
            ..RepoLayer::default()
        };
        config.repository_rules = vec![RepoRule {
            matches: RuleMatch::Path("api".to_owned()),
            settings: RepoLayer {
                update_base_after_merge: Some(true),
                ..RepoLayer::default()
            },
        }];
        let mut committed = RepoSettings::default();
        committed.git.archive_after_merge = Some(false);
        let personal = PersonalSettings::default();
        let layers = layers(&committed, &personal, &config);

        assert!(!archive_after_merge(&layers), "committed wins");
        assert!(update_base_after_merge(&layers), "the matching rule wins");
        assert!(
            set_upstream_on_push(&layers),
            "repositoryDefaults beat app.git"
        );
    }
}
