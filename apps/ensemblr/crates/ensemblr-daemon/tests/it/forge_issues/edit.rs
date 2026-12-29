//! Saving an edit: what is sent, what is refused, and what else it changes.

use super::*;

/// What the fake `gh` answers a write of issue `number` with.
fn patched(fixture: &Fixture, number: u64, title: &str, body: &str, state: &str, who: &[&str]) {
    let assignees: Vec<Value> = who.iter().map(|login| json!({"login": login})).collect();
    let answer = json!({
        "number": number,
        "node_id": format!("I_{number}"),
        "title": title,
        "body": body,
        "html_url": page(number),
        "updated_at": "2026-12-28T10:00:00Z",
        "state": state,
        "state_reason": if state == "closed" { json!("completed") } else { Value::Null },
        "assignees": assignees,
    });
    let path = format!("repos/octocat/demo/issues/{number}");
    fixture.write_api(
        Forge::Github,
        "PATCH",
        &path,
        200,
        None,
        &answer.to_string(),
    );
}

/// An edit of the title from `from` to `to`.
fn retitled(from: &str, to: &str) -> ForgeIssuePatch {
    ForgeIssuePatch {
        title: Some(Edit {
            from: from.to_owned(),
            to: to.to_owned(),
        }),
        ..ForgeIssuePatch::default()
    }
}

/// An edit giving `id` the issue or taking them off it.
fn tick(id: &str, assigned: bool) -> ForgeIssuePatch {
    ForgeIssuePatch {
        assignee: Some(AssigneeTick {
            id: id.to_owned(),
            assigned,
        }),
        ..ForgeIssuePatch::default()
    }
}

/// What the fake of `forge` got on standard input, a line for each call.
fn sent(fixture: &Fixture, forge: Forge) -> Vec<Value> {
    let state = match forge {
        Forge::Github => &fixture.gh,
        Forge::Gitlab => &fixture.glab,
    };
    fs::read_to_string(state.join("stdin.log"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|body| body.get("query").is_none())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_save_sends_the_text_on_standard_input_and_shows_at_once() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 42, "Retry uploads", &["mona"], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.forge_issues(false).await.unwrap();
    graphql(
        &fixture,
        "octocat_demo_42",
        &github_issue(42, "Text", &["mona"], 3),
    );
    let long = "A long line of text. ".repeat(3000);
    patched(&fixture, 42, "Retry all uploads", &long, "open", &["mona"]);
    let mut patch = retitled("Retry uploads", "Retry all uploads");
    patch.description = Some(Edit {
        from: "Text".to_owned(),
        to: long.clone(),
    });

    let saved = client
        .update_forge_issue(&page(42), Some("I_42".to_owned()), None, patch)
        .await
        .unwrap();

    assert_eq!(saved.outcome, ForgeIssueOutcome::Saved);
    assert_eq!(saved.detail.row.issue.title, "Retry all uploads");
    assert_eq!(
        saved.detail.detail.description.as_deref(),
        Some(long.as_str())
    );
    assert_eq!(
        sent(&fixture, Forge::Github),
        [json!({"title": "Retry all uploads", "body": long})]
    );
    let arguments = fs::read_to_string(fixture.gh.join("log")).unwrap();
    assert!(
        !arguments.contains("A long line"),
        "no text in the arguments"
    );
    let api = calls(&fixture, Forge::Github, "--method");
    assert!(
        api.iter()
            .all(|call| call.contains("--hostname github.com")),
        "no other host, whatever GH_HOST says: {api:?}"
    );
    let lists = view_lists(&fixture);
    let kept = client.forge_issues(false).await.unwrap();
    assert_eq!(kept.rows[0].issue.title, "Retry all uploads");
    assert_eq!(view_lists(&fixture), lists);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_issue_leaves_the_list_and_the_backlog() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 7, "Nobody's", &[], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.forge_issues(false).await.unwrap();
    client.refresh_trackers(true).await.unwrap();
    let mut backlog = client.subscribe_trackers().await.unwrap();
    let key = github("octocat/demo", 7);
    assert!(backlog.issues().iter().any(|issue| issue.key == key));
    graphql(&fixture, "octocat_demo_7", &github_issue(7, "Text", &[], 3));
    patched(&fixture, 7, "Retry uploads", "Text", "closed", &[]);
    let asked = calls(&fixture, Forge::Github, "no:assignee").len();
    let close = ForgeIssuePatch {
        open: Some(false),
        ..ForgeIssuePatch::default()
    };

    let saved = client
        .update_forge_issue(&page(7), Some("I_7".to_owned()), None, close)
        .await
        .unwrap();

    assert_eq!(saved.outcome, ForgeIssueOutcome::Saved);
    assert_eq!(saved.detail.row.issue.state, IssueState::Completed);
    assert_eq!(
        sent(&fixture, Forge::Github),
        [json!({"state": "closed", "state_reason": "completed"})]
    );
    let open = client.forge_issues(false).await.unwrap().rows;
    assert!(open.is_empty(), "{open:?}");
    loop {
        let event = tokio::time::timeout(PATIENCE, backlog.next()).await;
        match event.unwrap().unwrap() {
            TrackersEvent::Changed { removed, .. } if removed.contains(&key) => break,
            _ => {}
        }
    }
    assert!(calls(&fixture, Forge::Github, "no:assignee").len() > asked);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_never_overwrites_what_it_did_not_see() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    graphql(
        &fixture,
        "octocat_demo_42",
        &github_issue(42, "Theirs", &["mona"], 3),
    );
    let mut stale = retitled("An old title", "Mine");
    stale.description = Some(Edit {
        from: "What I opened".to_owned(),
        to: "Mine".to_owned(),
    });
    let url = page(42);

    let conflict = client
        .update_forge_issue(&url, None, None, stale)
        .await
        .unwrap();

    assert_eq!(
        conflict.outcome,
        ForgeIssueOutcome::Conflict {
            changed: vec![ForgeIssueField::Title, ForgeIssueField::Description]
        }
    );
    assert_eq!(
        conflict.detail.detail.description.as_deref(),
        Some("Theirs")
    );
    let another = Some("I_1".to_owned());
    let patch = retitled("Retry uploads", "Mine");
    assert!(refused(
        client
            .update_forge_issue(&url, another, None, patch.clone())
            .await,
        &ForgeIssueRefusal::NotFound
    ));
    let pull = json!({"data": {"viewer": {"login": "mona"}, "repository": {
        "isArchived": false,
        "assignableUsers": {"nodes": []},
        "issueOrPullRequest": {"__typename": "PullRequest"},
    }}});
    graphql(&fixture, "octocat_demo_1", &pull);
    assert!(refused(
        client
            .update_forge_issue(&page(1), None, None, patch.clone())
            .await,
        &ForgeIssueRefusal::NotAnIssue
    ));
    let mut theirs = github_issue(42, "Theirs", &["mona"], 3);
    theirs["data"]["repository"]["issueOrPullRequest"]["viewerCanAssign"] = json!(false);
    graphql(&fixture, "octocat_demo_42", &theirs);
    assert!(refused(
        client
            .update_forge_issue(&url, None, None, tick("hubot", true))
            .await,
        &ForgeIssueRefusal::Denied
    ));
    assert!(
        sent(&fixture, Forge::Github).is_empty(),
        "nothing was written"
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tick_keeps_the_others_and_says_what_the_forge_dropped() {
    let fixture = Fixture::new();
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    graphql(
        &fixture,
        "octocat_demo_42",
        &github_issue(42, "Text", &["mona"], 3),
    );
    patched(&fixture, 42, "Retry uploads", "Text", "open", &["mona"]);

    let partly = client
        .update_forge_issue(&page(42), None, None, tick("hubot", true))
        .await
        .unwrap();

    assert_eq!(
        partly.outcome,
        ForgeIssueOutcome::Partly {
            dropped: vec![ForgeIssueField::Assignee]
        }
    );
    assert_eq!(partly.detail.assignees.len(), 1);
    assert_eq!(
        sent(&fixture, Forge::Github),
        [json!({"assignees": ["mona", "hubot"]})]
    );
    let url = page(42);
    let same = client.update_forge_issue(&url, None, None, tick("mona", true));
    assert_eq!(same.await.unwrap().outcome, ForgeIssueOutcome::Saved);
    assert_eq!(sent(&fixture, Forge::Github).len(), 1, "nothing to write");
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_gitlab_edit_is_one_write_to_the_project_s_number() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(lab).await.unwrap();
    gitlab_issue_42(&fixture, "issue");
    fixture.gitlab_get("projects/5/members/all/7", r#"{"access_level":30}"#);
    let mut answer = gitlab_row(42, "Retry all uploads", "issue", "closed", 4);
    answer["description"] = json!("Text");
    answer["assignees"] = json!([{"id": 9, "username": "author", "name": "An Author"}]);
    fixture.write_api(
        Forge::Gitlab,
        "PUT",
        "projects/5/issues/42",
        200,
        None,
        &answer.to_string(),
    );
    let mut patch = retitled("Retry uploads", "Retry all uploads");
    patch.open = Some(false);
    patch.assignee = tick("other", true).assignee;
    let url = "https://gitlab.com/group/proj/-/work_items/42";

    let saved = client
        .update_forge_issue(url, Some("942".to_owned()), None, patch)
        .await
        .unwrap();

    assert_eq!(
        saved.outcome,
        ForgeIssueOutcome::Partly {
            dropped: vec![ForgeIssueField::Assignee]
        }
    );
    assert_eq!(saved.detail.row.issue.state, IssueState::Completed);
    assert_eq!(
        sent(&fixture, Forge::Gitlab),
        [json!({
            "title": "Retry all uploads",
            "state_event": "close",
            "assignee_ids": [9, 8],
        })]
    );
    let writes = calls(&fixture, Forge::Gitlab, "--method PUT");
    assert_eq!(writes.len(), 1);
    assert!(!writes[0].contains("Retry all"), "no text in the arguments");
    assert!(writes[0].contains("Content-Type: application/json"));
    daemon.shutdown().await;
}

/// The user opened each issue as one account and another is signed in now:
/// a write, a conflict and a change already made are all refused, and nothing
/// is written.
#[tokio::test(flavor = "multi_thread")]
async fn a_save_after_another_sign_in_writes_nothing() {
    let fixture = Fixture::new();
    let lab = clone(&fixture, "lab", "https://gitlab.com/group/proj.git");
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.add_project(lab).await.unwrap();
    let mut theirs = github_issue(42, "Text", &["mona"], 3);
    theirs["data"]["viewer"]["login"] = json!("hubot");
    graphql(&fixture, "octocat_demo_42", &theirs);
    gitlab_issue_42(&fixture, "issue");
    fixture.gitlab_get("user", r#"{"id":8,"username":"other"}"#);
    fixture.gitlab_get("projects/5/members/all/8", r#"{"access_level":30}"#);
    let lab_page = "https://gitlab.com/group/proj/-/issues/42";

    for (forge, url, opened, assignee) in [
        (Forge::Github, page(42), "mona", "mona"),
        (Forge::Gitlab, lab_page.to_owned(), "tanuki", "author"),
    ] {
        for patch in [
            retitled("Retry uploads", "Mine"),
            retitled("An old title", "Mine"),
            tick(assignee, true),
        ] {
            let opened = Some(opened.to_owned());
            assert!(refused(
                client.update_forge_issue(&url, None, opened, patch).await,
                &ForgeIssueRefusal::SignInChanged
            ));
        }
        assert!(sent(&fixture, forge).is_empty(), "nothing was written");
    }

    for (url, now) in [(page(42), "hubot"), (lab_page.to_owned(), "other")] {
        let stale = retitled("An old title", "Mine");
        let same = client.update_forge_issue(&url, None, Some(now.to_owned()), stale);
        assert!(matches!(
            same.await.unwrap().outcome,
            ForgeIssueOutcome::Conflict { .. }
        ));
    }
    daemon.shutdown().await;
}

/// The list's `gh` is held on a FIFO: opening it to write returns once that
/// `gh` reads it, so the save happens while the read is under way.
#[tokio::test(flavor = "multi_thread")]
async fn a_list_read_before_a_save_does_not_undo_it() {
    let fixture = Fixture::new();
    listed(
        &fixture,
        "octocat/demo",
        &[row("octocat/demo", 42, "Retry uploads", &["mona"], 3)],
    );
    let (daemon, client) = daemon(&fixture).await;
    client.add_project(fixture.root.clone()).await.unwrap();
    client.forge_issues(false).await.unwrap();
    graphql(
        &fixture,
        "octocat_demo_42",
        &github_issue(42, "Text", &["mona"], 3),
    );
    patched(&fixture, 42, "Retry all uploads", "Text", "open", &["mona"]);
    let gate = fixture.gh.join("hold-list");
    assert!(
        Command::new("mkfifo")
            .arg(&gate)
            .status()
            .unwrap()
            .success()
    );
    let second = Client::connect(daemon.socket(), "forge issue tests")
        .await
        .unwrap();
    let reading = tokio::spawn(async move { second.forge_issues(true).await });
    let open = gate.clone();
    let mut held = tokio::task::spawn_blocking(move || fs::File::options().write(true).open(open))
        .await
        .unwrap()
        .unwrap();
    fs::remove_file(&gate).unwrap();

    let patch = retitled("Retry uploads", "Retry all uploads");
    let saved = client
        .update_forge_issue(&page(42), None, None, patch)
        .await;
    assert_eq!(saved.unwrap().outcome, ForgeIssueOutcome::Saved);
    held.write_all(b"go\n").unwrap();
    drop(held);

    let list = tokio::time::timeout(PATIENCE, reading)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(list.rows[0].issue.title, "Retry all uploads");
    daemon.shutdown().await;
}
