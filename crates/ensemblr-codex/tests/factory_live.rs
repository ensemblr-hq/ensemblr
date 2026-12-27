//! Lists bundled Factory commands against the installed Harness without a model turn.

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
    let plugin = scratch.path().join("factory");
    std::fs::create_dir_all(plugin.join(".claude-plugin")).unwrap();
    std::fs::copy(
        source.join(".claude-plugin/plugin.json"),
        plugin.join(".claude-plugin/plugin.json"),
    )
    .unwrap();
    for skill in ["adopt", "build", "maintain"] {
        let relative = format!("skills/{skill}");
        let directory = plugin.join(&relative);
        std::fs::create_dir_all(directory.join("agents")).unwrap();
        std::fs::copy(
            source.join(&relative).join("SKILL.md"),
            directory.join("SKILL.md"),
        )
        .unwrap();
        std::fs::write(
            directory.join("agents/openai.yaml"),
            "policy:\n  allow_implicit_invocation: false\n",
        )
        .unwrap();
    }
    let settings = SpawnSettings {
        skills: vec![source.parent().unwrap().join("plugin"), plugin],
        ..SpawnSettings::new(scratch.path())
    };
    let backend = ensemblr_codex::CodexBackend::new(ensemblr_codex::Codex::locate().await.unwrap());
    let options = tokio::time::timeout(Duration::from_secs(90), backend.offered_with(&settings))
        .await
        .unwrap()
        .unwrap();
    assert!(
        options
            .commands
            .iter()
            .any(|command| command.name == "ensemblr:ensemblr"),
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
