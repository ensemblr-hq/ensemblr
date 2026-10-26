//! The control layer's isolation (phase 12's §8 test 8; ADR 0106): a
//! Session's process sees the daemon's own control variables, set last,
//! never one it inherited (this test process may carry Ensemblr 0.2's)
//! nor one a settings layer set; and no source reads a control variable
//! from the daemon's own environment.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the control helpers"
)]
#[path = "control_transport/support.rs"]
mod control;
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};

use control::{control_fake, endpoint};
use support::sessions::World;

/// What no source may contain: the control layer's variables are the
/// daemon's to set, never to read from its own environment.
const FORBIDDEN: [&str; 2] = [
    "env::var(\"ENSEMBLR_CONTROL",
    "env::var_os(\"ENSEMBLR_CONTROL",
];

#[tokio::test(flavor = "multi_thread")]
async fn a_session_sees_the_daemons_control_variables_and_no_others() {
    let layered = serde_json::json!({"environment": {
        "ENSEMBLR_CONTROL_URL": "http://127.0.0.1:9",
        "ENSEMBLR_CONTROL_TOKEN": "layered-sentinel",
    }});
    let world = World::new(control_fake(), Some(&layered.to_string())).await;
    let port = world.client.control_status().await.unwrap().port.unwrap();

    let found = endpoint(&world).await;

    let url = &found.variables["ENSEMBLR_CONTROL_URL"];
    assert_eq!(url, &format!("http://127.0.0.1:{port}"));
    assert_ne!(found.token, "layered-sentinel");
    assert!(found.token.bytes().all(|byte| byte.is_ascii_hexdigit()));
    if let Some(inherited) = std::env::var_os("ENSEMBLR_CONTROL_TOKEN") {
        assert_ne!(Some(found.token.as_str()), inherited.to_str());
    }
    assert_eq!(found.variables["ENSEMBLR_CONTROL_ROLE"], "orchestrator");
    assert_eq!(found.variables["ENSEMBLR_CONTROL_DEPTH"], "0");
    assert_eq!(found.variables["ENSEMBLR_CONTROL_TUI_HARNESSES"], "0");
    assert_eq!(found.variables["ENSEMBLR_CONTROL_ARCHITECTURE"], "0");
    let dumped: Vec<&String> = found.variables.keys().collect();
    assert!(
        !dumped.iter().any(|name| name.starts_with("ENSEMBLR_NEXT_")),
        "{dumped:?}"
    );
    world.shutdown().await;
}

/// Every Rust file under `directory`, recursively.
fn sources(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
    found
}

#[test]
fn no_source_reads_a_control_variable_from_its_own_environment() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = [
        manifest.join("src"),
        manifest.join("../ensemblr-control/src"),
        manifest.join("../../../../crates/ensemblr-claude/src"),
        manifest.join("../../../../crates/ensemblr-codex/src"),
        manifest.join("../../../../crates/ensemblr-pi/src"),
        manifest.join("../../../../crates/ensemblr-harness/src"),
        manifest.join("../../../../crates/ensemblr-fake-harness/src"),
    ];
    let mut read = 0;
    for directory in crates {
        for file in sources(&directory) {
            let text = fs::read_to_string(&file).unwrap();
            read += 1;
            for forbidden in FORBIDDEN {
                assert!(
                    !text.contains(forbidden),
                    "{} has {forbidden}",
                    file.display()
                );
            }
        }
    }
    assert!(read > 100, "only {read} sources were read");
}
