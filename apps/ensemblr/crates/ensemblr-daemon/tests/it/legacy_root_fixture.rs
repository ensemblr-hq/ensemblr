#![expect(
    clippy::unwrap_used,
    reason = "a broken synthetic fixture should fail its test at the exact assertion"
)]

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use ensemblr_harness::discover_for_cwd;

use crate::support::cutover::legacy_root::{ConfigCase, LegacyRoot, WorkspaceShape};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one inventory assertion proves the fixture's complete isolation contract"
)]
fn the_fixture_is_complete_read_only_and_isolated_from_the_process_environment() {
    let environment_before = relevant_environment();
    let fixture = LegacyRoot::build(ConfigCase::Valid).unwrap();
    let manifest_before = fixture.manifest().unwrap();
    let outside_before = fixture.outside_manifest().unwrap();

    assert!(fixture.config.starts_with(fixture.top()));
    assert_eq!(
        fs::read(&fixture.config).unwrap(),
        fs::read(&fixture.valid_config).unwrap()
    );
    assert_ne!(
        fs::read(&fixture.valid_config).unwrap(),
        fs::read(&fixture.malformed_config).unwrap()
    );
    let database = fs::symlink_metadata(&fixture.legacy_database_path).unwrap();
    assert_eq!(database.len(), 4096);
    assert_eq!(database.permissions().mode() & 0o777, 0);
    for suffix in ["-wal", "-shm", "-journal"] {
        assert!(
            !fixture
                .legacy_database_path
                .with_file_name(format!("ensemblr.db{suffix}"))
                .exists()
        );
    }

    let shapes = fixture
        .workspaces
        .iter()
        .map(|fact| (fact.label, fact.shape))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(shapes.get("schubert"), Some(&WorkspaceShape::Linked));
    assert_eq!(shapes.get("liszt"), Some(&WorkspaceShape::ArchivedSentinel));
    assert_eq!(shapes.get("broken"), Some(&WorkspaceShape::Broken));
    assert_eq!(
        shapes.get("duplicate"),
        Some(&WorkspaceShape::DuplicateBranch)
    );
    assert_eq!(shapes.get("escape"), Some(&WorkspaceShape::UnsafeSymlink));
    #[cfg(target_os = "linux")]
    {
        assert_eq!(shapes.get("non_utf8"), Some(&WorkspaceShape::NonUtf8Path));
        assert!(
            fixture
                .workspaces
                .iter()
                .find(|fact| fact.label == "non_utf8")
                .unwrap()
                .path
                .to_str()
                .is_none()
        );
    }
    assert_eq!(
        fixture
            .workspaces
            .iter()
            .find(|fact| fact.label == "duplicate")
            .and_then(|fact| fact.branch.as_deref()),
        Some(OsStr::new("develop"))
    );
    let escape = fixture
        .workspaces
        .iter()
        .find(|fact| fact.label == "escape")
        .unwrap();
    assert!(
        !fs::symlink_metadata(&escape.path)
            .unwrap()
            .file_type()
            .is_dir()
    );
    assert!(
        !fs::read_link(&escape.path)
            .unwrap()
            .starts_with(&fixture.places.root)
    );

    assert_eq!(
        discover_for_cwd(workspace(&fixture, "schubert"), |budget| {
            ensemblr_claude::transcripts_by_cwd(&fixture.harness.claude_home, budget)
        })
        .unwrap()[0]
            .path,
        fixture.harness.claude
    );
    assert_eq!(
        discover_for_cwd(workspace(&fixture, "chopin"), |budget| {
            ensemblr_codex::rollouts_by_cwd(&fixture.harness.codex_home, budget)
        })
        .unwrap()[0]
            .path,
        fixture.harness.codex
    );
    assert_eq!(
        discover_for_cwd(workspace(&fixture, "bach"), |budget| {
            ensemblr_pi::sessions_by_cwd(&fixture.harness.pi_home, budget)
        })
        .unwrap()[0]
            .path,
        fixture.harness.pi
    );

    assert_eq!(
        fixture
            .command_environment()
            .get(OsStr::new("HOME"))
            .map(OsString::as_os_str),
        Some(fixture.places.home.as_os_str())
    );
    assert_eq!(
        fixture
            .command_environment()
            .get(OsStr::new("XDG_RUNTIME_DIR"))
            .map(OsString::as_os_str),
        fixture
            .places
            .runtime_dir
            .parent()
            .map(std::path::Path::as_os_str)
    );
    assert_eq!(
        fixture
            .command_environment()
            .get(OsStr::new("ENSEMBLR_DATA_DIR"))
            .map(OsString::as_os_str),
        Some(fixture.places.data_dir.as_os_str())
    );
    assert!(
        !fixture
            .command_environment()
            .contains_key(OsStr::new("ENSEMBLR_CONTROL_TOKEN"))
    );

    let manifest_after = fixture.manifest().unwrap();
    let outside_after = fixture.outside_manifest().unwrap();
    assert_eq!(
        manifest_before.changes_outside(&manifest_after, &[]),
        Vec::<std::path::PathBuf>::new()
    );
    assert_eq!(
        outside_before.changes_outside(&outside_after, &[]),
        Vec::<std::path::PathBuf>::new()
    );
    assert_eq!(relevant_environment(), environment_before);
}

/// Checks that the legacy files and Linux singleton fixture stay isolated.
#[test]
fn malformed_config_and_both_electron_running_markers_are_synthetic() {
    let environment_before = relevant_environment();
    let fixture = LegacyRoot::build(ConfigCase::Malformed).unwrap();
    assert!(
        fixture
            .duplicate_claude_session("schubert")
            .unwrap()
            .is_file()
    );

    assert_eq!(
        fs::read(&fixture.config).unwrap(),
        fs::read(&fixture.malformed_config).unwrap()
    );
    assert_eq!(
        fs::read_link(&fixture.singleton_lock).unwrap(),
        std::path::Path::new("fixture-host-2147483646")
    );
    assert!(fixture.electron_dir.is_dir());
    let process_marker = fs::read(&fixture.fake_proc).unwrap();
    assert!(
        process_marker
            .windows(b"--user-data-dir=".len())
            .any(|window| window == b"--user-data-dir=")
    );
    #[cfg(target_os = "linux")]
    {
        let process = fixture.spawn_legacy_process().unwrap();
        assert_ne!(process.id(), 0);
    }

    assert_eq!(relevant_environment(), environment_before);
}

fn workspace<'a>(fixture: &'a LegacyRoot, label: &str) -> &'a std::path::Path {
    &fixture
        .workspaces
        .iter()
        .find(|fact| fact.label == label)
        .unwrap()
        .path
}

fn relevant_environment() -> BTreeMap<OsString, Option<OsString>> {
    [
        "HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_RUNTIME_DIR",
        "ENSEMBLR_DIRS",
        "ENSEMBLR_ROOT",
        "ENSEMBLR_CONFIG_DIR",
        "ENSEMBLR_DATA_DIR",
        "ENSEMBLR_SOCKET",
    ]
    .into_iter()
    .map(|name| (name.into(), std::env::var_os(name)))
    .collect()
}
