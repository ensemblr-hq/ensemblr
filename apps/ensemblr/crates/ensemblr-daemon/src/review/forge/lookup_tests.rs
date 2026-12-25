//! Which repository a checkout's remote names, and what a failed or
//! mismatched `gh` lookup leaves behind.

use ensemblr_core::SessionId;
use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::forge::Forge;
use ensemblr_core::modes::SessionModes;

use super::facts;
use super::fixture::{World, git};

/// Records a Session of `world`'s Workspace.
fn session(world: &World) -> SessionId {
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    crate::workspaces::record(
        &world.shared,
        world.workspace,
        &WorkspaceEvent::SessionOpened {
            session,
            harness: ensemblr_core::HarnessId::Fake,
            model: None,
            thinking: None,
            harness_session: None,
            branch_of: None,
            modes: SessionModes::OFF,
            lineage: Lineage::ROOT,
            worktree: None,
        },
        |_| Ok(()),
    )
    .unwrap();
    session
}

/// Points `world`'s Project `origin` at `url`.
fn set_origin(world: &World, url: &str) {
    let root = facts::live(&world.shared, world.workspace).unwrap().root;
    git(&root, &["remote", "set-url", "origin", url]);
}

/// How many times `gh` was asked which repository a checkout is.
fn lookups(world: &World) -> usize {
    world
        .log()
        .lines()
        .filter(|line| line.starts_with("repo view --json "))
        .count()
}

/// An `insteadOf` alias of a forge host is that forge, and `gh` isn't asked
/// which repository it is.
#[tokio::test]
async fn a_rewritten_alias_names_the_forge_without_asking_gh() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    git(
        &facts.root,
        &["config", "url.git@gitlab.com:.insteadOf", "gl:"],
    );
    git(
        &facts.root,
        &["config", "url.git@github.com:.insteadOf", "gh:"],
    );
    set_origin(&world, "gl:group/app");
    let repo = crate::forge::resolve(&world.shared, facts.project).unwrap();
    assert_eq!(
        (repo.forge, repo.path.as_str()),
        (Forge::Gitlab, "group/app")
    );

    set_origin(&world, "gh:me/app");
    let repo = super::refresh::forge_of(&world.shared, &facts)
        .await
        .unwrap();
    assert_eq!(repo.host_path(), "github.com/me/app");
    git(&facts.root, &["remote", "add", "upstream", "gh:org/app"]);
    let brief = crate::sessions::modes::brief(&world.shared, session(&world))
        .await
        .unwrap();
    assert!(brief.upkeep.unwrap().contains("may act on `org/app`"));
    assert_eq!(lookups(&world), 0);
}
