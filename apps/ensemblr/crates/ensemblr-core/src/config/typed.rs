//! The `app` fields of [`UserConfig`] the daemon's other parts read, taken
//! from the resolved settings (phase 15 §2.1), so a managed lock reaches
//! them as it reaches the Settings window, and a field that didn't
//! validate is its default there too.

use ensemblr_base::ThinkingLevel;
use serde_json::Value;

use super::resolve::Resolved;
use super::spec::SettingId;
use super::{AppGit, BranchPrefixSource, MediaConfig, UserConfig};
use crate::followup::FollowUp;

/// `config` with its `app` fields from `resolved`.
pub(super) fn with_app(config: UserConfig, resolved: &[Resolved]) -> UserConfig {
    let values = Values(resolved);
    UserConfig {
        git: git(&values),
        follow_up: FollowUp::from_word(values.text(SettingId::FollowUpBehavior))
            .unwrap_or_default(),
        shared_memory: values.flag(SettingId::SharedMemory),
        default_model: values.named(SettingId::DefaultModel),
        default_thinking: values.thinking(SettingId::DefaultThinkingLevel),
        review_model: values.named(SettingId::ReviewModel),
        review_thinking: values.thinking(SettingId::ReviewThinkingLevel),
        text_generation_model: values.named(SettingId::TextGenerationModel),
        text_generation_thinking: values.thinking(SettingId::TextGenerationThinkingLevel),
        title_instructions: values.text(SettingId::TitleInstructions).to_owned(),
        media: MediaConfig {
            load_images_from_web: values.flag(SettingId::LoadImagesFromWeb),
        },
        ..config
    }
}

fn git(values: &Values<'_>) -> AppGit {
    AppGit {
        branch_prefix_source: match values.text(SettingId::BranchPrefixSource) {
            "custom" => BranchPrefixSource::Custom,
            "none" => BranchPrefixSource::None,
            _ => BranchPrefixSource::GithubUsername,
        },
        branch_prefix_custom: values.text(SettingId::BranchPrefixCustom).to_owned(),
        rename_workspace_on_branch: values.flag(SettingId::RenameWorkspaceOnBranch),
        delete_local_branch_on_archive: values.flag(SettingId::DeleteLocalBranchOnArchive),
        archive_after_merge: values.flag(SettingId::ArchiveAfterMerge),
        update_base_after_merge: values.flag(SettingId::UpdateBaseAfterMerge),
        set_upstream_on_push: values.flag(SettingId::SetUpstreamOnPush),
        co_author_ensemblr: values.flag(SettingId::CoAuthorEnsemblr),
    }
}

/// The resolved settings, by id. Each value validated, so its type is its
/// kind's.
struct Values<'a>(&'a [Resolved]);

impl Values<'_> {
    fn value(&self, id: SettingId) -> &Value {
        self.0
            .iter()
            .find(|resolved| resolved.id == id)
            .map_or(&Value::Null, |resolved| &resolved.value)
    }

    fn text(&self, id: SettingId) -> &str {
        self.value(id).as_str().unwrap_or_default()
    }

    fn flag(&self, id: SettingId) -> bool {
        self.value(id).as_bool().unwrap_or_default()
    }

    /// A model id; an empty one names none.
    fn named(&self, id: SettingId) -> Option<String> {
        self.value(id)
            .as_str()
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    }

    /// A thinking level Ensemblr offers; another, such as Pi's `off` or
    /// Codex's `ultra` (phase 6 Q5), reads as none: the schema allows any.
    fn thinking(&self, id: SettingId) -> Option<ThinkingLevel> {
        self.value(id).as_str().and_then(ThinkingLevel::from_word)
    }
}
