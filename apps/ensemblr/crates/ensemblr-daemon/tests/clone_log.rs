//! A clone's log reaches the client through the socket while it runs:
//! `clone_progress` updates under the `CloneProject` request's own id,
//! all of them before its answer.
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::Client;
use ensemblr_daemon::Daemon;
use support::Fixture;

#[tokio::test]
async fn a_clone_logs_its_command_before_it_answers() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "clone log test")
        .await
        .unwrap();
    let mut lines = Vec::new();

    let project = client
        .clone_project_logged("octocat/demo".to_owned(), None, |line| lines.push(line))
        .await
        .unwrap();

    let destination = fixture.places.repos().join("demo");
    assert!(project.cloned);
    assert_eq!(
        lines.first().map(|line| line.text.clone()),
        Some(format!(
            "gh repo clone octocat/demo {} -- --progress",
            destination.display()
        ))
    );
    // What gh printed crossed the socket, its progress run ending on its
    // last line.
    assert_eq!(
        lines.last().map(|line| (line.text.as_str(), line.open)),
        Some(("Receiving objects: 100% (2/2), done.", false)),
        "{lines:?}"
    );
    assert!(lines.iter().all(|line| !line.problem), "{lines:?}");
    let calls = std::fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(calls.contains("-- --progress"), "{calls}");
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_file_url_opens_the_checkout_in_place_and_odd_schemes_are_refused() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "clone local test")
        .await
        .unwrap();

    let project = client
        .clone_project(format!("file://{}", fixture.root.display()))
        .await
        .unwrap();

    assert!(!project.cloned);
    for refused in [
        "ftp://git.test/a/b",
        "ext::sh -c id",
        "--upload-pack=x",
        "https://u:p@git.test/a/b",
    ] {
        assert!(client.clone_project(refused).await.is_err(), "{refused}");
    }
    daemon.shutdown().await;
}

#[tokio::test]
async fn an_unknown_host_clones_with_plain_git_and_names_the_address_it_ran() {
    let fixture = Fixture::new();
    let daemon = Daemon::start(fixture.config()).await.unwrap();
    let client = Client::connect(daemon.socket(), "clone plain git test")
        .await
        .unwrap();
    let mut lines = Vec::new();

    let outcome = client
        .clone_project_logged(
            "ssh://git@127.0.0.1:1/team/demo.git".to_owned(),
            None,
            |line| lines.push(line),
        )
        .await;

    assert!(outcome.is_err());
    assert_eq!(
        lines.first().map(|line| line
            .text
            .starts_with("git clone --progress ssh://git@127.0.0.1:1/team/demo.git")),
        Some(true),
        "{lines:?}"
    );
    daemon.shutdown().await;
}
