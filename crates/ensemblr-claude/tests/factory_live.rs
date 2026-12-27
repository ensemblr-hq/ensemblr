//! Lists bundled Factory commands against the installed Harness without a model turn.

use ensemblr_harness::{Backend, Session, SessionStart, SpawnSettings};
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
        skills: vec![source.parent().unwrap().join("plugin"), source],
        ..SpawnSettings::new(scratch.path())
    };
    let backend = ensemblr_claude::CliBackend::new(ensemblr_claude::Cli::locate().await.unwrap());
    let mut session = tokio::time::timeout(
        Duration::from_secs(90),
        backend.start(&settings, SessionStart::new_session()),
    )
    .await
    .unwrap()
    .unwrap();
    let options = session.options().clone();
    session.stop().await.unwrap();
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
