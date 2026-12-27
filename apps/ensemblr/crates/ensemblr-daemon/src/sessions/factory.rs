//! Factory's command descriptors, read from the bundled skill front matter.

use ensemblr_protocol::SlashCommandInfo;

/// Returns the bundled names and descriptions from their one-line skill front matter.
fn descriptors() -> Vec<SlashCommandInfo> {
    ensemblr_control::factory::FILES
        .iter()
        .filter(|(path, _)| path.starts_with("skills/") && path.ends_with("/SKILL.md"))
        .filter_map(|(_, text)| {
            let front = text.strip_prefix("---\n")?;
            let (front, _) = front.split_once("\n---")?;
            let field = |key: &str| front.lines().find_map(|line| line.strip_prefix(key));
            Some(SlashCommandInfo {
                name: format!("factory:{}", field("name: ")?),
                description: field("description: ")?.to_owned(),
            })
        })
        .collect()
}

/// Merges bundled descriptors into `commands` once per exact name, preferring bundled descriptions.
pub(crate) fn merge(commands: Vec<SlashCommandInfo>) -> Vec<SlashCommandInfo> {
    let bundled = descriptors();
    let retained: Vec<_> = commands
        .into_iter()
        .filter(|command| !bundled.iter().any(|known| known.name == command.name))
        .collect();
    retained.into_iter().chain(bundled).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks the three public descriptors survive empty, live and restored lists without duplicates.
    #[test]
    fn factory_menu_is_available_before_and_after_launch() {
        let bundled = merge(Vec::new());
        assert_eq!(bundled.len(), 3);
        for name in ["factory:adopt", "factory:build", "factory:maintain"] {
            assert!(
                bundled
                    .iter()
                    .any(|command| command.name == name && !command.description.is_empty())
            );
        }
        let live = vec![SlashCommandInfo {
            name: "factory:build".into(),
            description: String::new(),
        }];
        assert_eq!(merge(live), bundled);
        assert_eq!(merge(bundled.clone()), bundled);
    }

    /// Exercises the draft command endpoint on all Harnesses before and after a live catalogue arrives.
    #[tokio::test]
    async fn factory_draft_commands_survive_a_live_catalogue() {
        use ensemblr_core::{HarnessId, WorkspaceId, paths::Places};
        use ensemblr_protocol::{ChatTabRequest, ChatTabResponse, Response};

        let root = tempfile::tempdir().unwrap();
        let shared = crate::shared::Shared::open(crate::config::Config {
            harnesses: false,
            ..crate::config::Config::new(Places::under(root.path())).without_file_watching()
        })
        .unwrap();
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
        for harness in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
            for live in [false, true] {
                if live {
                    shared.sessions.harnesses.listed(
                        workspace,
                        harness,
                        &[
                            SlashCommandInfo {
                                name: "review".into(),
                                description: "User review".into(),
                            },
                            SlashCommandInfo {
                                name: "factory:build".into(),
                                description: String::new(),
                            },
                        ],
                    );
                }
                let response = crate::chat_tab::handle(
                    &shared,
                    ChatTabRequest::ListCommands {
                        workspace,
                        harness: Some(harness),
                    },
                )
                .await
                .unwrap();
                let Response::ChatTab(ChatTabResponse::Commands { commands }) = response else {
                    panic!("command list")
                };
                for bundled in descriptors() {
                    assert_eq!(
                        commands
                            .iter()
                            .filter(|command| command.name == bundled.name)
                            .collect::<Vec<_>>(),
                        vec![&bundled]
                    );
                }
                assert_eq!(
                    commands.iter().any(|command| command.name == "review"),
                    live
                );
            }
        }
        shared.close();
    }
}
