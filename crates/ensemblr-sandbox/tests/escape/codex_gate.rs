//! Codex's tool approval hook inside the sandbox (ADR 0299). The real driver
//! starts a stand-in `codex app-server` in the sandbox of each Access level
//! and runs the real hook script through the same sandbox, so the request and
//! the answer cross real FIFOs between the sandbox and this process. A start
//! that succeeds is the proof: it fails when the hook can't run there.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use ensemblr_base::AccessLevel;
use ensemblr_codex::{Codex, CodexBackend};
use ensemblr_harness::{Backend, SessionStart, SpawnSettings, StartError, Wrapper};
use ensemblr_sandbox::{Places, Prepared, Reach};

use crate::LEVELS;
use crate::world::{World, write_file};

/// Just enough of `codex` for a start: its version, and an `app-server` that
/// opens one thread and lists its hook as trusted.
const STAND_IN: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo 'codex-cli 0.180.0'; exit 0; fi
while IFS= read -r line; do
	id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	case "$line" in
	*'"method":"account/read"'*) result='{"account":{"type":"apiKey"}}' ;;
	*'"method":"config/read"'*) result='{"config":{}}' ;;
	*'"method":"thread/start"'*) result='{"thread":{"id":"0190f0e2-6c1e-7b1a-9f00-000000000001"},"model":"m","approvalsReviewer":"user"}' ;;
	*'"method":"hooks/list"'*) result='{"data":[{"hooks":[{"key":"/<session-flags>/config.toml:pre_tool_use:0:0","matcher":"^(Bash|mcp__.*)$","enabled":true,"trustStatus":"trusted"}]}]}' ;;
	*) result='{}' ;;
	esac
	printf '{"id":%s,"result":%s}\n' "$id" "$result"
done
"#;

/// Writes the stand-in where every level can run it, and returns its path.
fn stand_in(world: &World) -> PathBuf {
    let program = world.scratch.join("codex");
    write_file(&program, STAND_IN);
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

/// The sandbox of a Task in `places` at `level` as a session's wrapper, kept
/// alive by the second value, or neither at an unguarded Full access.
async fn wrapper(
    world: &World,
    level: AccessLevel,
    places: &Places,
) -> (Option<Wrapper>, Option<Prepared>) {
    let Some(reach) = Reach::new(level, places, &world.config()) else {
        return (None, None);
    };
    let session = world.root.path().join("sessions").join(level.to_string());
    let prepared = world
        .sandbox
        .prepare(&reach, session, &world.scratch)
        .await
        .unwrap();
    let wrapper = Wrapper {
        program: prepared.program().to_owned(),
        arguments: prepared.arguments().to_vec(),
        environment: prepared.environment().to_vec(),
    };
    (Some(wrapper), Some(prepared))
}

/// Starts a gated session that fails closed in `places` at `level`, keeping
/// its relay in `state`, and returns why it couldn't.
async fn start(
    world: &World,
    level: AccessLevel,
    places: &Places,
    state: Option<&Path>,
) -> Result<(), StartError> {
    let (wrapper, _prepared) = wrapper(world, level, places).await;
    let settings = SpawnSettings {
        wrapper,
        state_directory: state.map(Path::to_owned),
        environment: vec![("SHELL".into(), Some("/bin/sh".into()))],
        gate_tool_calls: true,
        gate_fails_closed: true,
        ..SpawnSettings::new(&world.scratch)
    };
    let backend = CodexBackend::new(Codex::at(stand_in(world)));
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await?;
    ensemblr_harness::Session::stop(&mut session).await.unwrap();
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn codexs_hook_reaches_the_daemon_from_inside_the_sandbox_at_every_level() {
    let world = world!();
    let places = world.codex_places();
    let state = world.codex_state();
    for level in LEVELS {
        let state = (level != AccessLevel::FullAccess).then_some(state.as_path());
        if let Err(error) = start(&world, level, &places, state).await {
            panic!("at {level}: {}", ensemblr_base::describe(&error));
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn codexs_hook_works_at_full_access_with_a_read_only_folder() {
    let world = world!();
    let places = Places {
        read_only: world.read_only_places().read_only,
        ..world.codex_places()
    };
    let level = AccessLevel::FullAccess;
    assert!(Reach::new(level, &places, &world.config()).is_some());
    if let Err(error) = start(&world, level, &places, None).await {
        panic!("{}", ensemblr_base::describe(&error));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hook_whose_relay_the_sandbox_hides_fails_the_start() {
    let world = world!();
    let places = world.codex_places();

    let error = start(&world, AccessLevel::Sandboxed, &places, None)
        .await
        .unwrap_err();

    let said = ensemblr_base::describe(&error);
    assert!(said.contains("can't run the tool approval hook"), "{said}");
}
