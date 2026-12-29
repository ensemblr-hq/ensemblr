//! One issue in full, and the pictures it names.

use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_github_issue_in_full_has_every_comment_and_what_may_change() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    let demo = client.add_project(fixture.root.clone()).await.unwrap().id;
    let mut first = github_issue(42, "Text", &["mona"], 3);
    first["data"]["repository"]["issueOrPullRequest"]["comments"] = json!({
        "pageInfo": {"hasNextPage": true, "endCursor": "c1"},
        "nodes": [comment("C1", &json!({"login": "hubot"}))],
    });
    let mut second = first.clone();
    second["data"]["repository"]["issueOrPullRequest"]["comments"] = json!({
        "pageInfo": {"hasNextPage": false, "endCursor": null},
        "nodes": [comment("C2", &Value::Null)],
    });
    graphql(&fixture, "octocat_demo_42", &first);
    graphql(&fixture, "octocat_demo_42_c1", &second);
    let pull = json!({"data": {"viewer": {"login": "mona"}, "repository": {
        "isArchived": false,
        "assignableUsers": {"nodes": []},
        "issueOrPullRequest": {"__typename": "PullRequest"},
    }}});
    graphql(&fixture, "octocat_demo_1", &pull);
    let gone = json!({
        "data": {"viewer": {"login": "mona"}, "repository": null},
        "errors": [{"type": "NOT_FOUND", "message": "no"}],
    });
    graphql(&fixture, "octocat_demo_9", &gone);

    let full = client.forge_issue(&page(42)).await.unwrap();

    assert_eq!(full.row.issue, full.detail.issue);
    assert_eq!(full.row.id.as_deref(), Some("I_42"));
    assert_eq!(full.row.issue.takers, [demo]);
    assert_eq!(full.detail.description.as_deref(), Some("Text"));
    let comments: Vec<_> = full
        .detail
        .comments
        .iter()
        .map(|c| (c.body.as_str(), c.author.as_deref()))
        .collect();
    assert_eq!(comments, [("C1", Some("hubot")), ("C2", None)]);
    assert!(!full.detail.comments_incomplete);
    assert_eq!(full.detail.labels[0].name, "bug");
    let assignable: Vec<_> = full.assignable.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(assignable, ["hubot", "mona"]);
    assert_eq!(
        full.may,
        ForgeIssueRights {
            text: true,
            state: true,
            assignees: true
        }
    );
    assert!(refused(
        client.forge_issue(&page(1)).await,
        &ForgeIssueRefusal::NotAnIssue
    ));
    assert!(refused(
        client.forge_issue(&page(9)).await,
        &ForgeIssueRefusal::NotFound
    ));
    let asked = fs::read_to_string(fixture.gh.join("stdin.log")).unwrap();
    assert!(
        asked.contains("\"number\":42"),
        "variables, not text: {asked}"
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_issue_follows_the_next_page_and_reads_the_user_s_level() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(lab).await.unwrap();
    gitlab_issue_42(&fixture, "issue");
    fixture.gitlab_get("projects/5/members/all/7", r#"{"access_level":20}"#);
    let url = "https://gitlab.com/group/proj/-/work_items/42";

    let full = client.forge_issue(url).await.unwrap();

    assert_eq!(full.row.id.as_deref(), Some("942"));
    assert_eq!(full.detail.description.as_deref(), Some("Text"));
    assert_eq!(full.detail.due_date.as_deref(), Some("2027-01-31"));
    assert_eq!(full.detail.comments.len(), 2);
    assert!(!full.detail.comments_incomplete);
    assert_eq!(full.assignees[0].name, "An Author");
    let assignable: Vec<_> = full.assignable.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(assignable, ["other", "tanuki", "author"]);
    assert!(full.may.text && full.may.state && full.may.assignees);

    fixture.gitlab_drop("projects/5/members/all/7");
    let outsider = client.forge_issue(url).await.unwrap();
    assert_eq!(outsider.may, ForgeIssueRights::default());

    gitlab_issue_42(&fixture, "task");
    assert!(refused(
        client.forge_issue(url).await,
        &ForgeIssueRefusal::NotAnIssue
    ));
    daemon.shutdown().await;
}

/// A PNG's first bytes and some more.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0picture";

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_is_fetched_only_from_the_issue_s_own_forge() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.add_project(lab).await.unwrap();
    let uuid = "1b4e28ba-2fa1-11d2-883f-0016d3cca427";
    let text = "1b4e28ba-2fa1-11d2-883f-0016d3cca428";
    let huge = "1b4e28ba-2fa1-11d2-883f-0016d3cca429";
    fs::create_dir_all(fixture.gh.join("assets")).unwrap();
    fs::write(fixture.gh.join("assets").join(uuid), PNG).unwrap();
    fs::write(fixture.gh.join("assets").join(text), "<svg>").unwrap();
    let mut big = PNG.to_vec();
    big.resize(20 * 1024 * 1024 + 1, 0);
    fs::write(fixture.gh.join("assets").join(huge), big).unwrap();
    let asset = |uuid: &str| BlobPlace::ForgeAsset {
        url: page(42),
        address: format!("https://github.com/user-attachments/assets/{uuid}"),
    };

    let (stat, bytes) = client.read_blob_all(asset(uuid)).await.unwrap();

    assert_eq!(bytes, PNG);
    assert_eq!(stat.media_type.as_deref(), Some("image/png"));
    let asked = calls(&fixture, Forge::Github, "user-attachments").len();
    assert_eq!(asked, 1, "kept after the first fetch");
    assert!(
        client.stat_blob(asset(text)).await.is_err(),
        "not a picture"
    );
    assert!(client.stat_blob(asset(huge)).await.is_err(), "too large");

    let secret = "0123456789abcdef0123456789abcdef";
    let upload = fixture.api_answer(
        Forge::Gitlab,
        "GET",
        &format!("projects/group%2Fproj/uploads/{secret}/shot.png"),
    );
    fs::create_dir_all(upload.parent().unwrap()).unwrap();
    fs::write(format!("{}.bin", upload.display()), PNG).unwrap();
    let lab_page = "https://gitlab.com/group/proj/-/work_items/42";
    let place = |url: &str, address: String| BlobPlace::ForgeAsset {
        url: url.to_owned(),
        address,
    };
    let fine = place(lab_page, format!("/uploads/{secret}/shot.png"));
    assert_eq!(client.read_blob_all(fine).await.unwrap().1, PNG);

    let before = (
        calls(&fixture, Forge::Github, "api https").len(),
        calls(&fixture, Forge::Gitlab, "uploads").len(),
    );
    let refused = [
        place(
            &page(42),
            format!("https://evil.test/user-attachments/assets/{uuid}"),
        ),
        place(
            &page(42),
            format!("http://github.com/user-attachments/assets/{uuid}"),
        ),
        place(
            &page(42),
            "https://github.com/user-attachments/assets/x".to_owned(),
        ),
        place(
            &page(42),
            format!("https://github.com/user-attachments/assets/{uuid}?a=1"),
        ),
        place(
            &page(42),
            format!("https://github.com/user-attachments/assets/{uuid}/../x"),
        ),
        place(
            &page(42),
            "https://github.com/user-attachments/files/1/a.txt".to_owned(),
        ),
        place(&page(42), format!("/uploads/{secret}/shot.png")),
        place(lab_page, "/uploads/nothex/shot.png".to_owned()),
        place(lab_page, format!("/uploads/{secret}/..")),
        place(lab_page, format!("/uploads/{secret}/a/shot.png")),
        place(lab_page, format!("/uploads/{secret}/%2e%2e")),
        place(lab_page, format!("/uploads/{secret}/shot.png?x=1")),
        place(lab_page, format!("//evil.test/uploads/{secret}/shot.png")),
        place(
            lab_page,
            format!("https://gitlab.com/uploads/{secret}/shot.png"),
        ),
        place(
            "https://gitlab.com/group/other/-/issues/1",
            format!("/uploads/{secret}/shot.png"),
        ),
    ];
    for place in refused {
        assert!(client.stat_blob(place.clone()).await.is_err(), "{place:?}");
    }
    let after = (
        calls(&fixture, Forge::Github, "api https").len(),
        calls(&fixture, Forge::Gitlab, "uploads").len(),
    );
    assert_eq!(after, before, "nothing refused reaches a CLI");
    daemon.shutdown().await;
}
