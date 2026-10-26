//! Plan Mode and AFK per Session (phase 11, Builder B): the toggles, the
//! modes a Session opens with, and Plan Mode's gate on both of a call's
//! paths (Claude Code's hook, which the fake plays, and a permission
//! request, which every Harness sends).

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

#[allow(dead_code, reason = "each test binary uses a different part of it")]
mod modes_support;

use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::permission::{PermissionMode, RefuseReason};
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use modes_support::{PLANNING, fake_with, notices, open, ran, refused, submit, text, tool};
use serde_json::json;
use support::sessions::{World, eventually, fake};

/// What a refusal of the gate is coded: Plan Mode's or Read only's own
/// once part A's classifier judges, step 0's stub's until then.
const GATE_REFUSALS: [RefuseReason; 3] = [
    RefuseReason::PlanMode,
    RefuseReason::ReadOnly,
    RefuseReason::Unreachable,
];

#[tokio::test(flavor = "multi_thread")]
async fn toggling_one_mode_turns_the_other_off() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;

    let client = &world.client;
    let planning = client
        .set_session_modes(session, ModeChange::Plan(true))
        .await
        .unwrap();
    let away = client
        .set_session_modes(session, ModeChange::Afk(true))
        .await
        .unwrap();
    let again = client
        .set_session_modes(session, ModeChange::Afk(true))
        .await
        .unwrap();
    let off = client
        .set_session_modes(session, ModeChange::Off)
        .await
        .unwrap();

    assert_eq!(planning, PLANNING);
    assert_eq!(
        (away, again),
        (
            SessionModes {
                plan: false,
                afk: true
            },
            SessionModes {
                plan: false,
                afk: true
            }
        )
    );
    assert_eq!(off, SessionModes::OFF);
    follow
        .until(|view| notices(&view.entries).len() >= 3 && view.summary.modes == off)
        .await;
    let changed: Vec<_> = notices(&follow.view.entries)
        .into_iter()
        .filter_map(|notice| match notice {
            SessionNotice::ModesChanged { modes } => Some(modes),
            _ => None,
        })
        .collect();
    assert_eq!(
        changed,
        [planning, away, off],
        "a change that changes nothing isn't noted"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_planning_workspace_gets_a_provisional_name() {
    let world = World::new(fake(50.0), None).await;

    let opened = open(&world, "hello", "Plan the parser rewrite", PLANNING).await;

    assert_eq!(opened.modes, PLANNING);
    let named = eventually(async || {
        let workspace = world
            .client
            .list_workspaces(None, false)
            .await
            .unwrap()
            .remove(0);
        workspace.naming.provisional.then_some(workspace)
    })
    .await;
    assert!(
        named.branch.as_str().contains("plan-the-parser"),
        "{}",
        named.branch
    );
    world.shutdown().await;
}

/// A Session opened planning (a draft tab's toggle, a child's inherited
/// modes) plans from its first turn, and a native Subagent's
/// `ExitPlanMode` submits nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_planning_child_inherits_and_a_native_subagent_cannot_submit() {
    let subagent = json!({
        "step": "subagent",
        "description": "Look around",
        "steps": [serde_json::from_str::<serde_json::Value>(&submit("# Mine")).unwrap()],
        "summary": "Found it.",
    });
    let world = World::new(
        fake_with(
            50.0,
            &[("sub-submit", format!("{subagent}\n{}", text("Done.")))],
        ),
        None,
    )
    .await;

    let opened = open(&world, "sub-submit", "Plan it", PLANNING).await;
    let mut follow = world.follow(opened.id).await;
    follow.until_idle().await;

    assert_eq!(opened.modes, PLANNING);
    let entries = &follow.view.entries;
    let refusals = refused(entries);
    assert!(
        refusals.iter().any(|(tool, _)| *tool == "ExitPlanMode"),
        "{refusals:?}"
    );
    assert!(
        !entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Plan { .. }))
    );
    assert!(follow.view.detail.plan.is_none());
    let plans = world.fixture.places.workspaces().join("demo");
    let saved = walk(&plans)
        .into_iter()
        .any(|path| path.contains(".context/plans/"));
    assert!(!saved, "a Subagent's plan wasn't saved");
    world.shutdown().await;
}

/// Plan Mode refuses a write where Claude Code's hook asks (the fake
/// gates like it), and the permission request every Harness sends asks
/// the gate too, in the Workspace's mode as it is then.
#[tokio::test(flavor = "multi_thread")]
async fn plan_mode_refuses_writes_on_every_harness_shape() {
    let write = tool("Write", &json!({"file_path": "notes.md", "content": "x"}));
    let asks = json!({
        "step": "tool", "name": "Write",
        "input": {"file_path": "notes.md", "content": "x"}, "result": "ok",
        "permission": {"wait_ms": 30_000_000, "on_timeout": "deny"},
    });
    let pause = json!({"step": "pause", "ms": 1500});
    let world = World::new(
        fake_with(
            1.0,
            &[
                ("write", format!("{write}\n{}", text("Done."))),
                ("late-write", format!("{pause}\n{asks}\n{}", text("Done."))),
            ],
        ),
        None,
    )
    .await;

    let hooked = open(&world, "write", "Write it", PLANNING).await.id;
    let mut follow = world.follow(hooked).await;
    follow.until_idle().await;
    let hook = refused(&follow.view.entries);

    let asked = world.open("late-write", "Write it later").await.id;
    world
        .client
        .set_permission_mode(world.workspace, Some(PermissionMode::ReadOnly))
        .await
        .unwrap();
    let mut follow_asked = world.follow(asked).await;
    follow_asked.until_idle().await;
    let prompt = refused(&follow_asked.view.entries);

    for refusals in [&hook, &prompt] {
        assert!(
            matches!(refusals.as_slice(), [("Write", code)] if GATE_REFUSALS.contains(code)),
            "{refusals:?}"
        );
    }
    assert!(!ran(&follow.view.entries) && !ran(&follow_asked.view.entries));
    world.shutdown().await;
}

/// Every file under `top`, as text.
fn walk(top: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![top.to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(path.display().to_string());
            }
        }
    }
    found
}
