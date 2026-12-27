//! Ensemblr's bundled Factory commands: what a message names, and the
//! `SKILL.md` a staged plugin holds for each (ADR 0284).

use std::path::{Path, PathBuf};

/// The bundled skills, each run as `/factory:<skill>`.
const SKILLS: [&str; 3] = ["adopt", "build", "maintain"];

/// The bundled command `text` opens with, such as `factory:build`, without
/// its slash; `None` for any other text.
#[must_use]
pub fn factory_command(text: &str) -> Option<&str> {
    let command = text.split_whitespace().next()?.strip_prefix('/')?;
    let skill = command.strip_prefix("factory:")?;
    SKILLS.contains(&skill).then_some(command)
}

/// Each bundled command with the `SKILL.md` it must load, from the plugins
/// among `plugins` whose manifest names them `factory`. Empty when none does,
/// as when staging failed.
#[must_use]
pub fn factory_files(plugins: &[PathBuf]) -> Vec<(String, PathBuf)> {
    plugins
        .iter()
        .filter(|plugin| is_factory(plugin))
        .flat_map(|plugin| {
            SKILLS.map(|skill| {
                let file = plugin.join("skills").join(skill).join("SKILL.md");
                (format!("factory:{skill}"), file)
            })
        })
        .collect()
}

/// Whether the manifest of the plugin in `directory` names it `factory`.
fn is_factory(directory: &Path) -> bool {
    std::fs::read_to_string(directory.join(".claude-plugin/plugin.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .is_some_and(|manifest| {
            manifest.get("name").and_then(|name| name.as_str()) == Some("factory")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_opening_bundled_command_is_one() {
        for (text, command) in [
            ("/factory:build", Some("factory:build")),
            (
                "  /factory:maintain implement\nnow",
                Some("factory:maintain"),
            ),
            ("/factory:builder", None),
            ("/factory:", None),
            ("/build", None),
            ("run /factory:build", None),
            ("", None),
        ] {
            assert_eq!(factory_command(text), command, "{text:?}");
        }
    }

    #[test]
    fn only_a_plugin_named_factory_holds_the_files() {
        let root = tempfile::tempdir().unwrap();
        let plugins = vec![root.path().to_path_buf()];
        assert_eq!(factory_files(&plugins), []);
        std::fs::create_dir(root.path().join(".claude-plugin")).unwrap();
        std::fs::write(
            root.path().join(".claude-plugin/plugin.json"),
            r#"{"name":"factory"}"#,
        )
        .unwrap();
        let files = factory_files(&plugins);
        assert_eq!(files.len(), 3);
        assert_eq!(
            files[1],
            (
                "factory:build".to_owned(),
                root.path().join("skills/build/SKILL.md")
            )
        );
    }
}
