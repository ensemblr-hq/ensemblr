use std::path::PathBuf;

use ensemblr_core::integrations::{IssueSource, file_links};
use ensemblr_linear::fake::{FakeLinear, Issue, org};
use ensemblr_protocol::{IntegrationsUpdate, PickupNotice, ServerFrame, Update};

use super::*;
use crate::PATIENCE;
use crate::fleet::tests::{Node, node_with};
use crate::integrations::linear::accounts;
use crate::integrations::linear::tests::{follow, sign_in};
use crate::integrations::links::tests::{container, damage, pick};
use crate::integrations::links::{Links, picked};
use crate::integrations::trackers::{ready, source};

/// The thing `id` of `organization`, a Linear project for an empty `key`.
fn choice(id: &str, key: &str, organization: &str) -> LinkChoice {
    LinkChoice {
        link: IssueLink {
            kind: if key.is_empty() {
                LinkKind::Project
            } else {
                LinkKind::Container
            },
            id: id.to_owned(),
            name: format!("Name of {id}"),
            teams: Vec::new(),
        },
        key: key.to_owned(),
        organization: organization.to_owned(),
        linked: false,
    }
}

/// An account that went as `listed` says.
fn account(listed: Listed) -> LinkAccount {
    LinkAccount {
        name: "Acme".to_owned(),
        listed,
    }
}

/// `tracker`'s part of a repository that follows a settings file naming `file`,
/// over what is `offered` by `accounts`.
fn judged(
    tracker: LinkTracker,
    file: &[&str],
    accounts: Vec<LinkAccount>,
    offered: Offered,
) -> TrackerLinksInfo {
    let file: Vec<String> = file.iter().map(|entry| (*entry).to_owned()).collect();
    let found = Found {
        pick: None,
        this_clone: false,
    };
    tracker_info(tracker, found, file_links(&file), accounts, offered)
}

/// The state of each row of `info`.
fn states(info: &TrackerLinksInfo) -> Vec<LinkState> {
    info.rows.iter().map(|row| row.state).collect()
}

/// The ids of what `info` says is linked.
fn linked(info: &TrackerLinksInfo) -> Vec<&str> {
    let choices = info.choices.iter().filter(|choice| choice.linked);
    choices.map(|choice| choice.link.id.as_str()).collect()
}

#[test]
fn a_kaneo_key_of_two_projects_is_ambiguous_though_one_account_cant_answer() {
    let offered = || Offered {
        choices: vec![
            choice("one", "WEB", "Acme"),
            choice("two", "web", "Bolt"),
            choice("ops", "OPS", "Acme"),
            choice("ops", "OPS", "Acme"),
        ],
        ..Offered::default()
    };
    let file = ["WEB", "ops", "gone"];

    let accounts = vec![account(Listed::Listed), account(Listed::Reconnect)];
    let info = judged(LinkTracker::Kaneo, &file, accounts, offered());
    assert_eq!(
        states(&info),
        [LinkState::Ambiguous, LinkState::Found, LinkState::Unknown]
    );
    assert_eq!(info.rows[0].organizations, ["Acme", "Bolt"]);
    assert_eq!(info.choices.len(), 3, "each thing once");
    assert_eq!(linked(&info), ["ops"], "either WEB can still be added");

    let info = judged(
        LinkTracker::Kaneo,
        &file,
        vec![account(Listed::Listed)],
        offered(),
    );
    assert_eq!(states(&info)[2], LinkState::Missing);
}

#[test]
fn a_linear_key_names_every_team_that_has_it() {
    let offered = Offered {
        choices: vec![
            choice("a", "ENG", "Acme"),
            choice("b", "eng", "Bolt"),
            choice("next", "", "Acme"),
        ],
        ..Offered::default()
    };
    let info = judged(
        LinkTracker::Linear,
        &["ENG"],
        vec![account(Listed::Listed)],
        offered,
    );
    assert_eq!(states(&info), [LinkState::Found]);
    assert_eq!(info.rows[0].name.as_deref(), Some("ENG"));
    assert_eq!(linked(&info), ["a", "b"]);
    assert_eq!(
        info.choices[0].link.kind,
        LinkKind::Project,
        "projects first"
    );
}

#[test]
fn what_a_cut_short_or_failed_list_lacks_isnt_missing() {
    let state = |accounts, offered| {
        let info = judged(LinkTracker::Linear, &["GONE"], accounts, offered);
        states(&info)[0]
    };
    let cut = |more_teams, more_projects| Offered {
        more_projects,
        more_teams,
        ..Offered::default()
    };
    let listed = || vec![account(Listed::Listed)];
    let failed = Listed::Failed {
        failure: Failure::Internal,
    };
    assert_eq!(state(listed(), cut(true, false)), LinkState::Unknown);
    assert_eq!(state(listed(), cut(false, true)), LinkState::Missing);
    assert_eq!(state(vec![], cut(false, false)), LinkState::Unknown);
    assert_eq!(
        state(
            vec![account(failed), account(Listed::Listed)],
            cut(false, false)
        ),
        LinkState::Unknown
    );
}

#[test]
fn a_bare_id_nobody_knows_has_no_name_and_a_picked_one_keeps_its_own() {
    let id = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
    let picked = IssueLink {
        name: "Website".to_owned(),
        ..file_links(&[id.to_owned()]).remove(0)
    };
    assert_eq!(stored_name(&file_links(&[id.to_owned()])[0]), None);
    assert_eq!(stored_name(&picked).as_deref(), Some("Website"));
    assert_eq!(
        stored_name(&file_links(&["ENG".to_owned()])[0]).as_deref(),
        Some("ENG")
    );
}

/// A Machine signed in to a Linear of one team and one project, whose lists it
/// has yet to read.
async fn signed_in() -> (FakeLinear, Node) {
    let fake = FakeLinear::start().await.unwrap();
    let issue = Issue {
        id: "one".to_owned(),
        identifier: "ENG-1".to_owned(),
        team_id: "team".to_owned(),
        title: "An issue".to_owned(),
        state_type: "unstarted".to_owned(),
        state_name: None,
        project: None,
        priority: 2,
        updated_at: "2026-10-20T10:00:00.000Z".to_owned(),
    };
    fake.seed(org("org", "Acme", "team", vec![issue]));
    fake.put_in_project("one", "next", "Ensemblr Next");
    let node = node_with(|config| config.integrations.linear = Some(fake.endpoints())).await;
    sign_in(node.shared(), &fake, "org").await;
    let forget = |sql: &rusqlite::Transaction<'_>| {
        sql.execute("DELETE FROM linear_metadata", [])?;
        Ok(())
    };
    node.shared().state.store().local(forget).unwrap();
    (fake, node)
}

/// The next thing the subscription `received` says.
async fn next(received: &mut tokio::sync::mpsc::Receiver<ServerFrame>) -> IntegrationsUpdate {
    loop {
        let frame = tokio::time::timeout(PATIENCE, received.recv()).await;
        if let ServerFrame::Update {
            update: Update::Integrations(update),
            ..
        } = frame.expect("the feed says it").unwrap()
        {
            return update;
        }
    }
}

/// The links of `project` on `node`, as Settings gets them.
async fn shown(node: &Node, project: ProjectId) -> TrackerLinksInfo {
    match answer(node.shared(), project).await.unwrap() {
        Response::Integrations(IntegrationsResponse::IssueLinks { info }) => info.linear,
        other => panic!("not the links: {other:?}"),
    }
}

/// A Project of `node` cloned from `origin`, whose settings file says `settings`.
async fn project_with(node: &Node, origin: Option<&str>, settings: &str) -> (ProjectId, PathBuf) {
    let (project, root) = node.project(origin).await;
    std::fs::create_dir_all(root.join(".ensemblr")).unwrap();
    std::fs::write(root.join(".ensemblr/settings.toml"), settings).unwrap();
    (project, root)
}

#[tokio::test]
async fn a_files_projects_are_shown_by_name_with_the_teams_that_narrow_them() {
    let (_fake, node) = signed_in().await;
    let settings = "[linear]\nteams = [\"eng\"]\nprojects = [\"ensemblr next\", \"Gone\"]\n";
    let (project, _) = project_with(&node, None, settings).await;

    let info = shown(&node, project).await;

    assert_eq!(info.source, LinkSource::File);
    let rows: Vec<_> = info
        .rows
        .iter()
        .map(|row| (row.kind, row.name.as_deref(), row.state))
        .collect();
    let next = Some("Ensemblr Next");
    assert_eq!(
        rows,
        [
            (LinkKind::Project, next, LinkState::Found),
            (LinkKind::Project, Some("Gone"), LinkState::Missing),
        ]
    );
    for row in &info.rows {
        assert_eq!(row.teams, ["ENG"], "{row:?}");
    }
    assert_eq!(linked(&info), ["next"], "the team alone isn't linked");
}

#[tokio::test]
async fn a_pick_that_cannot_be_read_stops_pickup_though_the_file_names_a_team() {
    const ORIGIN: &str = "git@github.com:acme/web.git";
    let (_fake, node) = signed_in().await;
    let shared = node.shared();
    let settings = "[linear]\nteams = [\"eng\"]\n";
    let (project, root) = project_with(&node, Some(ORIGIN), settings).await;
    let committed = settings::read(&root).settings;
    let notices = || {
        ready::unasked(
            shared,
            &Links::over(&picked(shared, project), &committed, &[]),
        )
    };
    assert_eq!(notices(), []);

    let tracker = LinkTracker::Linear;
    pick(shared, project, tracker, Some(&[container("team")]), 1).await;
    assert_eq!(notices(), []);
    let origin = crate::projects::origin_key_of(&root).unwrap();
    damage(shared, &origin, tracker);

    let unreadable = [PickupNotice::LinksUnreadable {
        tracker: IssueSource::Linear,
    }];
    assert_eq!(notices(), unreadable);
    let links = Links::over(&picked(shared, project), &committed, &[]);
    let reading = source::reading(shared, project, &root, &committed).await;
    let found = ready::find(shared, &root, reading, &links, "Todo").await;
    assert_eq!(found.issues.len(), 0);
    assert!(found.notices.contains(&unreadable[0]));
}

/// Holding the account's credentials stands for a Linear that is slow to answer.
#[tokio::test]
async fn an_account_past_the_limit_has_failed_and_its_late_answer_is_announced_once() {
    let (_fake, node) = signed_in().await;
    let shared = node.shared();
    let (project, _) = project_with(&node, None, "[linear]\nteams = [\"eng\"]\n").await;
    let account = accounts::all(shared)[0].id;
    let slow = accounts::credentials(shared, account).write_owned().await;

    tokio::time::pause();
    let info = shown(&node, project).await;
    tokio::time::resume();
    assert_eq!(
        info.accounts[0].listed,
        Listed::Failed {
            failure: unreachable(account.into())
        }
    );
    assert_eq!(states(&info), [LinkState::Unknown]);

    let mut feed = follow(shared);
    drop(slow);
    while !matches!(
        next(&mut feed).await,
        IntegrationsUpdate::LinearChanged { .. }
    ) {}
    let info = shown(&node, project).await;
    assert_eq!(info.accounts[0].listed, Listed::Listed);
    assert_eq!(linked(&info), ["team"]);
    assert_eq!(info.choices[0].link.id, "next");

    feed::changed(shared);
    assert!(
        matches!(next(&mut feed).await, IntegrationsUpdate::Changed { .. }),
        "the answer that was waited for isn't announced"
    );
}
