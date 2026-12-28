//! Which repository a checkout's remote names, and what a failed or
//! mismatched `gh` lookup leaves behind.

use ensemblr_core::SessionId;
use ensemblr_core::control::Lineage;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::forge::{Forge, ForgeSetting};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::review::prompts::PromptAction;
use ensemblr_protocol::{Failure, ReviewFailure, ReviewRequest};

use super::facts;
use super::fixture::{World, git};
use super::refresh::{forge_of, refresh};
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

/// Whose repository `gh` or an address says `world`'s checkout is.
async fn named(world: &World) -> Result<String, Failure> {
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let repo = forge_of(&world.shared, &facts).await?;
    Ok(repo.host_path())
}

/// What a remote nobody can name fails with.
const UNNAMED: Failure = Failure::Review(ReviewFailure::NotGithub);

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
    world.set_origin("gl:group/app");
    let repo = crate::forge::resolve(&world.shared, facts.project).unwrap();
    assert_eq!(
        (repo.forge, repo.path.as_str()),
        (Forge::Gitlab, "group/app")
    );

    world.set_origin("gh:me/app");
    assert_eq!(named(&world).await.unwrap(), "github.com/me/app");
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
    assert_eq!(world.lookups(), 0);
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
    world.set_forge(Some(ForgeSetting::None));
    assert!(!told(&world, session).await.contains("cannot identify"));
    assert_eq!(world.lookups(), 0);

    world.set_forge(None);
    world.set_origin("git@github-work:fork/demo.git");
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
    world.set_origin("git@github-work:octocat/demo.git");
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
        Err(UNNAMED)
    );
    assert_eq!(world.lookups(), 1);
    assert_eq!(store::load(&world.shared, world.workspace).snapshot, stored);
    assert!(super::refresh::has_tier(&world.shared, world.workspace));

    std::fs::write(&metadata, answer).unwrap();
    super::handle(
        &world.shared,
        ReviewRequest::RefreshPullRequest {
            workspace: world.workspace,
        },
    )
    .await
    .unwrap();
    assert_eq!(world.lookups(), 2);
}

/// An answer naming another repository allows nothing and erases nothing, and is
/// asked again after its deadline, a sign-in or a user's read. A matching answer
/// is then kept while `gh` can't be reached.
#[tokio::test]
async fn another_repository_s_answer_is_asked_again_and_a_matching_one_is_kept() {
    let world = World::new().await;
    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    let stored = store::load(&world.shared, world.workspace).snapshot;
    world.set_origin("git@github-work:fork/demo.git");
    let lookups = &world.shared.review.hosts.lookups;

    assert_eq!(named(&world).await, Err(UNNAMED));
    assert_eq!(named(&world).await, Err(UNNAMED));
    assert_eq!(world.lookups(), 1);
    for action in [
        PromptAction::CreatePr {
            draft: false,
            title: String::new(),
            body: String::new(),
        },
        PromptAction::UpdatePr {
            title: String::new(),
            body: String::new(),
            title_touched: false,
            body_touched: false,
        },
        PromptAction::FixErrors { failing: vec![] },
    ] {
        let sent = super::actions::send(&world.shared, world.workspace, None, None, action, None);
        assert_eq!(sent.await, Err(UNNAMED));
    }
    let refreshed = refresh(&world.shared, world.workspace, false).await;
    assert_eq!(refreshed, Err(UNNAMED));
    assert_eq!(store::load(&world.shared, world.workspace).snapshot, stored);

    tokio::time::pause();
    tokio::time::advance(ASK_AGAIN).await;
    tokio::time::resume();
    assert_eq!(named(&world).await, Err(UNNAMED));
    assert_eq!(world.lookups(), 2);
    lookups.forget_unnamed();
    assert_eq!(named(&world).await, Err(UNNAMED));
    assert_eq!(world.lookups(), 3);

    world.name_repository("fork/demo");
    lookups.retry(&world.root());
    assert_eq!(named(&world).await.unwrap(), "github.com/fork/demo");
    std::fs::remove_file(world.gh.join("repo.json")).unwrap();
    lookups.retry(&world.root());
    lookups.forget_unnamed();
    assert_eq!(named(&world).await.unwrap(), "github.com/fork/demo");
    assert_eq!(world.lookups(), 4);
}

/// What an included file says of the remote counts like the checkout's own
/// configuration: once it changes the address or `gh`'s default, neither the
/// old answer nor the old pull request allows anything, while an address that
/// names its repository by itself keeps both.
#[tokio::test]
async fn an_included_change_withdraws_an_alias_answer_and_its_pull_request() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    let included = world.temp.path().join("included");
    let include = |text: &str| std::fs::write(&included, text).unwrap();
    include("");
    let path = included.to_str().unwrap();
    git(&world.root(), &["config", "include.path", path]);
    let shown = async || super::current(shared, workspace).await.is_some();
    let alias = "git@github-work:octocat/demo.git";
    let changes = [
        "[url \"git@elsewhere:\"]\n\tinsteadOf = git@github-work:\n",
        "[remote \"upstream\"]\n\turl = git@github-work:parent/demo.git\n\tgh-resolved = base\n",
        "[remote \"mirror\"]\n\turl = git@github.test:octocat/demo.git\n\tgh-resolved = base\n",
        "[remote \"origin\"]\n\tpushurl = git@github-work:parent/demo.git\n",
        "[url \"git@elsewhere:\"]\n\tpushInsteadOf = git@github-work:\n",
    ];
    for change in changes {
        include("");
        world.set_origin(alias);
        world.name_repository("octocat/demo");
        refresh(shared, workspace, false).await.unwrap();
        assert!(shown().await, "{change}");
        world.name_repository("parent/demo");
        assert_eq!(named(&world).await.unwrap(), "github.com/octocat/demo");

        include(change);
        assert!(!shown().await, "{change}");
        assert_eq!(named(&world).await, Err(UNNAMED), "{change}");
        let ready = super::actions::mark_ready(shared, workspace).await;
        assert_eq!(ready, Err(UNNAMED), "{change}");

        world.set_origin("https://github.com/octocat/demo.git");
        assert!(shown().await, "{change}");
    }
    include("[remote \"origin\"]\n\turl = https://github.com/third/repo.git\n");
    git(&world.root(), &["config", "--unset", "remote.origin.url"]);
    assert_eq!(named(&world).await.unwrap(), "github.com/third/repo");
}

/// Workspaces of one checkout that set the forge differently share what `gh`
/// said of its alias, also while `gh` can't be reached; a new default asks it.
#[tokio::test]
async fn workspaces_with_different_forge_settings_share_an_alias_answer() {
    let world = World::new().await;
    world.set_origin("git@github-work:octocat/demo.git");
    let answer = named(&world).await.unwrap();
    world.write("repo.fail", "error connecting to api.github.com");
    for setting in [Some(ForgeSetting::Github), None, Some(ForgeSetting::Github)] {
        world.set_forge(setting);
        assert_eq!(named(&world).await.as_ref(), Ok(&answer), "{setting:?}");
    }
    assert_eq!(world.lookups(), 1);

    git(
        &world.root(),
        &["config", "remote.origin.gh-resolved", "base"],
    );
    assert!(named(&world).await.is_err());
    assert_eq!(world.lookups(), 2);
}

/// Two aliases of one checkout keep an answer each, and asking again about one
/// leaves the other's verified answer to stand while `gh` can't be reached.
#[tokio::test]
async fn each_remote_of_a_checkout_keeps_its_own_answer() {
    let world = World::new().await;
    let origin = facts::live(&world.shared, world.workspace).unwrap();
    world.set_origin("git@github-work:fork/demo.git");
    let alias = "git@github-work:octocat/demo.git";
    git(&origin.root, &["remote", "add", "review", alias]);
    let mut review = origin.clone();
    review.remote = "review".to_owned();

    for _ in 0..3 {
        assert_eq!(forge_of(&world.shared, &origin).await, Err(UNNAMED));
        assert!(forge_of(&world.shared, &review).await.is_ok());
    }
    assert_eq!(world.lookups(), 2);

    world.write("repo.fail", "error connecting to api.github.com");
    world.shared.review.hosts.lookups.retry(&origin.root);
    let other = forge_of(&world.shared, &origin).await;
    assert!(other.is_err_and(|failure| failure != UNNAMED));
    assert!(forge_of(&world.shared, &review).await.is_ok());
    assert_eq!(world.lookups(), 3);
}

/// A `gh` that hangs in one Project leaves another's lookup to finish, and a
/// second reader of the first waits for the same call.
#[tokio::test]
async fn a_stalled_lookup_holds_only_its_own_checkout() {
    let world = World::new().await;
    let alias = "git@github-work:octocat/demo.git";
    world.set_origin(alias);
    git(&world.seed, &["remote", "set-url", "origin", alias]);
    let mut other = facts::live(&world.shared, world.workspace).unwrap();
    let look = |facts: &facts::Facts| {
        let (shared, facts) = (world.shared.clone(), facts.clone());
        tokio::spawn(async move { forge_of(&shared, &facts).await })
    };
    let held = world.hold_gh();
    let (first, second) = (look(&other), look(&other));
    held.entered().await;
    other.root.clone_from(&world.seed);
    let elsewhere = tokio::time::timeout(crate::PATIENCE, look(&other)).await;
    assert!(elsewhere.unwrap().unwrap().is_ok());
    assert!(!first.is_finished() && !second.is_finished());
    held.release().await;
    assert!(first.await.unwrap().is_ok() && second.await.unwrap().is_ok());
    assert_eq!(world.lookups(), 2);
}
