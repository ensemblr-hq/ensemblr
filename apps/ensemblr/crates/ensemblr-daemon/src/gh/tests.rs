use std::os::unix::fs::PermissionsExt as _;
use std::sync::Mutex;

use ensemblr_core::forge::Forge;
use ensemblr_core::paths::Places;
use ensemblr_protocol::{Failure, GhCommand, IssueInfo, PullRequestInfo, PullRequestState};

use super::{Listed, PullRequest, api, issue_list, parse, pr_list, repo_clone, search_words};
use crate::config::Config;

/// Verifies git never asks the clone's helper for another HTTPS authority.
#[tokio::test]
async fn clone_helper_answers_only_for_its_https_authority() {
    let dir = tempfile::tempdir().unwrap();
    let cli = dir.path().join("helper");
    let marker = dir.path().join("called");
    std::fs::write(
        &cli,
        format!(
            "#!/bin/sh\nprintf called > '{}'\nprintf 'username=test\\npassword=synthetic\\n'\n",
            marker.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = Config::new(Places::under(dir.path())).without_file_watching();
    config.glab = cli;
    let arguments = super::helper_arguments(
        &config,
        &super::CredentialHelper {
            forge: Forge::Gitlab,
            host: "gitlab.corp".to_owned(),
        },
    )
    .unwrap();
    for (host, expected) in [("other.example", false), ("gitlab.corp", true)] {
        let mut command = crate::spawn::command(&config, &config.git);
        command
            .args(&arguments)
            .args(["credential", "fill"])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env_remove("GIT_CONFIG_COUNT")
            .env_remove("GIT_CONFIG_PARAMETERS")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        let mut child = command.spawn().unwrap();
        tokio::io::AsyncWriteExt::write_all(
            &mut child.stdin.take().unwrap(),
            format!("protocol=https\nhost={host}\n\n").as_bytes(),
        )
        .await
        .unwrap();
        let output = child.wait_with_output().await.unwrap();
        assert_eq!(output.status.success(), expected, "{host}");
        assert_eq!(marker.exists(), expected, "{host}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).contains("synthetic"),
            expected
        );
    }
}

/// A clone pins origin using gh's supported command, and a failed pin keeps it.
#[tokio::test]
async fn a_cloned_fork_has_its_own_repository_as_ghs_default() {
    for status in [0, 1] {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let log = dir.path().join("pin");
        std::fs::write(&gh, format!("#!/bin/sh\ncase \"$1 $2\" in\n'repo clone') git init --quiet \"$4\" ;;\n'repo set-default') printf '%s\\n%s\\n' \"$*\" \"$PWD\" > '{}' ; exit {status} ;;\nesac\n", log.display())).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = Config::new(Places::under(dir.path())).without_file_watching();
        config.gh = gh;
        let destination = dir.path().join("kaneo");
        repo_clone(&config, "psoldunov/kaneo", &destination, &|_| {})
            .await
            .unwrap();
        assert!(destination.join(".git").exists());
        assert_eq!(
            std::fs::read_to_string(log).unwrap(),
            format!(
                "repo set-default origin\n{}\n",
                destination.canonicalize().unwrap().display()
            )
        );
    }
}

/// A `gh` that prints its arguments, then git's progress and a failure
/// on its error output, and fails.
const FAILING_GH: &str = r#"#!/bin/sh
printf 'args: %s\n' "$*"
printf "Cloning into '%s'...\nReceiving objects:  50%%\rReceiving objects: 100%%, done.\n" "$4" >&2
printf 'fatal: early EOF\n' >&2
exit 3
"#;

#[tokio::test]
async fn a_repository_with_a_leading_dash_is_never_handed_to_gh() {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh");
    std::fs::write(&gh, FAILING_GH).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = Config::new(Places::under(dir.path())).without_file_watching();
    config.gh = gh;
    let lines = Mutex::new(Vec::new());

    let cloned = repo_clone(
        &config,
        "--upstream-remote-name=x/repo",
        &dir.path().join("demo"),
        &|line| lines.lock().unwrap().push(line),
    )
    .await;

    assert_eq!(
        cloned,
        Err(Failure::InvalidRequest {
            field: "repository".to_owned()
        })
    );
    assert_eq!(lines.into_inner().unwrap().len(), 0, "gh never ran");
}

/// Verifies a URL clone passes its path and host to gh for protocol selection.
#[tokio::test]
async fn a_url_clone_uses_its_path_and_host() {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh");
    let script = FAILING_GH.replace(
        "printf 'args:",
        "printf 'host: %s\\n' \"$GH_HOST\"\nprintf 'args:",
    );
    std::fs::write(&gh, script).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = Config {
        gh,
        ..Config::new(Places::under(dir.path())).without_file_watching()
    };
    let destination = dir.path().join("demo");
    let lines = Mutex::new(Vec::new());
    let _result = repo_clone(
        &config,
        "https://github.example.com/owner/repo",
        &destination,
        &|line| {
            lines.lock().unwrap().push(line);
        },
    )
    .await;
    let lines = lines.into_inner().unwrap();
    assert!(
        lines
            .iter()
            .any(|line| line.text == "host: github.example.com")
    );
    assert!(lines.iter().any(|line| line.text
        == format!(
            "args: repo clone owner/repo {} -- --progress",
            destination.display()
        )));
}

#[tokio::test]
async fn a_clone_hands_over_its_log_line_by_line() {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh");
    std::fs::write(&gh, FAILING_GH).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = Config::new(Places::under(dir.path())).without_file_watching();
    config.gh = gh;
    let destination = dir.path().join("demo");
    let lines = Mutex::new(Vec::new());

    let cloned = repo_clone(&config, "octocat/demo", &destination, &|line| {
        lines.lock().unwrap().push(line);
    })
    .await;

    assert_eq!(
        cloned,
        Err(Failure::GhFailed {
            command: GhCommand::RepoClone,
            status: Some(3)
        })
    );
    let lines = lines.into_inner().unwrap();
    let shown = destination.display();
    assert_eq!(
        lines[0].text,
        format!("gh repo clone octocat/demo {shown} -- --progress")
    );
    let said = |text: &str| lines.iter().any(|line| line.text == text);
    assert!(said(&format!(
        "args: repo clone octocat/demo {shown} -- --progress"
    )));
    let errors: Vec<_> = lines
        .iter()
        .filter(|line| !line.open && !line.text.starts_with("args:"))
        .skip(1)
        .map(|line| (line.text.as_str(), line.problem))
        .collect();
    assert_eq!(
        errors,
        [
            (format!("Cloning into '{shown}'...").as_str(), false),
            ("Receiving objects: 100%, done.", false),
            ("fatal: early EOF", true),
        ]
    );
}

/// A `gh` that keeps its arguments, one a line, beside itself and
/// prints an open issue and a closed one.
const LISTING_GH: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$(dirname "$0")/args"
printf '[{"number":12,"title":"Slow search","url":"https://github.com/o/r/issues/12","state":"OPEN","updatedAt":"2026-10-28T12:00:00Z"},'
printf '{"number":9,"title":"Old search","url":"https://github.com/o/r/issues/9","state":"CLOSED","updatedAt":"2026-01-01T00:00:00Z"}]'
"#;

/// A `gh` that keeps its arguments, one a line, beside itself and
/// lists nothing.
const EMPTY_GH: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$(dirname "$0")/args"
printf '[]'
"#;

/// A folder holding `script` as `gh`, and a config that runs it.
fn fake_gh(script: &str) -> (tempfile::TempDir, Config) {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh");
    std::fs::write(&gh, script).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = Config::new(Places::under(dir.path())).without_file_watching();
    config.gh = gh;
    (dir, config)
}

#[tokio::test]
async fn issues_list_every_open_and_closed_one_with_the_typed_words_newest_first() {
    let (dir, config) = fake_gh(LISTING_GH);

    let issues = issue_list(&config, dir.path(), "o/r", true, "  slow search ")
        .await
        .unwrap();

    assert_eq!(
        issues,
        [
            IssueInfo {
                number: 12,
                title: "Slow search".to_owned(),
                url: "https://github.com/o/r/issues/12".to_owned(),
                closed: false,
                updated_at: "2026-10-28T12:00:00Z".to_owned(),
                forge: Some(Forge::Github),
            },
            IssueInfo {
                number: 9,
                title: "Old search".to_owned(),
                url: "https://github.com/o/r/issues/9".to_owned(),
                closed: true,
                updated_at: "2026-01-01T00:00:00Z".to_owned(),
                forge: Some(Forge::Github),
            },
        ]
    );
    let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "issue",
            "list",
            "--state",
            "all",
            "--limit",
            "100",
            "--search",
            "slow search sort:updated-desc",
            "--json",
            "number,title,url,state,updatedAt",
            "--repo",
            "o/r",
        ]
    );
    assert_eq!(search_words(""), "sort:updated-desc");
    assert_eq!(
        search_words(&"x".repeat(500)).len(),
        200 + " sort:updated-desc".len()
    );
}

#[tokio::test]
async fn a_pull_request_search_asks_for_every_state_newest_first_and_no_search_asks_none() {
    let (dir, config) = fake_gh(EMPTY_GH);
    let args = || std::fs::read_to_string(dir.path().join("args")).unwrap();
    let fields = "number,title,author,headRefName,baseRefName,url,isDraft,state,isCrossRepository,\
                  headRepository,headRepositoryOwner,updatedAt";

    let found = pr_list(&config, dir.path(), "o/r", true, " 247 ")
        .await
        .unwrap();
    let searched = args();
    let _open = pr_list(&config, dir.path(), "o/r", false, "  ")
        .await
        .unwrap();

    assert_eq!(found, Vec::<PullRequestInfo>::new());
    assert_eq!(
        searched.lines().collect::<Vec<_>>(),
        [
            "pr",
            "list",
            "--state",
            "all",
            "--limit",
            "200",
            "--search",
            "247 sort:updated-desc",
            "--json",
            fields,
            "--repo",
            "o/r",
        ]
    );
    assert_eq!(
        args().lines().collect::<Vec<_>>(),
        [
            "pr", "list", "--state", "open", "--limit", "200", "--json", fields, "--repo", "o/r"
        ]
    );
}

#[test]
fn a_pull_request_reads_from_gh_json() {
    let json = br#"{"number":7,"title":"Add it","url":"https://github.com/o/r/pull/7",
        "headRefName":"pr-head","baseRefName":"main","isCrossRepository":false,
        "headRefOid":"f1dd9c3cd555bf8bee4e9ad8fe33f6b9738b6505",
        "headRepository":{"name":"r"},"headRepositoryOwner":{"login":"o"}}"#;

    let pull: PullRequest = parse(json, GhCommand::PrView).unwrap();

    assert_eq!(pull.head_ref_name, "pr-head");
    assert_eq!(pull.base_ref_name, "main");
}

#[test]
fn a_listed_pull_request_keeps_its_author_s_login_its_state_and_a_deleted_one_is_blank() {
    let json = br#"[{"number":7,"title":"Add it","author":{"id":"U1","is_bot":false,"login":"octocat","name":"Mona"},
        "headRefName":"pr-head","baseRefName":"main","url":"https://github.com/o/r/pull/7",
        "isDraft":true,"state":"OPEN","isCrossRepository":false,"updatedAt":"2026-10-28T12:00:00Z"},
        {"number":8,"title":"Old","author":null,"headRefName":"old","baseRefName":"main",
        "url":"https://github.com/o/r/pull/8","isDraft":false,"state":"MERGED","isCrossRepository":true,
        "updatedAt":"2026-01-01T00:00:00Z"},
        {"number":6,"title":"Dropped","author":null,"headRefName":"dropped","baseRefName":"main",
        "url":"https://github.com/o/r/pull/6","isDraft":false,"state":"CLOSED","isCrossRepository":false,
        "updatedAt":"2025-12-01T00:00:00Z"}]"#;

    let listed: Vec<Listed> = parse(json, GhCommand::PrList).unwrap();
    let pulls: Vec<PullRequestInfo> = listed.into_iter().map(PullRequestInfo::from).collect();

    assert_eq!(pulls[0].author, "octocat");
    assert_eq!(pulls[0].head, "pr-head");
    assert!(pulls[0].draft);
    assert_eq!(pulls[1].author, "");
    assert!(pulls[1].cross_repository);
    let states: Vec<PullRequestState> = pulls.iter().map(|pull| pull.state).collect();
    assert_eq!(
        states,
        [
            PullRequestState::Open,
            PullRequestState::Merged,
            PullRequestState::Closed
        ]
    );
}

/// The fake `gh` the daemon's tests share.
const FAKE_GH: &str = include_str!("../../tests/it/support/fake-gh");

#[tokio::test]
async fn an_api_call_reads_the_status_of_a_failing_gh_and_sends_the_etag() {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("bin/gh");
    std::fs::create_dir_all(gh.parent().unwrap()).unwrap();
    std::fs::write(&gh, FAKE_GH).unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let state = dir.path().join("gh/api/GET");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("repos_o_r_pulls_1.json"), "{\"number\":1}").unwrap();
    std::fs::write(state.join("repos_o_r_pulls_1.etag"), "W/\"p1\"").unwrap();
    std::fs::write(
        state.join("repos_o_r_pulls_1.headers"),
        "X-RateLimit-Remaining: 4000\n",
    )
    .unwrap();
    let mut config = Config::new(Places::under(&dir.path().join("dirs"))).without_file_watching();
    config.gh = gh;

    let fresh = api(&config, None, "GET", "repos/o/r/pulls/1", None).await;
    let unchanged = api(&config, None, "GET", "repos/o/r/pulls/1", Some("W/\"p1\"")).await;
    let missing = api(&config, None, "GET", "repos/o/r/pulls/2", None).await;

    let fresh = fresh.unwrap();
    assert!(fresh.ok());
    assert_eq!(fresh.etag.as_deref(), Some("W/\"p1\""));
    assert_eq!(fresh.rate.remaining, Some(4000));
    assert_eq!(fresh.body, b"{\"number\":1}\n");
    assert_eq!(unchanged.unwrap().status, 304);
    assert_eq!(missing.unwrap().status, 404);
}

#[tokio::test]
async fn an_api_call_with_no_status_line_fails_with_the_exit_status() {
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh");
    std::fs::write(&gh, "#!/bin/sh\necho 'not logged in' >&2\nexit 4\n").unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = Config::new(Places::under(dir.path())).without_file_watching();
    config.gh = gh;

    let answer = api(&config, None, "GET", "user", None).await;
    config.gh = dir.path().join("missing");
    let missing = api(&config, None, "GET", "user", None).await;

    assert_eq!(
        answer,
        Err(Failure::GhFailed {
            command: GhCommand::ApiUser,
            status: Some(4)
        })
    );
    assert_eq!(missing, Err(Failure::GhUnavailable));
}
