//! Which repository a checkout's remote names, and what a failed or
//! mismatched `gh` lookup leaves behind.

use std::path::Path;

use ensemblr_core::SessionId;
use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
use ensemblr_core::modes::SessionModes;
use ensemblr_protocol::{Failure, ReviewFailure, ReviewRequest};
use tokio::task::JoinHandle;

use super::facts;
use super::fixture::{World, git};
use super::refresh::refresh;
use super::store;
use crate::forge::lookup::ASK_AGAIN;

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
    let repo = super::refresh::forge_of(&world.shared, &facts).await;
    assert_eq!(repo.unwrap().unwrap().host_path(), "github.com/me/app");
    git(&facts.root, &["remote", "add", "upstream", "gh:org/app"]);
    let brief = crate::sessions::modes::brief(&world.shared, session(&world))
        .await
        .unwrap();
    assert!(brief.upkeep.unwrap().contains("may act on `org/app`"));
    crate::workspaces::pull_requests(&world.shared, facts.project, false, "")
        .await
        .unwrap();
    let log = world.log();
    assert!(
        log.lines()
            .any(|line| line.starts_with("pr list ") && line.contains("--repo github.com/me/app")),
        "{log}"
    );
    assert_eq!(lookups(&world), 0);
}

/// Sets the `git.forge` of `world`'s Workspace to `setting`.
fn set_forge(world: &World, setting: Option<ForgeSetting>) {
    let mut records = world.shared.state.records_mut();
    let entry = records.workspaces.get_mut(&world.workspace).unwrap();
    entry.settings.settings.git.forge = setting;
}

/// What `session`'s turn and its brief tell an agent about forks and remotes.
async fn told(world: &World, session: SessionId) -> String {
    let turn = crate::sessions::modes::preamble(&world.shared, session, None)
        .await
        .text;
    let brief = crate::sessions::modes::brief(&world.shared, session)
        .await
        .unwrap();
    format!("{turn:?}{brief:?}")
}

/// A Project whose forge is turned off isn't told its remote can't be
/// identified, and `gh` isn't asked; with the forge on, a mismatched alias is.
#[tokio::test]
async fn a_declined_forge_is_not_reported_as_unidentified() {
    let world = World::new().await;
    let session = session(&world);
    set_forge(&world, Some(ForgeSetting::None));
    assert!(!told(&world, session).await.contains("cannot identify"));
    assert_eq!(lookups(&world), 0);

    set_forge(&world, None);
    set_origin(&world, "git@github-work:fork/demo.git");
    assert!(told(&world, session).await.contains("cannot identify"));
}

/// A `gh` that knows no GitHub host in the checkout is asked once, keeps the stored pull request,
/// stays on its timer and recovers on an explicit refresh.
#[tokio::test]
async fn an_alias_gh_names_no_host_for_keeps_the_stored_pull_request() {
    let world = World::new().await;
    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    let stored = store::load(&world.shared, world.workspace).snapshot;
    assert!(stored.is_some());
    let session = session(&world);
    set_origin(&world, "git@github-work:octocat/demo.git");
    let metadata = world.gh.join("repo.json");
    let answer = std::fs::read(&metadata).unwrap();
    std::fs::remove_file(&metadata).unwrap();

    for _ in 0..3 {
        crate::sessions::modes::brief(&world.shared, session)
            .await
            .unwrap();
        super::view::checks_view(&world.shared, world.workspace).await;
    }
    assert_eq!(
        refresh(&world.shared, world.workspace, false).await,
        Err(Failure::Review(ReviewFailure::NotGithub))
    );
    assert_eq!(lookups(&world), 1);
    assert_eq!(store::load(&world.shared, world.workspace).snapshot, stored);
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    assert!(super::refresh::has_tier(&world.shared, &facts, true));

    std::fs::write(&metadata, answer).unwrap();
    super::handle(
        &world.shared,
        ReviewRequest::RefreshPullRequest {
            workspace: world.workspace,
        },
    )
    .await
    .unwrap();
    assert_eq!(lookups(&world), 2);
}

/// An answer naming another repository hides the forge without erasing what is
/// stored, and is asked again after its deadline, a sign-in or a user's read. A
/// matching answer is then kept while `gh` can't be reached.
#[tokio::test]
async fn another_repository_s_answer_is_asked_again_and_a_matching_one_is_kept() {
    let world = World::new().await;
    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    let stored = store::load(&world.shared, world.workspace).snapshot;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    set_origin(&world, "git@github-work:fork/demo.git");
    let named = || super::refresh::forge_of(&world.shared, &facts);
    let hosts = &world.shared.review.hosts;

    assert_eq!(named().await, Ok(None));
    assert_eq!(named().await, Ok(None));
    assert_eq!(lookups(&world), 1);
    assert_eq!(
        refresh(&world.shared, world.workspace, false).await,
        Err(Failure::Review(ReviewFailure::NotGithub))
    );
    assert_eq!(store::load(&world.shared, world.workspace).snapshot, stored);

    tokio::time::pause();
    tokio::time::advance(ASK_AGAIN).await;
    tokio::time::resume();
    assert_eq!(named().await, Ok(None));
    assert_eq!(lookups(&world), 2);
    hosts.lookups.forget_unnamed();
    assert_eq!(named().await, Ok(None));
    assert_eq!(lookups(&world), 3);

    let metadata = world.gh.join("repo.json");
    let own = std::fs::read_to_string(&metadata)
        .unwrap()
        .replace("octocat/demo", "fork/demo");
    std::fs::write(&metadata, own).unwrap();
    hosts.lookups.retry(&facts.root);
    assert_eq!(named().await.unwrap().unwrap().path, "fork/demo");
    std::fs::remove_file(&metadata).unwrap();
    hosts.lookups.retry(&facts.root);
    hosts.lookups.forget_unnamed();
    assert_eq!(named().await.unwrap().unwrap().path, "fork/demo");
    assert_eq!(lookups(&world), 4);
}

/// Two aliases of one checkout keep an answer each, and asking again about one
/// leaves the other's verified answer to stand while `gh` can't be reached.
#[tokio::test]
async fn each_remote_of_a_checkout_keeps_its_own_answer() {
    let world = World::new().await;
    let origin = facts::live(&world.shared, world.workspace).unwrap();
    set_origin(&world, "git@github-work:fork/demo.git");
    git(
        &origin.root,
        &[
            "remote",
            "add",
            "review",
            "git@github-work:octocat/demo.git",
        ],
    );
    let mut review = origin.clone();
    review.remote = "review".to_owned();

    for _ in 0..3 {
        let other = super::refresh::forge_of(&world.shared, &origin).await;
        assert_eq!(other, Ok(None));
        let own = super::refresh::forge_of(&world.shared, &review).await;
        assert!(own.unwrap().is_some());
    }
    assert_eq!(lookups(&world), 2);

    world.write("repo.fail", "error connecting to api.github.com");
    world.shared.review.hosts.lookups.retry(&origin.root);
    let other = super::refresh::forge_of(&world.shared, &origin).await;
    assert!(other.is_err());
    let own = super::refresh::forge_of(&world.shared, &review).await;
    assert!(own.unwrap().is_some());
    assert_eq!(lookups(&world), 3);
}

/// Starts looking up the repository of the checkout at `root` under an alias
/// of `world`'s own.
fn look(world: &World, root: &Path) -> JoinHandle<Result<Option<ForgeRepo>, Failure>> {
    let (shared, root) = (world.shared.clone(), root.to_path_buf());
    let urls = vec!["git@github-work:octocat/demo.git".to_owned()];
    tokio::spawn(async move {
        crate::forge::own_repository(&shared, &root, ("origin", &urls), ForgeSetting::Auto).await
    })
}

/// The repository `lookup` named, failing the test when it hangs or fails.
async fn answer(lookup: JoinHandle<Result<Option<ForgeRepo>, Failure>>) -> Option<ForgeRepo> {
    tokio::time::timeout(crate::PATIENCE, lookup)
        .await
        .unwrap()
        .unwrap()
        .unwrap()
}

/// A `gh` that hangs in one Project leaves another's lookup to finish, and a
/// second reader of the first waits for the same call.
#[tokio::test]
async fn a_stalled_lookup_holds_only_its_own_checkout() {
    let world = World::new().await;
    let root = facts::live(&world.shared, world.workspace).unwrap().root;
    let [entered, release] = ["gh-entered", "gh-held"].map(|name| root.join(".git").join(name));
    let made = std::process::Command::new("mkfifo")
        .args([&entered, &release])
        .status()
        .unwrap();
    assert!(made.success());
    let (first, second) = (look(&world, &root), look(&world, &root));
    tokio::task::spawn_blocking(move || std::fs::read(entered).unwrap())
        .await
        .unwrap();
    assert!(answer(look(&world, &world.seed)).await.is_some());
    assert!(!first.is_finished() && !second.is_finished());
    tokio::task::spawn_blocking(move || std::fs::write(release, "go").unwrap())
        .await
        .unwrap();
    assert!(answer(first).await.is_some());
    assert!(answer(second).await.is_some());
    assert_eq!(lookups(&world), 2);
}
