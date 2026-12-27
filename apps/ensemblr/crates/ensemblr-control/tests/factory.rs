//! Integrity checks for the bundled Factory plugin and its configuration.

use std::{
    fs,
    path::{Component, Path},
};

use ensemblr_control::factory::FILES;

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
        if path.ends_with(".toml") {
            toml::from_str::<toml::Table>(&filled)
                .unwrap_or_else(|error| panic!("{path}: {error}"));
        } else if path.ends_with(".json") {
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
