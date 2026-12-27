//! Pi's private Factory skill names and the public command mapping.

use std::path::Path;

use ensemblr_harness::{SlashCommand, SpawnSettings, factory_command, factory_files};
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

/// Replaces the staged Factory commands in a listing from `answer`.
/// Returns public commands and verified public-to-Pi aliases for `settings`.
///
/// A bundled skill that Pi didn't load from its staged file, because it is
/// missing, unreadable or shadowed by a skill of the user's, gets no alias
/// and a warning; the Session starts all the same.
pub(crate) fn commands(answer: &Value, settings: &SpawnSettings) -> (Vec<SlashCommand>, Aliases) {
    let mut commands = crate::options::commands(answer);
    let mut aliases = Vec::new();
    for (public, expected) in factory_files(&settings.skills) {
        let internal = format!("skill:{}", public.replace(':', "-"));
        let path = answer["commands"]
            .as_array()
            .and_then(|listed| {
                listed
                    .iter()
                    .find(|command| command["name"].as_str() == Some(&internal))
            })
            .and_then(|command| command.pointer("/sourceInfo/path"))
            .and_then(Value::as_str);
        if path.map(Path::new) != Some(expected.as_path()) {
            tracing::warn!(
                command = %public,
                expected = %expected.display(),
                "Pi did not load the bundled Factory skill"
            );
            continue;
        }
        if let Some(command) = commands.iter_mut().find(|command| command.name == internal) {
            command.name.clone_from(&public);
        }
        aliases.push((public, internal));
    }
    (commands, aliases)
}

/// The Factory command `text` opens with that has no verified alias in
/// `aliases`, so Pi can't be sent it.
pub(crate) fn unavailable<'a>(text: &'a str, aliases: &[(String, String)]) -> Option<&'a str> {
    factory_command(text).filter(|command| !aliases.iter().any(|(public, _)| public == command))
}

/// Translates the command opening `text` for Pi: a Factory command takes its
/// name from the verified `aliases`, and a command in `listed` gets the
/// literal space Pi splits a command's name at. Other text stays as written.
pub(crate) fn message(text: &str, aliases: &[(String, String)], listed: &[String]) -> String {
    let trimmed = text.trim_start();
    let token = trimmed.split_whitespace().next().unwrap_or_default();
    let Some(typed) = token.strip_prefix('/') else {
        return text.to_owned();
    };
    let alias = aliases.iter().find(|(public, _)| public == typed);
    let Some(name) = alias
        .map(|(_, internal)| internal.as_str())
        .or_else(|| listed.iter().any(|known| known == typed).then_some(typed))
    else {
        return text.to_owned();
    };
    let rest = trimmed.strip_prefix(token).unwrap_or_default().trim_start();
    if rest.is_empty() {
        format!("/{name}")
    } else {
        format!("/{name} {rest}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Returns a folder holding the Factory manifest, and settings that stage it.
    fn staged() -> (tempfile::TempDir, SpawnSettings) {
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
        (root, settings)
    }

    /// Returns Pi's listing entry for the staged `skill` below `root`.
    fn entry(root: &Path, skill: &str) -> Value {
        json!({
            "name": format!("skill:factory-{skill}"),
            "description": "Bundled",
            "sourceInfo": {"path": root.join("skills").join(skill).join("SKILL.md")}
        })
    }

    #[test]
    fn factory_menu_preserves_user_build_and_maintain() {
        let (root, settings) = staged();
        let mut listed = vec![
            json!({"name":"skill:build","description":"User build"}),
            json!({"name":"skill:maintain","description":"User maintain"}),
        ];
        listed.extend(["adopt", "build", "maintain"].map(|skill| entry(root.path(), skill)));
        let (commands, aliases) = commands(&json!({"commands":listed}), &settings);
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

    #[test]
    fn a_shadowed_or_missing_factory_skill_keeps_the_others() {
        let (root, settings) = staged();
        let answer = json!({"commands":[
            {"name":"skill:factory-adopt","sourceInfo":{"path":"/user/SKILL.md"}},
            entry(root.path(), "build"),
        ]});
        let (commands, aliases) = commands(&answer, &settings);
        assert_eq!(
            aliases,
            [("factory:build".to_owned(), "skill:factory-build".to_owned())]
        );
        assert_eq!(
            commands
                .iter()
                .map(|command| command.name.as_str())
                .collect::<Vec<_>>(),
            ["skill:factory-adopt", "factory:build"]
        );
        assert_eq!(
            unavailable("/factory:adopt x", &aliases),
            Some("factory:adopt")
        );
        assert_eq!(
            unavailable("/factory:maintain", &aliases),
            Some("factory:maintain")
        );
        assert_eq!(unavailable("/factory:build", &aliases), None);
        assert_eq!(unavailable("/skill:factory-adopt", &aliases), None);
    }

    #[test]
    fn factory_messages_preserve_arguments_and_unknown_commands() {
        let aliases = vec![("factory:adopt".to_owned(), "skill:factory-adopt".to_owned())];
        let listed = vec!["factory:adopt".to_owned(), "skill:review".to_owned()];
        assert_eq!(
            message("/factory:adopt\n\n<context>", &aliases, &listed),
            "/skill:factory-adopt <context>"
        );
        assert_eq!(
            message("/factory:adopt", &aliases, &listed),
            "/skill:factory-adopt"
        );
        assert_eq!(
            message("/skill:review\n\n<context>", &aliases, &listed),
            "/skill:review <context>"
        );
        for text in [
            "/factory:x",
            "/factory:adopter",
            "/skill:build\nnow",
            "/maintain",
            "/usr/bin/x\nfails",
            "hello\n/factory:adopt",
        ] {
            assert_eq!(message(text, &aliases, &listed), text);
        }
    }
}
