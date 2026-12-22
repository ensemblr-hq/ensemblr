//! GitLab Create from reads and fork refusal through daemon requests.
#[allow(dead_code, reason = "support is shared across test binaries")]
mod support;
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, GlabCommand, NewWorkspace, Request, Response, ReviewFailure, SourceRequest,
};
use support::{Fixture, add_project, create, git, new_workspace};

/// Verifies gitlab lists project local iids and refuses a fork before fetching.
#[tokio::test]
async fn gitlab_lists_project_local_iids_and_refuses_a_fork_before_fetching() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/nested/repo.git",
        ],
    );
    fixture.gitlab_get("projects/group%2Fnested%2Frepo/merge_requests", r#"[{"id":9001,"iid":7,"title":"Fix","web_url":"https://gitlab.com/group/nested/repo/-/merge_requests/7","source_branch":"feature","target_branch":"main","source_project_id":4,"target_project_id":5,"state":"opened","updated_at":"2026-12-01T00:00:00Z"}]"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let answer = daemon
        .request(Request::ListPullRequests {
            project: project.id,
            every_state: false,
            search: String::new(),
        })
        .await
        .unwrap();
    let Response::PullRequests { pull_requests } = answer else {
        panic!("unexpected response")
    };
    assert_eq!(pull_requests[0].number, 7);
    assert!(pull_requests[0].cross_repository);
    assert_eq!(
        create(
            &daemon,
            new_workspace(project.id, SourceRequest::PullRequest { number: 7 })
        )
        .await
        .unwrap_err(),
        Failure::PullRequestFromFork { number: 7 }
    );
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(log.contains("iids%5B%5D=7"));
}

/// Verifies gitlab issue lists use iid instead of global id.
#[tokio::test]
async fn gitlab_issue_lists_use_iid_instead_of_global_id() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/repo.git",
        ],
    );
    fixture.gitlab_get("projects/group%2Frepo/issues", r#"[{"id":9001,"iid":3,"title":"Fix issue","web_url":"https://gitlab.com/group/repo/-/issues/3","state":"closed","updated_at":"2026-12-01T00:00:00Z"}]"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let Response::Issues { issues } = daemon
        .request(Request::ListIssues {
            project: project.id,
            search: String::new(),
        })
        .await
        .unwrap()
    else {
        panic!("unexpected response")
    };
    assert_eq!(issues[0].number, 3);
    assert!(issues[0].closed);
}

/// Verifies clone accepts nested gitlab paths and reports missing remote.
#[tokio::test]
async fn clone_accepts_nested_gitlab_paths_and_reports_missing_remote() {
    let fixture = Fixture::new();
    let remote = fixture.glab.join("remotes/group/nested/repo.git");
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    std::fs::create_dir_all(remote.parent().unwrap()).unwrap();
    git(
        fixture.temp.path(),
        &[
            "clone",
            "--bare",
            fixture.origin.to_str().unwrap(),
            remote.to_str().unwrap(),
        ],
    );
    let daemon = fixture.open();
    let answer = daemon
        .request(Request::CloneProject {
            repository: "gitlab.com/group/nested/repo".into(),
            destination: Some(fixture.temp.path().join("clones")),
        })
        .await
        .unwrap();
    let Response::Project { project } = answer else {
        panic!("unexpected response")
    };
    assert!(project.path.join(".git").exists());
    assert_eq!(project.forge.unwrap().host, "gitlab.com");
    let failed = daemon
        .request(Request::CloneProject {
            repository: "gitlab.com/group/missing".into(),
            destination: None,
        })
        .await;
    assert!(matches!(
        failed,
        Err(Failure::GlabFailed {
            command: GlabCommand::RepoClone,
            ..
        })
    ));
    for repository in [
        "ftp://evilgithub.com/group/repo",
        "https://secret@gitlab.com/group/repo",
        "https://gitlab.com/group/repo?token=secret",
    ] {
        assert!(matches!(
            daemon
                .request(Request::CloneProject {
                    repository: repository.into(),
                    destination: None
                })
                .await,
            Err(Failure::InvalidRequest { .. })
        ));
    }
}

/// Verifies numeric merge request search uses project local iids without text search.
#[tokio::test]
async fn numeric_merge_request_search_uses_project_local_iids_without_text_search() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/repo.git",
        ],
    );
    fixture.gitlab_get("projects/group%2Frepo/merge_requests", "[]");
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    daemon
        .request(Request::ListPullRequests {
            project: project.id,
            every_state: true,
            search: "42".into(),
        })
        .await
        .unwrap();
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    let call = log
        .lines()
        .find(|line| line.contains("/merge_requests?"))
        .unwrap();
    assert!(call.contains("iids%5B%5D=42"));
    assert!(!call.contains("search="));
}

/// Repeated settings reads reuse the GitLab username obtained for that host.
#[tokio::test]
async fn gitlab_username_is_cached_across_repository_settings_reads() {
    use ensemblr_protocol::settings::SettingsRequest;
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/repo.git",
        ],
    );
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    for _ in 0..2 {
        daemon
            .request(Request::Settings(SettingsRequest::ReadRepoSettings {
                project: project.id,
                workspace: None,
            }))
            .await
            .unwrap();
    }
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert_eq!(
        log.lines()
            .filter(|line| line.ends_with("GET user"))
            .count(),
        1
    );
    daemon.close();
}

/// An upstream Backlog issue can create a Workspace, while an unrelated repository is refused.
#[tokio::test]
async fn cached_upstream_issue_selection_is_accepted_and_unknown_repository_is_refused() {
    use ensemblr_protocol::IntegrationsRequest;
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/fork.git",
        ],
    );
    write_project_settings(&fixture, "[git]\nshow_upstream_issues = true\n").unwrap();
    fixture.gitlab_get(
        "projects/group%2Ffork",
        r#"{"id":7,"path_with_namespace":"group/fork","forked_from_project":{"id":8}}"#,
    );
    fixture.gitlab_get(
        "projects/8",
        r#"{"id":8,"path_with_namespace":"upstream/repo","issues_enabled":true}"#,
    );
    fixture.gitlab_get("projects/8/issues", r#"[{"iid":3,"title":"Fix upstream","web_url":"https://gitlab.com/upstream/repo/-/issues/3","labels":[],"updated_at":"2026-12-01T00:00:00Z"}]"#);
    fixture.gitlab_get("projects/upstream%2Frepo/issues", r#"[{"iid":3,"title":"Fix upstream","web_url":"https://gitlab.com/upstream/repo/-/issues/3","state":"opened","assignees":[]}]"#);
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    daemon
        .request(Request::Integrations(
            IntegrationsRequest::RefreshTrackers { force: true },
        ))
        .await
        .unwrap();
    let refused = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: Some("gitlab.com/unknown/repo".into()),
                number: 3,
            },
        ),
    )
    .await;
    assert!(matches!(refused, Err(Failure::InvalidRequest { field }) if field == "source.repo"));
    let (workspace, _) = create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: Some("gitlab.com/upstream/repo".into()),
                number: 3,
            },
        ),
    )
    .await
    .unwrap();
    assert!(workspace.branch.as_str().starts_with("gitlab-user/"));
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(
        log.lines()
            .any(|line| line.contains("projects/upstream%2Frepo/issues?")
                && line.contains("iids%5B%5D=3"))
    );
    daemon.close();
}

/// A fork's fresh clone, listing the fork's own issues, still takes the
/// issue of the parent GitLab names.
#[tokio::test]
async fn a_fork_takes_an_upstream_issue_without_the_setting() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/fork.git",
        ],
    );
    fixture.gitlab_get(
        "projects/group%2Ffork",
        r#"{"id":7,"path_with_namespace":"group/fork","forked_from_project":{"id":8}}"#,
    );
    fixture.gitlab_get(
        "projects/8",
        r#"{"id":8,"path_with_namespace":"upstream/repo","issues_enabled":true}"#,
    );
    fixture.gitlab_get("projects/7/issues", "[]");
    fixture.gitlab_get("projects/8/issues", r#"[{"iid":3,"title":"Fix upstream","web_url":"https://gitlab.com/upstream/repo/-/issues/3","labels":[],"updated_at":"2026-12-01T00:00:00Z"}]"#);
    fixture.gitlab_get("projects/upstream%2Frepo/issues", r#"[{"iid":3,"title":"Fix upstream","web_url":"https://gitlab.com/upstream/repo/-/issues/3","state":"opened","assignees":[]}]"#);
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: Some("gitlab.com/upstream/repo".into()),
                number: 3,
            },
        ),
    )
    .await
    .unwrap();
    daemon.close();
}

/// A fork's own issue, listed by a Machine without the setting, is still
/// taken where the setting lists the parent's.
#[tokio::test]
async fn a_fork_takes_its_own_issue_on_a_machine_listing_upstream() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/fork.git",
        ],
    );
    write_project_settings(&fixture, "[git]\nshow_upstream_issues = true\n").unwrap();
    fixture.gitlab_get("projects/group%2Ffork/issues", r#"[{"iid":3,"title":"Fix the fork","web_url":"https://gitlab.com/group/fork/-/issues/3","state":"opened","assignees":[]}]"#);
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    create(
        &daemon,
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: Some("gitlab.com/group/fork".into()),
                number: 3,
            },
        ),
    )
    .await
    .unwrap();
    daemon.close();
}

/// A forced self-managed GitLab host uses glab, while forge none suppresses that lookup.
#[tokio::test]
async fn repository_forge_setting_controls_username_lookup() {
    use ensemblr_protocol::settings::SettingsRequest;
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://self-managed.example/group/repo.git",
        ],
    );
    write_project_settings(&fixture, "[git]\nforge = 'gitlab'\n").unwrap();
    fixture.gitlab_get("user", r#"{"username":"self-managed-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    daemon
        .request(Request::Settings(SettingsRequest::ReadRepoSettings {
            project: project.id,
            workspace: None,
        }))
        .await
        .unwrap();
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(
        log.lines()
            .any(|line| line.contains("--hostname self-managed.example")
                && line.ends_with("GET user"))
    );
    write_project_settings(&fixture, "[git]\nforge = 'none'\n").unwrap();
    std::fs::write(fixture.glab.join("log"), "").unwrap();
    daemon
        .request(Request::Settings(SettingsRequest::ReadRepoSettings {
            project: project.id,
            workspace: None,
        }))
        .await
        .unwrap();
    let log = std::fs::read_to_string(fixture.glab.join("log")).unwrap();
    assert!(!log.lines().any(|line| line.ends_with("GET user")));
    daemon.close();
}

/// Writes committed project `settings` into `fixture`'s checkout, not its remote seed.
/// Returns an I/O failure when the checkout settings cannot be written.
fn write_project_settings(fixture: &Fixture, settings: &str) -> std::io::Result<()> {
    let directory = fixture.root.join(".ensemblr");
    std::fs::create_dir_all(&directory)?;
    std::fs::write(directory.join("settings.toml"), settings)
}

/// The list holds only the newest hundred issues and may be minutes old, so
/// the issue itself says whether a Workspace may be made from it.
#[tokio::test]
async fn a_gitlab_issue_says_itself_whether_it_is_taken() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/repo.git",
        ],
    );
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let ask = || {
        new_workspace(
            project.id,
            SourceRequest::Issue {
                repo: Some("gitlab.com/group/repo".into()),
                number: 3,
            },
        )
    };
    let row = |standing: &str| {
        format!(
            r#"[{{"iid":3,"title":"Just opened","web_url":"https://gitlab.com/group/repo/-/issues/3",{standing}}}]"#
        )
    };

    for standing in [
        r#""state":"closed","assignees":[]"#,
        r#""state":"opened","assignees":[{"id":4}]"#,
    ] {
        fixture.gitlab_get("projects/group%2Frepo/issues", &row(standing));
        let refused = create(&daemon, ask()).await;
        assert!(
            matches!(refused, Err(Failure::IssueNotOpen { number: 3 })),
            "{standing}: {refused:?}"
        );
    }
    fixture.gitlab_get(
        "projects/group%2Frepo/issues",
        &row(r#""state":"opened","assignees":[]"#),
    );
    create(&daemon, ask()).await.unwrap();
    daemon.close();
}

/// `origin` points elsewhere while `remote_origin` names the repository the
/// Backlog lists, so an issue of it can be created from.
#[tokio::test]
async fn an_issue_of_the_configured_remote_is_taken() {
    let fixture = Fixture::new();
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/fork.git",
        ],
    );
    git(
        &fixture.root,
        &["remote", "add", "team", "https://gitlab.com/team/repo.git"],
    );
    write_project_settings(&fixture, "[git]\nremote_origin = 'team'\n").unwrap();
    fixture.gitlab_get("projects/team%2Frepo/issues", r#"[{"iid":3,"title":"Fix the team's","web_url":"https://gitlab.com/team/repo/-/issues/3","state":"opened","assignees":[]}]"#);
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    create(&daemon, ask_of(project.id, "gitlab.com/team/repo"))
        .await
        .unwrap();
    daemon.close();
}

/// A reply with no state or no assignees says nothing of whether the issue
/// is open and unassigned, so it is a failed read.
#[tokio::test]
async fn a_gitlab_issue_read_with_no_state_or_assignees_is_a_failed_read() {
    let fixture = Fixture::new();
    let (daemon, project) = on_group_repo(&fixture).await;

    for standing in [r#""state":"opened""#, r#""assignees":[]"#] {
        fixture.gitlab_get(
            "projects/group%2Frepo/issues",
            &format!(
                r#"[{{"iid":3,"title":"Just opened","web_url":"https://gitlab.com/group/repo/-/issues/3",{standing}}}]"#
            ),
        );
        let refused = create(&daemon, ask_of(project, "gitlab.com/group/repo")).await;
        assert!(
            matches!(
                refused,
                Err(Failure::GlabFailed {
                    command: GlabCommand::Api,
                    ..
                })
            ),
            "{standing}: {refused:?}"
        );
    }
    daemon.close();
}

/// A rate limit or a missing sign-in on the numbered read keeps its words.
#[tokio::test]
async fn a_refused_gitlab_issue_read_says_what_to_repair() {
    let fixture = Fixture::new();
    let (daemon, project) = on_group_repo(&fixture).await;
    let read = |status| {
        fixture.write_api(
            Forge::Gitlab,
            "GET",
            "projects/group%2Frepo/issues",
            status,
            None,
            "{}",
        );
    };

    read(429);
    let limited = create(&daemon, ask_of(project, "gitlab.com/group/repo")).await;
    assert!(
        matches!(
            limited,
            Err(Failure::Review(ReviewFailure::GlabRateLimited { .. }))
        ),
        "{limited:?}"
    );
    read(401);
    let signed_out = create(&daemon, ask_of(project, "gitlab.com/group/repo")).await;
    assert!(
        matches!(
            signed_out,
            Err(Failure::Review(ReviewFailure::GlabNotAuthenticated { ref host })) if host == "gitlab.com"
        ),
        "{signed_out:?}"
    );
    daemon.close();
}

/// A daemon over `fixture`, its `origin` `gitlab.com/group/repo`, with that
/// Project added.
async fn on_group_repo(fixture: &Fixture) -> (InProcess, ProjectId) {
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://gitlab.com/group/repo.git",
        ],
    );
    fixture.gitlab_get("user", r#"{"username":"gitlab-user"}"#);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await.id;
    (daemon, project)
}

/// A Workspace of `project` from issue 3 of the repository `repo`.
fn ask_of(project: ProjectId, repo: &str) -> NewWorkspace {
    new_workspace(
        project,
        SourceRequest::Issue {
            repo: Some(repo.into()),
            number: 3,
        },
    )
}
