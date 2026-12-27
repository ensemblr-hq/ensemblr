//! Lists bundled Factory commands against the installed Harness without a model turn.
#![expect(
    clippy::unwrap_used,
    reason = "live test helpers fail immediately when staging cannot read or write an asset"
)]

use ensemblr_harness::SpawnSettings;
use std::path::Path;
use std::time::Duration;

/// Proves the installed Harness lists all three explicitly invoked Factory skills.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "requires the installed, signed-in Harness; sends no model turn"]
async fn installed_factory_commands_without_a_model_turn() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/ensemblr/crates/ensemblr-control/assets/factory")
        .canonicalize()
        .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let settings = SpawnSettings {
        skills: vec![
            source.parent().unwrap().join("plugin"),
            stage_pi(&source, scratch.path()),
        ],
        ..SpawnSettings::new(scratch.path())
    };
    let extension = scratch.path().join("extension.ts");
    std::fs::write(&extension, ensemblr_pi::EXTENSION).unwrap();
    let backend = ensemblr_pi::PiBackend::new(
        ensemblr_pi::Pi::locate().await.unwrap(),
        extension,
        scratch.path().join("pi-home"),
    );
    let options = tokio::time::timeout(Duration::from_secs(90), backend.offered_with(&settings))
        .await
        .unwrap()
        .unwrap();
    assert!(
        options
            .commands
            .iter()
            .any(|command| command.name == "skill:ensemblr"),
        "{:?}",
        options.commands
    );
    for name in ["factory:adopt", "factory:build", "factory:maintain"] {
        assert_eq!(
            options
                .commands
                .iter()
                .filter(|command| command.name == name)
                .count(),
            1,
            "{name}: {:?}",
            options.commands
        );
    }
}

/// Derives the staged Pi variant from the same assets the daemon embeds, returning its plugin root.
fn stage_pi(source: &Path, scratch: &Path) -> std::path::PathBuf {
    let files = read_files(source, source);
    let borrowed: Vec<_> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let root = scratch.join("factory");
    for (path, text) in ensemblr_pi::factory::files(&borrowed) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

/// Reads every asset in `directory` relative to `root`, returning its UTF-8 path and contents.
fn read_files(root: &Path, directory: &Path) -> Vec<(String, String)> {
    std::fs::read_dir(directory)
        .unwrap()
        .flat_map(|entry| {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read_files(root, &path)
            } else {
                vec![(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    std::fs::read_to_string(path).unwrap(),
                )]
            }
        })
        .collect()
}
