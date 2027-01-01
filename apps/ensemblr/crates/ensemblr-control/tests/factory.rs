//! Integrity checks for the bundled Factory plugin and its configuration.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::{
    fs,
    path::{Component, Path},
};

use ensemblr_control::factory::FILES;
use ensemblr_control::table::TOOLS;

/// Reads regular files below `directory`, relative to `root`, returning their paths and bytes.
/// Panics on unreadable entries, symlinks, or non-file entries.
fn disk_files(root: &Path, directory: &Path) -> Vec<(String, Vec<u8>)> {
    fs::read_dir(directory)
        .expect("asset directory is readable")
        .flat_map(|entry| {
            let entry = entry.expect("asset entry is readable");
            let path = entry.path();
            let kind = entry.file_type().expect("asset type is readable");
            assert!(!kind.is_symlink(), "symlink asset: {}", path.display());
            if kind.is_dir() {
                disk_files(root, &path)
            } else {
                assert!(kind.is_file(), "non-file asset: {}", path.display());
                vec![(
                    path.strip_prefix(root)
                        .expect("asset stays inside root")
                        .to_str()
                        .expect("UTF-8 asset path")
                        .replace('\\', "/"),
                    fs::read(&path).expect("asset is readable"),
                )]
            }
        })
        .collect()
}

/// Checks the public table against every on-disk asset, including dotfiles and empty files.
#[test]
fn factory_table_matches_disk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/factory");
    let mut disk = disk_files(&root, &root);
    disk.sort();
    assert!(FILES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    for (path, _) in FILES {
        assert!(
            !path.is_empty()
                && Path::new(path)
                    .components()
                    .all(|part| matches!(part, Component::Normal(_))),
            "unsafe asset path: {path}"
        );
    }
    let embedded: Vec<_> = FILES
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
        .collect();
    assert_eq!(embedded, disk);
}

/// Parses non-scaffold TOML and JSON, replacing the settings template's array placeholders.
#[test]
fn factory_configuration_parses() {
    for (path, text) in FILES {
        if path.starts_with("packs/") && path.contains("/files/") {
            continue;
        }
        let filled = text
            .replace("{{linear_teams}}", "[]")
            .replace("{{linear_projects}}", "[]")
            .replace("{{kaneo_projects}}", "[]");
        let extension = Path::new(path).extension();
        if extension.is_some_and(|kind| kind == "toml") {
            toml::from_str::<toml::Table>(&filled)
                .unwrap_or_else(|error| panic!("{path}: {error}"));
        } else if extension.is_some_and(|kind| kind == "json") {
            serde_json::from_str::<serde_json::Value>(&filled)
                .unwrap_or_else(|error| panic!("{path}: {error}"));
        }
    }
    let (_, manifest) = FILES
        .iter()
        .find(|(path, _)| *path == ".claude-plugin/plugin.json")
        .expect("Factory plugin manifest");
    let manifest: serde_json::Value = serde_json::from_str(manifest).expect("valid manifest");
    assert_eq!(manifest["name"], "factory");
    assert!(manifest.get("author").is_none());
}

/// Resolves `target` against the folder of `from`, or `None` when it leaves the plugin.
fn resolve(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

#[test]
fn every_relative_markdown_link_resolves_inside_the_plugin() {
    let mut checked = 0;
    for (path, text) in FILES {
        if Path::new(path).extension().is_none_or(|kind| kind != "md") {
            continue;
        }
        for target in text.split("](").skip(1) {
            let target = target.split(')').next().unwrap_or_default();
            let file = target.split('#').next().unwrap_or_default();
            if file.is_empty() || file.contains("://") {
                continue;
            }
            assert!(
                resolve(path, file)
                    .is_some_and(|found| FILES.iter().any(|(other, _)| *other == found)),
                "{path} links to {target}"
            );
            checked += 1;
        }
    }
    assert!(checked >= 20, "only {checked} links");
}

#[test]
fn the_text_depends_on_no_old_plugin_or_claude_variable() {
    for (path, text) in FILES {
        assert!(!text.contains("CLAUDE_PLUGIN_ROOT"), "{path}");
        assert!(
            !text.contains("/ensemblr-factory:") || *path == "skills/adopt/SKILL.md",
            "{path}"
        );
    }
}

#[test]
fn no_skill_starts_by_itself() {
    for name in ["adopt", "build", "maintain"] {
        let text = |path: String| {
            FILES
                .iter()
                .find(|(file, _)| *file == path)
                .map_or("", |(_, text)| *text)
        };
        let skill = text(format!("skills/{name}/SKILL.md"));
        let front = skill
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .map_or("", |(front, _)| front);
        assert!(
            front
                .lines()
                .any(|line| line == "disable-model-invocation: true"),
            "{name}"
        );
        assert_eq!(
            text(format!("skills/{name}/agents/openai.yaml")),
            "policy:\n  allow_implicit_invocation: false\n",
            "{name}"
        );
    }
}

#[test]
fn every_tool_the_text_names_exists() {
    for (path, text) in FILES {
        for rest in text.split("ensemblr_").skip(1) {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                .collect();
            if name.is_empty() {
                continue;
            }
            let name = format!("ensemblr_{name}");
            assert!(
                TOOLS.iter().any(|def| def.tool == Some(name.as_str())),
                "{path} names {name}"
            );
        }
    }
}

#[test]
fn the_settings_template_parses_with_the_settings_reader() {
    let (_, template) = FILES
        .iter()
        .find(|(path, _)| *path == "templates/repo/.ensemblr/settings.toml")
        .expect("settings template");
    let filled = template
        .replace("{{base_branch}}", "main")
        .replace("{{explore_marker}}", "Needs triage")
        .replace("{{implement_marker}}", "Ready for agent")
        .replace("{{linear_teams}}", "[\"WEB\"]")
        .replace("{{linear_projects}}", "[\"Website\"]")
        .replace("{{kaneo_projects}}", "[\"APP\"]");
    let parsed = ensemblr_core::settings::parse(&filled);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
}

#[test]
fn explore_closes_and_implement_does_not() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/factory");
    let skill = fs::read_to_string(root.join("skills/maintain/SKILL.md")).unwrap();
    assert!(skill.contains("`explore` alone may close one, as canceled or duplicate"));
    assert!(skill.contains("`implement` closes nothing."));
    assert!(skill.contains("`nothing left`"));
    let trackers = fs::read_to_string(root.join("skills/maintain/references/trackers.md")).unwrap();
    assert!(trackers.contains("Comment first, then close"));
    assert!(trackers.contains("duplicateOf"));
    for (path, bytes) in FILES {
        if !path.ends_with("trackers.md") && !path.ends_with("delivery.md") {
            assert!(!bytes.contains("gh issue close"), "{path}");
        }
    }
}

#[test]
fn delivery_catches_up_with_the_base_between_ci_and_ready() {
    let (_, delivery) = FILES
        .iter()
        .find(|(path, _)| *path == "references/delivery.md")
        .expect("the factory ships the delivery steps");
    let at = |text: &str| {
        delivery
            .find(text)
            .unwrap_or_else(|| panic!("{text:?} is missing"))
    };
    let steps = [
        at(
            "1. **Sync with base.** `git fetch origin <base>`. Behind: `git merge origin/<base>`, never a rebase",
        ),
        at("7. **CI watch and fix.**"),
        at(
            "8. **Catch up with base.** Once CI settles, green or red, `git fetch origin <base>` again.",
        ),
        at(
            "Behind: `git merge origin/<base>` and resolve conflicts as in step 1, then every local gate, a [delta review](#delta-review) of the conflict resolutions, push (step 5) and watch CI again (step 7)",
        ),
        at("When the pull request conflicts with its base, do this at once"),
        at(
            "After 2 of these rounds, a base that only moved is left alone and the report says so; a conflict is still resolved.",
        ),
        at(
            "The run's final report names every merge of the base, step 1's included, and how each conflict was resolved.",
        ),
        at("9. **Ready.**"),
        at("10. **Tracker.**"),
        at("11. **Board.**"),
        at("## Delta review"),
        at("`git show --remerge-diff <merge>`"),
        at("the approval and verdicts its first parent had carry over to the merge commit"),
    ];
    assert!(steps.is_sorted(), "{steps:?}");
}

#[test]
fn adopt_names_both_automation_pages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/factory");
    let skill = fs::read_to_string(root.join("skills/adopt/SKILL.md")).unwrap();
    assert!(skill.contains("Settings → You → Automations"));
    assert!(skill.contains("Settings → Repository → Automations"));
    assert!(!skill.contains("Environments"));
}
