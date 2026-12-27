//! Pi's private Factory skill names and the public command mapping.

use std::path::Path;

use ensemblr_harness::{SessionError, SlashCommand, SpawnSettings};
use serde_json::Value;

/// Verified public-to-Pi command names from the installed skills listing.
pub(crate) type Aliases = Vec<(String, String)>;

/// Derives Pi's staged files from the `bundled` table, renaming only skill front matter.
/// Returns the same paths and owned contents, so sibling links retain their base directories.
#[must_use]
pub fn files<'a>(bundled: &[(&'a str, &str)]) -> Vec<(&'a str, String)> {
    bundled
        .iter()
        .map(|(path, text)| {
            let text = match *path {
                "skills/adopt/SKILL.md" => {
                    text.replacen("name: adopt\n", "name: factory-adopt\n", 1)
                }
                "skills/build/SKILL.md" => {
                    text.replacen("name: build\n", "name: factory-build\n", 1)
                }
                "skills/maintain/SKILL.md" => {
                    text.replacen("name: maintain\n", "name: factory-maintain\n", 1)
                }
                _ => (*text).to_owned(),
            };
            (*path, text)
        })
        .collect()
}

/// Replaces only the staged Factory commands in a listing from `answer`.
/// Returns public commands and verified public-to-Pi aliases for `settings`.
///
/// # Errors
///
/// Refuses a listing if a bundled skill is missing or a duplicate wins over its staged file.
pub(crate) fn commands(
    answer: &Value,
    settings: &SpawnSettings,
) -> Result<(Vec<SlashCommand>, Aliases), SessionError> {
    let mut commands = crate::options::commands(answer);
    let mut aliases = Vec::new();
    for plugin in &settings.skills {
        let manifest = std::fs::read_to_string(plugin.join(".claude-plugin/plugin.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        if manifest.as_ref().and_then(|value| value["name"].as_str()) != Some("factory") {
            continue;
        }
        for skill in ["adopt", "build", "maintain"] {
            let internal = format!("skill:factory-{skill}");
            let public = format!("factory:{skill}");
            let expected = plugin.join("skills").join(skill).join("SKILL.md");
            let listed = answer["commands"].as_array().and_then(|listed| {
                listed
                    .iter()
                    .find(|command| command["name"].as_str() == Some(&internal))
            });
            let path = listed
                .and_then(|command| command.pointer("/sourceInfo/path"))
                .and_then(Value::as_str);
            if path.map(Path::new) != Some(expected.as_path()) {
                return Err(SessionError::Refused(format!(
                    "Pi did not load the bundled Factory skill from {}",
                    expected.display()
                )));
            }
            if let Some(command) = commands.iter_mut().find(|command| command.name == internal) {
                command.name.clone_from(&public);
            }
            aliases.push((public, internal));
        }
    }
    Ok((commands, aliases))
}

/// Translates a complete initial public command in `text` using verified `aliases`.
/// Normalizes the separator for Pi, whose skill parser splits at a literal space.
pub(crate) fn message(text: &str, aliases: &[(String, String)]) -> String {
    let trimmed = text.trim_start();
    let token = trimmed.split_whitespace().next().unwrap_or_default();
    let Some((_, internal)) = aliases
        .iter()
        .find(|(public, _)| token == format!("/{public}"))
    else {
        return text.to_owned();
    };
    let rest = trimmed[token.len()..].trim_start();
    if rest.is_empty() {
        format!("/{internal}")
    } else {
        format!("/{internal} {rest}")
    }
}

/// Maps only verified bundled skills while leaving the user's same-named skills visible.
#[test]
fn factory_menu_preserves_user_build_and_maintain() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join(".claude-plugin")).unwrap();
    std::fs::write(
        root.path().join(".claude-plugin/plugin.json"),
        r#"{"name":"factory"}"#,
    )
    .unwrap();
    let settings = SpawnSettings {
        skills: vec![root.path().into()],
        ..SpawnSettings::new(root.path())
    };
    let mut listed = vec![
        serde_json::json!({"name":"skill:build","description":"User build"}),
        serde_json::json!({"name":"skill:maintain","description":"User maintain"}),
    ];
    for skill in ["adopt", "build", "maintain"] {
        listed.push(serde_json::json!({
            "name":format!("skill:factory-{skill}"),
            "description":"Bundled",
            "sourceInfo":{"path":root.path().join("skills").join(skill).join("SKILL.md")}
        }));
    }
    let (commands, aliases) = commands(&serde_json::json!({"commands":listed}), &settings).unwrap();
    assert_eq!(aliases.len(), 3);
    assert_eq!(
        commands
            .iter()
            .map(|command| command.name.as_str())
            .collect::<Vec<_>>(),
        [
            "skill:build",
            "skill:maintain",
            "factory:adopt",
            "factory:build",
            "factory:maintain"
        ]
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Exercises initial commands, whitespace-only arguments, and unrelated user skills.
    #[test]
    fn factory_messages_preserve_arguments_and_unknown_commands() {
        let aliases = vec![("factory:adopt".to_owned(), "skill:factory-adopt".to_owned())];
        assert_eq!(
            message("/factory:adopt\n\n<context>", &aliases),
            "/skill:factory-adopt <context>"
        );
        assert_eq!(message("/factory:adopt", &aliases), "/skill:factory-adopt");
        for text in [
            "/factory:x",
            "/factory:adopter",
            "/skill:build",
            "/maintain",
            "hello\n/factory:adopt",
        ] {
            assert_eq!(message(text, &aliases), text);
        }
    }

    /// Rejects a user skill that occupies an internal name before the bundled file.
    #[test]
    fn factory_collision_is_refused() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join(".claude-plugin")).unwrap();
        std::fs::write(
            root.path().join(".claude-plugin/plugin.json"),
            r#"{"name":"factory"}"#,
        )
        .unwrap();
        let settings = SpawnSettings {
            skills: vec![root.path().into()],
            ..SpawnSettings::new(root.path())
        };
        let answer = json!({"commands":[{"name":"skill:factory-adopt","sourceInfo":{"path":"/user/SKILL.md"}}]});
        assert!(commands(&answer, &settings).is_err());
    }
}
