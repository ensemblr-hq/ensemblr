//! Creating Workspaces: cut or adopt, the base refresh, the refused double
//! checkout, renames and provisional names, and the files a new worktree
//! gets, against a temporary origin and root clone with the fake `gh`
//! (phase plan §6.1 #1-8).

use crate::support;
use crate::support::PATIENCE;
use crate::support::terminals::workspace;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::support::{
    Fixture, LOGIN, add_project, create, git, git_ok, git_out, new_workspace, setup_done,
};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::{Holder, Ownership, ProjectId};
use ensemblr_protocol::{
    Failure, NewWorkspace, Notice, RefreshSkip, Request, Response, SetupState, SourceRequest,
};

fn branch(name: &str, duplicate: bool) -> SourceRequest {
    SourceRequest::Branch {
        name: name.to_owned(),
        duplicate,
    }
}

/// Checks the default cut, its readable placeholder, and the refreshed base.
#[tokio::test]
async fn a_cut_forks_at_the_origin_tip_and_fast_forwards_the_base() {
    let fixture = Fixture::new();
    fs::write(fixture.seed.join("later.txt"), "later\n").unwrap();
    fixture.push_main("later");
    let origin_tip = git_out(&fixture.origin, &["rev-parse", "main"]);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let (summary, notices) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();

    assert_eq!(summary.ownership, Ownership::Cut);
    assert!(summary.naming.placeholder);
    let slug = summary.branch.as_str().rsplit('/').next().unwrap();
    assert_eq!(
        ensemblr_core::naming::placeholder_name(slug).as_ref(),
        Some(&summary.name)
    );
    assert!(
        summary.branch.as_str().starts_with(&format!("{LOGIN}/")),
        "{}",
        summary.branch
    );
    assert_eq!(
        summary.base.as_ref().map(ensemblr_core::BaseBranch::as_str),
        Some("main")
    );
    assert!(
        !notices
            .iter()
            .any(|notice| matches!(notice, Notice::BaseRefreshSkipped { .. })),
        "{notices:?}"
    );
    let worktree = fixture.worktree(&summary);
    assert!(worktree.starts_with(fixture.places.workspaces().join("demo")));
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), origin_tip);
    assert_eq!(git_out(&fixture.root, &["rev-parse", "main"]), origin_tip);
    assert_eq!(
        git_out(&fixture.root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "work"
    );
    assert_eq!(
        fs::read_to_string(worktree.join(".context/.gitignore")).unwrap(),
        "*\n"
    );
    daemon.close();
}

#[tokio::test]
async fn a_base_the_root_clone_has_checked_out_is_not_moved() {
    let fixture = Fixture::new();
    git(&fixture.root, &["checkout", "--quiet", "main"]);
    let local_tip = git_out(&fixture.root, &["rev-parse", "main"]);
    fs::write(fixture.seed.join("later.txt"), "later\n").unwrap();
    fixture.push_main("later");
    let origin_tip = git_out(&fixture.origin, &["rev-parse", "main"]);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let (summary, notices) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();

    // Forked from the fresh upstream, so nothing to report.
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(git_out(&fixture.root, &["rev-parse", "main"]), local_tip);
    assert_eq!(
        git_out(&fixture.worktree(&summary), &["rev-parse", "HEAD"]),
        origin_tip
    );
    daemon.close();
}

#[tokio::test]
async fn creating_works_offline() {
    let fixture = Fixture::new();
    let nowhere = fixture.temp.path().join("nowhere.git");
    git(
        &fixture.root,
        &["remote", "set-url", "origin", support::path(&nowhere)],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let (_, notices) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();

    assert!(
        notices.iter().any(|notice| matches!(
            notice,
            Notice::BaseRefreshSkipped {
                reason: RefreshSkip::Offline | RefreshSkip::FetchFailed
            }
        )),
        "{notices:?}"
    );
    daemon.close();
}

#[tokio::test]
async fn an_adopted_branch_never_becomes_its_own_base() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    daemon
        .request(Request::SetPersonalSetting {
            project: project.id,
            setting: PersonalSetting::BranchFrom(Some("feature".to_owned())),
        })
        .await
        .unwrap();

    let (summary, _) = create(&daemon, new_workspace(project.id, branch("feature", false)))
        .await
        .unwrap();

    assert_eq!(summary.ownership, Ownership::Adopted);
    assert_eq!(summary.branch.as_str(), "feature");
    assert_eq!(
        summary.base.as_ref().map(ensemblr_core::BaseBranch::as_str),
        Some("main")
    );
    daemon.close();
}

/// Checks the full pull request title, head tracking, and merge base.
#[tokio::test]
async fn a_pull_request_tracks_its_head_and_merges_into_its_base() {
    let fixture = Fixture::new();
    fixture.pull_request(7, "pr-head");
    let response_path = fixture.gh.join("pr-7.json");
    let mut response: serde_json::Value =
        serde_json::from_slice(&fs::read(&response_path).unwrap()).unwrap();
    response["title"] = serde_json::json!("CI/CD");
    fs::write(response_path, response.to_string()).unwrap();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let (summary, _) = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::PullRequest {
                number: 7,
                accepted: None,
            },
        ),
    )
    .await
    .unwrap();
    let missing = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::PullRequest {
                number: 9,
                accepted: None,
            },
        ),
    )
    .await;

    assert_eq!(summary.ownership, Ownership::Adopted);
    assert_eq!(summary.branch.as_str(), "pr-head");
    assert_eq!(summary.name.as_str(), "CI CD");
    assert_eq!(
        summary.base.as_ref().map(ensemblr_core::BaseBranch::as_str),
        Some("main")
    );
    let worktree = fixture.worktree(&summary);
    assert_eq!(
        git_out(&worktree, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/pr-head"
    );
    assert_eq!(missing, Err(Failure::PullRequestNotFound { number: 9 }));
    daemon.close();
}

/// Checks adopted naming, branch exclusivity, and duplication at the source tip.
#[tokio::test]
async fn a_branch_another_worktree_holds_is_refused_unless_duplicated() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &["branch", "octocat/fix-login", "origin/feature"],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (first, _) = create(
        &daemon,
        new_workspace(project.id, branch("octocat/fix-login", false)),
    )
    .await
    .unwrap();

    assert_eq!(first.name.as_str(), "Fix login");
    let root_held = create(&daemon, new_workspace(project.id, branch("work", false))).await;
    let workspace_held = create(
        &daemon,
        new_workspace(project.id, branch("octocat/fix-login", false)),
    )
    .await;
    let (duplicate, _) = create(
        &daemon,
        new_workspace(project.id, branch("octocat/fix-login", true)),
    )
    .await
    .unwrap();

    assert!(matches!(
        root_held,
        Err(Failure::BranchCheckedOut {
            holder: Holder::ProjectRoot,
            ..
        })
    ));
    assert_eq!(
        workspace_held,
        Err(Failure::BranchCheckedOut {
            branch: first.branch.clone(),
            holder: Holder::Workspace {
                workspace: first.id
            },
        })
    );
    assert_eq!(duplicate.ownership, Ownership::Cut);
    assert_ne!(duplicate.branch, first.branch);
    assert_eq!(
        git_out(&fixture.worktree(&duplicate), &["rev-parse", "HEAD"]),
        git_out(&fixture.root, &["rev-parse", "octocat/fix-login"])
    );
    daemon.close();
}

/// Checks a branch-only rename, an adopted branch, and a typed name across restart.
#[tokio::test]
async fn only_a_cut_branch_is_renamed() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (cut, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let (adopted, _) = create(&daemon, new_workspace(project.id, branch("feature", false)))
        .await
        .unwrap();
    let rename = |workspace, name: Option<&str>, branch: Option<&str>| Request::RenameWorkspace {
        workspace,
        name: name.map(str::to_owned),
        branch: branch.map(str::to_owned),
    };
    let shouted = cut.name.as_str().to_uppercase();
    let Ok(Response::Workspace { summary, .. }) =
        daemon.request(rename(cut.id, Some(&shouted), None)).await
    else {
        panic!("a rename to the same slug was refused");
    };
    assert_eq!(summary.branch, cut.branch);

    let renamed = daemon
        .request(rename(cut.id, None, Some("octocat/fix-login")))
        .await;
    let pinned = daemon
        .request(rename(adopted.id, None, Some("other")))
        .await;
    let named = daemon
        .request(rename(adopted.id, Some("New name"), None))
        .await;

    let Ok(Response::Workspace { summary, .. }) = renamed else {
        panic!("{renamed:?}");
    };
    assert_eq!(summary.branch.as_str(), "octocat/fix-login");
    assert_eq!(summary.name.as_str(), "Fix login");
    assert!(git_ok(
        &fixture.root,
        &["rev-parse", "--verify", "refs/heads/octocat/fix-login"]
    ));
    assert!(!git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{}", cut.branch)
        ]
    ));
    assert_eq!(
        pinned,
        Err(Failure::BranchPinned {
            branch: adopted.branch.clone()
        })
    );
    let Ok(Response::Workspace { summary, .. }) = named else {
        panic!("{named:?}");
    };
    assert_eq!(summary.name.as_str(), "New name");
    assert_eq!(summary.branch.as_str(), "feature");
    let Ok(Response::Workspace { summary, .. }) =
        daemon.request(rename(cut.id, Some("my-name"), None)).await
    else {
        panic!("typed rename was refused");
    };
    assert_eq!(summary.name.as_str(), "my-name");
    daemon.close();

    let daemon = fixture.open();
    let Ok(Response::Workspace { summary, .. }) = daemon.request(rename(cut.id, None, None)).await
    else {
        panic!("renamed Workspace was not reloaded");
    };
    assert_eq!(summary.name.as_str(), "my-name");
    assert!(summary.branch.as_str().ends_with("/my-name"));
    daemon.close();
}

/// The user's own name renames the cut branch after it, as git has it.
#[tokio::test]
async fn the_first_prompt_names_a_cut_workspace_once() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let cut = workspace(&daemon, &fixture).await;
    let propose = |prompt: &str| Request::ProposeName {
        workspace: cut.id,
        prompt: prompt.to_owned(),
    };

    let first = daemon
        .request(propose("Add a dark mode toggle"))
        .await
        .unwrap();
    let second = daemon
        .request(propose("Something else entirely"))
        .await
        .unwrap();
    daemon
        .request(Request::RenameWorkspace {
            workspace: cut.id,
            name: Some("Mine".to_owned()),
            branch: None,
        })
        .await
        .unwrap();
    let after_user = daemon.request(propose("Yet another name")).await.unwrap();

    let Response::Workspace { summary, notices } = first else {
        panic!("{first:?}");
    };
    assert!(notices.is_empty(), "{notices:?}");
    assert_eq!(summary.name.as_str(), "Add dark mode toggle");
    assert_eq!(summary.branch.as_str(), "octocat/add-dark-mode-toggle");
    assert!(summary.naming.provisional && !summary.naming.named && !summary.naming.placeholder);
    let Response::Workspace { summary, notices } = second else {
        panic!("{second:?}");
    };
    assert_eq!(notices, [Notice::NameKept]);
    assert_eq!(summary.name.as_str(), "Add dark mode toggle");
    let Response::Workspace { summary, notices } = after_user else {
        panic!("{after_user:?}");
    };
    assert_eq!(notices, [Notice::NameKept]);
    assert_eq!(summary.name.as_str(), "Mine");
    assert_eq!(summary.branch.as_str(), "octocat/mine");
    assert!(git_ok(
        &fixture.root,
        &["rev-parse", "--verify", "refs/heads/octocat/mine"]
    ));
    assert!(!git_ok(
        &fixture.root,
        &[
            "rev-parse",
            "--verify",
            "refs/heads/octocat/add-dark-mode-toggle"
        ]
    ));
    daemon.close();
}

#[tokio::test]
async fn an_issue_names_its_workspace_from_its_title() {
    let fixture = Fixture::new();
    fixture.issue(12, "Fix the login page");
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let (summary, _) = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: None,
                number: 12,
                assigned_ok: false,
                id: None,
            },
        ),
    )
    .await
    .unwrap();
    let missing = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: None,
                number: 13,
                assigned_ok: false,
                id: None,
            },
        ),
    )
    .await;

    assert_eq!(summary.ownership, Ownership::Cut);
    assert_eq!(summary.name.as_str(), "Fix login page");
    assert_eq!(summary.branch.as_str(), "octocat/fix-login-page");
    assert_eq!(missing, Err(Failure::IssueNotFound { number: 13 }));
    daemon.close();
}

/// The source names the forge's id the user saw: another issue under that
/// number makes nothing, and the same one under a renamed repository does.
#[tokio::test]
async fn an_issue_source_holds_to_the_forge_id() {
    let fixture = Fixture::new();
    let renamed = r#"{"number":12,"id":"I_12","title":"Fix the login page",
        "url":"https://github.com/octocat/demo/issues/12","state":"OPEN","assignees":[]}"#;
    for file in ["issue-12.json", "issue-octocat-old-demo-12.json"] {
        fs::write(fixture.gh.join(file), renamed).unwrap();
    }
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let ask = |repo: Option<&str>, id: &str| {
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: repo.map(str::to_owned),
                number: 12,
                assigned_ok: false,
                id: Some(id.to_owned()),
            },
        )
    };

    for repo in [None, Some("octocat/old-demo")] {
        let replaced = create(&daemon, ask(repo, "I_99")).await;
        assert_eq!(replaced, Err(Failure::IssueNotFound { number: 12 }));
    }
    assert!(!git_ok(
        &fixture.root,
        &["rev-parse", "--verify", "refs/heads/octocat/fix-login-page"]
    ));
    let (summary, _) = create(&daemon, ask(Some("octocat/old-demo"), "I_12"))
        .await
        .unwrap();

    assert_eq!(summary.branch.as_str(), "octocat/fix-login-page");
    daemon.close();
}

/// Checks display names and the original slug allocation for explicit names.
#[tokio::test]
async fn a_name_given_at_create_names_the_folder_and_a_cut_branch() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let named = |name: &str, source| NewWorkspace {
        id: None,
        name: Some(name.to_owned()),
        ..new_workspace(project.id, source)
    };
    let folder = |slug: &str| fixture.places.workspaces().join("demo").join(slug);

    let (cut, _) = create(&daemon, named("dark_mode", SourceRequest::DefaultBranch))
        .await
        .unwrap();
    let (again, _) = create(&daemon, named("dark_mode", SourceRequest::DefaultBranch))
        .await
        .unwrap();
    let (adopted, _) = create(&daemon, named("dark_mode", branch("feature", false)))
        .await
        .unwrap();

    assert_eq!(cut.name.as_str(), "Dark mode");
    assert!(!cut.naming.placeholder);
    assert_eq!(cut.branch.as_str(), "octocat/dark-mode");
    assert_eq!(fixture.worktree(&cut), folder("dark-mode"));
    assert_eq!(again.branch.as_str(), "octocat/dark-mode-2");
    assert_eq!(fixture.worktree(&again), folder("dark-mode-2"));
    assert_eq!(adopted.branch.as_str(), "feature");
    assert_eq!(fixture.worktree(&adopted), folder("dark-mode-3"));

    let long = NewWorkspace {
        name: Some(format!("aa_290_{}.v2", "x".repeat(54))),
        ..new_workspace(project.id, SourceRequest::DefaultBranch)
    };
    let (long, _) = create(&daemon, long).await.unwrap();
    assert_eq!(long.name.as_str(), format!("AA-290 X{}.v2", "x".repeat(53)));
    assert_eq!(long.branch.as_str(), "octocat/aa-290");
    assert_eq!(fixture.worktree(&long), folder("aa-290"));
    let (spaced, _) = create(&daemon, named(" fix-login ", SourceRequest::DefaultBranch))
        .await
        .unwrap();
    assert_eq!(spaced.name.as_str(), "Fix login");
    assert_eq!(spaced.branch.as_str(), "octocat/fix-login");
    assert_eq!(fixture.worktree(&spaced), folder("fix-login"));
    let (punctuation, _) = create(&daemon, named("---", SourceRequest::DefaultBranch))
        .await
        .unwrap();
    assert_eq!(punctuation.name.as_str(), "---");
    daemon.close();
}

#[tokio::test]
async fn a_new_worktree_gets_only_ignored_env_files_by_default() {
    let fixture = Fixture::new();
    fs::write(
        fixture.root.join(".env.example"),
        "KEY=changed in the root\n",
    )
    .unwrap();
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;

    let worktree = fixture.worktree(&summary);
    assert_eq!(
        fs::read_to_string(worktree.join(".env.local")).unwrap(),
        "SECRET=root\n"
    );
    assert_eq!(
        fs::read_to_string(worktree.join(".env.example")).unwrap(),
        "KEY=example\n"
    );
    assert!(!worktree.join("secret.txt").exists());
    assert!(!worktree.join("node_modules").exists());
    daemon.close();
}

#[tokio::test]
async fn the_first_layer_that_declares_files_to_copy_wins() {
    let fixture = Fixture::new();
    fs::create_dir_all(&fixture.places.config_dir).unwrap();
    fs::write(
        fixture.places.config_file(),
        r#"{"schemaVersion": 1, "repositoryDefaults": {"filesToCopy": ["secret.txt"]}}"#,
    )
    .unwrap();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let copied = |worktree: &std::path::Path| {
        [
            "secret.txt",
            "app.local.yml",
            "node_modules/pkg/index.js",
            ".env.local",
        ]
        .into_iter()
        .filter(|file| worktree.join(file).exists())
        .collect::<Vec<_>>()
    };
    let new = || new_workspace(project.id, SourceRequest::DefaultBranch);

    let (from_config, _) = create(&daemon, new()).await.unwrap();
    daemon
        .request(Request::SetPersonalSetting {
            project: project.id,
            setting: PersonalSetting::FileIncludeGlobs(Some(vec!["*.local.yml".to_owned()])),
        })
        .await
        .unwrap();
    let (from_personal, _) = create(&daemon, new()).await.unwrap();
    fixture.write_settings("file_include_globs = [\"node_modules/\"]\n");
    fixture.push_main("copy node_modules");
    let (from_committed, _) = create(&daemon, new()).await.unwrap();
    fs::write(
        fixture.root.join(".worktreeinclude"),
        "# legacy\n.env.local\n",
    )
    .unwrap();
    let (from_include, _) = create(&daemon, new()).await.unwrap();

    assert_eq!(copied(&fixture.worktree(&from_config)), ["secret.txt"]);
    assert_eq!(copied(&fixture.worktree(&from_personal)), ["app.local.yml"]);
    assert_eq!(
        copied(&fixture.worktree(&from_committed)),
        ["node_modules/pkg/index.js"]
    );
    assert_eq!(copied(&fixture.worktree(&from_include)), [".env.local"]);
    daemon.close();
}

#[tokio::test]
async fn a_project_opens_in_place_once_and_is_removed_without_its_files() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let again = add_project(&daemon, &fixture.root).await;
    let inside = daemon
        .request(Request::AddProject {
            path: fixture.root.join("node_modules"),
        })
        .await;
    let (live, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let busy = daemon
        .request(Request::RemoveProject {
            project: project.id,
        })
        .await;
    daemon
        .request(Request::DeleteWorkspace { workspace: live.id })
        .await
        .unwrap();
    let removed = daemon
        .request(Request::RemoveProject {
            project: project.id,
        })
        .await;
    let projects = daemon.request(Request::ListProjects).await;

    assert_eq!(again, project);
    assert!(!project.cloned);
    assert!(
        matches!(inside, Err(Failure::NotRepositoryRoot { .. })),
        "{inside:?}"
    );
    assert_eq!(busy, Err(Failure::ProjectHasWorkspaces { count: 1 }));
    assert_eq!(removed, Ok(Response::Done));
    assert_eq!(
        projects,
        Ok(Response::Projects {
            projects: Vec::new()
        })
    );
    assert!(fixture.root.join(".git").exists());
    daemon.close();
}

#[tokio::test]
async fn a_cloned_project_goes_under_repos() {
    let fixture = Fixture::new();
    let daemon = fixture.open();

    let cloned = daemon
        .request(Request::CloneProject {
            repository: "octocat/demo".to_owned(),
            destination: None,
        })
        .await;
    let again = daemon
        .request(Request::CloneProject {
            repository: "octocat/demo".to_owned(),
            destination: None,
        })
        .await;

    let Ok(Response::Project { project }) = cloned else {
        panic!("{cloned:?}");
    };
    assert!(project.cloned);
    assert_eq!(project.remote.as_deref(), Some("octocat/demo"));
    assert_eq!(
        project.path,
        fs::canonicalize(fixture.places.repos().join("demo")).unwrap()
    );
    assert!(project.path.join(".git").exists());
    assert!(matches!(again, Err(Failure::CloneDestinationExists { .. })));
    let log = fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(log.contains("repo clone octocat/demo"), "{log}");
    daemon.close();
}

#[tokio::test]
async fn clone_cannot_adopt_an_incomplete_checkout_and_releases_a_failed_claim() {
    use std::os::unix::fs::PermissionsExt as _;

    let fixture = Fixture::new();
    let config = fixture.config();
    fs::remove_file(&config.gh).unwrap();
    fs::write(
        &config.gh,
        r#"#!/bin/sh
set -eu
case "$1" in api) echo octocat; exit 0 ;; esac
case "$4" in */Demo) exit 2 ;; esac
git init -q "$4"
git -C "$4" remote add origin https://github.com/octocat/demo
touch "$4/origin-ready"
while [ ! -f "$4/release" ]; do sleep 0.02; done
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(&config.gh, fs::Permissions::from_mode(0o700)).unwrap();
    let daemon = ensemblr_daemon::testing::InProcess::open(config).unwrap();
    let destination = fixture.places.repos().join("demo");
    let request = |repository: &str| Request::CloneProject {
        repository: repository.to_owned(),
        destination: None,
    };
    let compete = async {
        let marker = destination.join("origin-ready");
        tokio::time::timeout(PATIENCE, async {
            while !marker.exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        let same_case = daemon.request(request("octocat/demo")).await;
        let different_case = daemon.request(request("octocat/Demo")).await;
        fs::write(destination.join("release"), "").unwrap();
        (same_case, different_case)
    };
    let (first, (same_case, different_case)) =
        tokio::join!(daemon.request(request("octocat/demo")), compete);
    assert!(matches!(first, Err(Failure::GhFailed { .. })), "{first:?}");
    assert_eq!(
        same_case,
        Err(Failure::CloneDestinationExists {
            path: destination.clone()
        })
    );
    assert_eq!(
        different_case,
        Err(Failure::CloneDestinationExists {
            path: fixture.places.repos().join("Demo")
        })
    );
    let retry = daemon.request(request("octocat/demo")).await;
    assert!(matches!(retry, Ok(Response::Project { .. })), "{retry:?}");
    daemon.close();
}

#[tokio::test]
async fn clone_adopts_an_existing_checkout_with_the_same_origin() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let destination = fixture.places.repos().join("demo");
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::rename(&fixture.root, &destination).unwrap();
    git(
        &destination,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:Octocat/Demo.git",
        ],
    );
    fs::write(destination.join("README.md"), "local edits").unwrap();
    let config = fs::read(destination.join(".git/config")).unwrap();
    let refs = git_out(&destination, &["show-ref", "--head"]);

    let request = |repository: &str| Request::CloneProject {
        repository: repository.to_owned(),
        destination: None,
    };
    let (one, two) = tokio::join!(
        daemon.request(request("https://github.com/octocat/demo")),
        daemon.request(request("octocat/demo"))
    );
    assert!(matches!(one, Ok(Response::Project { .. })), "{one:?}");
    assert_eq!(
        two,
        Err(Failure::CloneDestinationExists {
            path: destination.clone()
        })
    );

    let mut id = None;
    for repository in ["https://github.com/octocat/demo", "octocat/demo"] {
        let result = daemon
            .request(Request::CloneProject {
                repository: repository.to_owned(),
                destination: None,
            })
            .await;
        let Ok(Response::Project { project }) = result else {
            panic!("{result:?}");
        };
        assert!(!project.cloned);
        assert_eq!(project.path, fs::canonicalize(&destination).unwrap());
        assert_eq!(*id.get_or_insert(project.id), project.id);
    }

    assert_eq!(fs::read(destination.join(".git/config")).unwrap(), config);
    assert_eq!(git_out(&destination, &["show-ref", "--head"]), refs);
    assert_eq!(
        fs::read_to_string(destination.join("README.md")).unwrap(),
        "local edits"
    );
    let calls = fs::read_to_string(fixture.gh.join("log")).unwrap_or_default();
    assert!(!calls.contains("repo clone"), "{calls}");
    daemon.close();
}

#[tokio::test]
async fn clone_refuses_occupied_destinations_without_a_matching_checkout() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:octocat/demo.git",
        ],
    );
    let repos = fixture.places.repos();
    let nested = fixture.root.join("demo");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(repos.join("plain")).unwrap();
    fs::write(repos.join("file"), "keep me").unwrap();
    std::os::unix::fs::symlink(repos.join("missing"), repos.join("broken")).unwrap();
    fs::create_dir_all(repos.join("other")).unwrap();
    git(&repos.join("other"), &["init", "-q"]);
    git(
        &repos.join("other"),
        &[
            "remote",
            "add",
            "origin",
            "git@github.com:someone/other.git",
        ],
    );
    fs::create_dir_all(repos.join("no-origin")).unwrap();
    git(&repos.join("no-origin"), &["init", "-q"]);

    std::os::unix::fs::symlink(&fixture.root, repos.join("demo")).unwrap();

    for (name, parent, repository) in [
        ("other", &repos, "octocat/other"),
        ("no-origin", &repos, "octocat/no-origin"),
        ("plain", &repos, "octocat/plain"),
        ("file", &repos, "octocat/file"),
        ("broken", &repos, "octocat/broken"),
        ("demo", &fixture.root, "octocat/demo"),
        ("demo", &repos, "octocat/demo"),
    ] {
        let result = daemon
            .request(Request::CloneProject {
                repository: repository.to_owned(),
                destination: Some(parent.clone()),
            })
            .await;
        assert_eq!(
            result,
            Err(Failure::CloneDestinationExists {
                path: parent.join(name)
            })
        );
    }
    assert_eq!(
        daemon.request(Request::ListProjects).await,
        Ok(Response::Projects {
            projects: Vec::new()
        })
    );
    assert_eq!(fs::read_to_string(repos.join("file")).unwrap(), "keep me");
    let calls = fs::read_to_string(fixture.gh.join("log")).unwrap_or_default();
    assert!(!calls.contains("repo clone"), "{calls}");
    daemon.close();
}

#[tokio::test]
async fn a_new_workspace_gets_its_port_from_the_configured_range() {
    let fixture = Fixture::new();
    let daemon = ensemblr_daemon::testing::InProcess::open(ensemblr_daemon::Config {
        ports: 50000..=50019,
        ..fixture.config()
    })
    .unwrap();
    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    let env = fs::read_to_string(&fixture.env_dump).unwrap();
    let port: u16 = env
        .lines()
        .find_map(|line| line.strip_prefix("ENSEMBLR_PORT="))
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        (50000..=50019).contains(&port) && (port - 50000).is_multiple_of(10),
        "{port}"
    );
    daemon.close();
}

#[tokio::test]
async fn the_setup_script_gets_the_workspace_variables_and_no_inherited_ones() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let summary = workspace(&daemon, &fixture).await;

    assert_eq!(setup_done(&daemon, summary.id).await, SetupState::Succeeded);
    assert_eq!(fixture.setup_runs(), 1);
    let env = fs::read_to_string(&fixture.env_dump).unwrap();
    let var = |name: &str| {
        env.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .map(str::to_owned)
    };
    assert!(!env.contains("ENSEMBLR_CONTROL"), "{env}");
    for name in ensemblr_core::product::Channel::Release
        .spec()
        .environment
        .variables()
    {
        assert!(var(name).is_none(), "{name} reached a setup script: {env}");
    }
    assert_eq!(
        var("ENSEMBLR_ROOT_PATH").as_deref(),
        fixture.places.root.to_str()
    );
    let worktree = fixture.worktree(&summary);
    assert_eq!(var("ENSEMBLR_WORKSPACE_PATH").as_deref(), worktree.to_str());
    assert_eq!(
        var("ENSEMBLR_WORKSPACE_NAME").as_deref(),
        Some(summary.name.as_str())
    );
    assert_eq!(var("ENSEMBLR_DEFAULT_BRANCH").as_deref(), Some("main"));
    let port: u16 = var("ENSEMBLR_PORT").unwrap().parse().unwrap();
    assert!((41000..=41999).contains(&port), "{port}");
    let gh_env = fs::read_to_string(fixture.gh.join("env")).unwrap();
    assert!(!gh_env.contains("ENSEMBLR_"), "{gh_env}");
    daemon.close();
}

#[tokio::test]
async fn an_edit_to_config_json_applies_to_the_next_workspace() {
    let fixture = Fixture::new();
    let daemon = ensemblr_daemon::testing::InProcess::open(ensemblr_daemon::Config {
        watch_files: true,
        ..fixture.config()
    })
    .unwrap();
    let project = add_project(&daemon, &fixture.root).await;
    let replacement = fixture.places.config_dir.join("config.json.tmp");
    fs::write(
        &replacement,
        r#"{"schemaVersion": 1, "app": {"git": {"branchPrefixSource": "custom", "branchPrefixCustom": "mine/"}}}"#,
    )
    .unwrap();

    fs::rename(&replacement, fixture.places.config_file()).unwrap();

    let deadline = Instant::now() + PATIENCE;
    loop {
        let (summary, _) = create(
            &daemon,
            new_workspace(project.id, SourceRequest::DefaultBranch),
        )
        .await
        .unwrap();
        if summary.branch.as_str().starts_with("mine/") {
            break;
        }
        assert!(Instant::now() < deadline, "config.json wasn't read again");
        daemon
            .request(Request::DeleteWorkspace {
                workspace: summary.id,
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    daemon.close();
}

/// Cuts a Workspace of `project`, whose checkout is `root`, and names the
/// folder under `workspaces/` its worktree landed in.
#[expect(clippy::unwrap_used, reason = "a broken fixture fails here")]
async fn lands_in(
    daemon: &ensemblr_daemon::testing::InProcess,
    project: ProjectId,
    root: &std::path::Path,
) -> String {
    let (summary, _) = create(daemon, new_workspace(project, SourceRequest::DefaultBranch))
        .await
        .unwrap();
    let listed = git_out(root, &["worktree", "list", "--porcelain"]);
    let held = format!("branch refs/heads/{}", summary.branch.as_str());
    let worktree = listed
        .split("\n\n")
        .find(|block| block.lines().any(|line| line == held))
        .and_then(|block| block.lines().next()?.strip_prefix("worktree "))
        .map(std::path::Path::new)
        .unwrap();
    let folder = worktree.parent().unwrap().file_name().unwrap();
    folder.to_str().unwrap().to_owned()
}

/// A second clone of the fixture's origin, in a folder also named `demo`.
#[expect(clippy::unwrap_used, reason = "a broken fixture fails here")]
fn namesake(fixture: &Fixture) -> PathBuf {
    let root = fixture.root.parent().unwrap().join("other/demo");
    fs::create_dir_all(root.parent().unwrap()).unwrap();
    git(
        &fixture.seed,
        &[
            "clone",
            "--quiet",
            support::path(&fixture.origin),
            support::path(&root),
        ],
    );
    root
}

#[tokio::test]
async fn a_project_added_again_gets_its_plain_folder_back() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let first = add_project(&daemon, &fixture.root).await;
    let (summary, _) = create(
        &daemon,
        new_workspace(first.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    daemon
        .request(Request::DeleteWorkspace {
            workspace: summary.id,
        })
        .await
        .unwrap();
    daemon
        .request(Request::RemoveProject { project: first.id })
        .await
        .unwrap();

    let again = add_project(&daemon, &fixture.root).await;

    assert_eq!(lands_in(&daemon, again.id, &fixture.root).await, "demo");
    daemon.close();
}

#[tokio::test]
async fn leftovers_that_are_no_worktree_stay_in_the_reused_folder() {
    let fixture = Fixture::new();
    let folder = fixture.places.workspaces().join("demo");
    let leftovers = [
        ".DS_Store",
        "stray.txt",
        "balakirev/.context/setup.local.json",
    ]
    .map(|name| folder.join(name));
    for leftover in &leftovers {
        fs::create_dir_all(leftover.parent().unwrap()).unwrap();
        fs::write(leftover, "left\n").unwrap();
    }
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let landed = lands_in(&daemon, project.id, &fixture.root).await;

    assert_eq!(landed, "demo");
    for leftover in &leftovers {
        assert_eq!(fs::read_to_string(leftover).unwrap(), "left\n");
    }
    daemon.close();
}

#[tokio::test]
async fn a_file_a_symlink_or_a_case_variant_at_the_name_is_not_reused() {
    for kind in ["file", "symlink", "case variant"] {
        let fixture = Fixture::new();
        let folder = fixture.places.workspaces().join("demo");
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        match kind {
            "symlink" => {
                let elsewhere = fixture.root.parent().unwrap().join("elsewhere");
                fs::create_dir(&elsewhere).unwrap();
                std::os::unix::fs::symlink(elsewhere, &folder).unwrap();
            }
            "file" => fs::write(&folder, "a file\n").unwrap(),
            _ => fs::create_dir(folder.with_file_name("Demo")).unwrap(),
        }
        let daemon = fixture.open();
        let project = add_project(&daemon, &fixture.root).await;

        let landed = lands_in(&daemon, project.id, &fixture.root).await;

        assert_eq!(landed, "demo-2", "{kind}");
        daemon.close();
    }
}

#[tokio::test]
async fn a_checkout_at_the_name_is_not_reused() {
    let fixture = Fixture::new();
    let own = fixture.places.workspaces().join("demo");
    fs::create_dir_all(own.parent().unwrap()).unwrap();
    git(
        &fixture.seed,
        &[
            "clone",
            "--quiet",
            support::path(&fixture.origin),
            support::path(&own),
        ],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &own).await;

    assert_eq!(lands_in(&daemon, project.id, &own).await, "demo-2");
    daemon.close();
}

#[tokio::test]
async fn two_projects_of_one_name_get_a_folder_each() {
    let fixture = Fixture::new();
    let other = namesake(&fixture);
    let daemon = fixture.open();

    let first = add_project(&daemon, &fixture.root).await;
    let second = add_project(&daemon, &other).await;

    assert_eq!(lands_in(&daemon, second.id, &other).await, "demo-2");
    assert_eq!(lands_in(&daemon, first.id, &fixture.root).await, "demo");
    daemon.close();
}

#[tokio::test]
async fn a_folder_holding_another_repositorys_worktree_is_not_reused() {
    let fixture = Fixture::new();
    let other = namesake(&fixture);
    let theirs = fixture.places.workspaces().join("demo/theirs");
    git(
        &other,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            support::path(&theirs),
        ],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    assert_eq!(lands_in(&daemon, project.id, &fixture.root).await, "demo-2");
    daemon.close();
}
