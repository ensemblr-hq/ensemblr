//! What the user picks on one Machine, as its `origin` comes, goes and is
//! shared by clones (ADR 0278), and who hears of it. What members of a Fleet do
//! with a pick is tested beside the Fleet's items.

use ensemblr_client::integrations::TrackersEvent;
use ensemblr_client::settings::{Followed, SetupSubscription};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::integrations::{LinearIssueId, LinkKind, TrackerKey};
use ensemblr_core::setup::{CheckId, CheckProblem, CheckState, SetupReport};
use ensemblr_linear::fake::{FakeLinear, Issue, org};
use ensemblr_protocol::{LinkReach, LinkSource, NewWorkspace, SourceRequest};

use super::*;
use crate::PATIENCE;
use crate::fleet::tests::{Node, node_with, until};
use crate::git::read::tests::git;
use crate::integrations::linear::tests::sign_in;

const ORIGIN: &str = "git@github.com:acme/web.git";

/// The other address of [`ORIGIN`]'s repository.
const SAME_ORIGIN: &str = "https://github.com/Acme/Web";

/// Another repository's address.
const OTHER_ORIGIN: &str = "git@github.com:acme/other.git";

/// A link to the team or Kaneo project `id`.
pub(crate) fn container(id: &str) -> IssueLink {
    IssueLink {
        kind: LinkKind::Container,
        id: id.to_owned(),
        name: format!("Name of {id}"),
        teams: Vec::new(),
    }
}

/// A link to the Linear project `id`.
pub(crate) fn project_link(id: &str) -> IssueLink {
    IssueLink {
        kind: LinkKind::Project,
        ..container(id)
    }
}

/// Files `links` as [`change`] does for `tracker` of `project` in `shared`, a
/// whole list at once and picked at `picked_at`; `None` follows the settings
/// file.
pub(crate) async fn pick(
    shared: &Arc<Shared>,
    project: ProjectId,
    tracker: LinkTracker,
    links: Option<&[IssueLink]>,
    picked_at: i64,
) {
    let root = root_of(shared, project).unwrap();
    let turn = shared.fleet.items.lock().await;
    let place = origin(shared, project, &root).map_or(Place::Project(project), Place::Origin);
    let me = items::me(shared);
    shared
        .state
        .store()
        .local(|sql| keep(sql, &place, tracker, links, me, picked_at))
        .unwrap();
    drop(turn);
    crate::fleet::share_soon(shared);
    changed(shared);
}

/// The ids picked for `tracker` of `project`, as Settings of `client`'s daemon
/// shows them; `None` for no pick and one that follows the settings file.
pub(crate) async fn picked(
    client: &Client,
    project: ProjectId,
    tracker: LinkTracker,
) -> Option<Vec<String>> {
    let info = client.issue_links(project).await.unwrap();
    let part = info.of(tracker);
    matches!(part.source, LinkSource::Picked | LinkSource::PickedOverFile)
        .then(|| part.rows.iter().map(|row| row.id.clone()).collect())
}

/// Damages the pick for `tracker` of the repository at `origin` in `shared`.
pub(crate) fn damage(shared: &Shared, origin: &str, tracker: LinkTracker) {
    let write = |sql: &Transaction<'_>| {
        let damaged = sql.execute(
            "UPDATE issue_links SET links = '[{' WHERE scope_id = ?1 AND tracker = ?2",
            params![origin, tracker.as_str()],
        )?;
        assert_eq!(damaged, 1);
        Ok(())
    };
    shared.state.store().local(write).unwrap();
}

/// How many picks of `shared` are as [`damage`] left them.
pub(crate) fn damaged(shared: &Shared) -> u32 {
    count(shared, "links = '[{'")
}

/// How many rows of picks `shared` keeps that `which` holds for.
fn count(shared: &Shared, which: &str) -> u32 {
    let count = format!("SELECT count(*) FROM issue_links WHERE {which}");
    let store = shared.state.store();
    store
        .read(|sql| Ok(sql.query_row(&count, [], |row| row.get(0))?))
        .unwrap()
}

/// The identifiers on the Backlog of `client`'s daemon, in order.
pub(crate) async fn backlog(client: &Client) -> Vec<String> {
    let feed = client.subscribe_trackers().await.unwrap();
    let mut identifiers: Vec<String> = feed
        .issues()
        .iter()
        .map(|issue| issue.identifier.clone())
        .collect();
    identifiers.sort();
    identifiers
}
/// A fake Linear with ENG-1, in the project `next`, and ENG-2, in none.
pub(crate) async fn linear_with_issues() -> FakeLinear {
    let fake = FakeLinear::start().await.unwrap();
    let issue = |id: &str, identifier: &str| Issue {
        id: id.to_owned(),
        identifier: identifier.to_owned(),
        team_id: "team".to_owned(),
        title: "An issue".to_owned(),
        state_type: "unstarted".to_owned(),
        state_name: None,
        project: None,
        priority: 2,
        updated_at: "2026-10-20T10:00:00.000Z".to_owned(),
    };
    fake.seed(org(
        "org",
        "Organization",
        "team",
        vec![issue("one", "ENG-1"), issue("two", "ENG-2")],
    ));
    fake.put_in_project("one", "next", "Ensemblr Next");
    fake
}

/// The ids of the Linear issues the next change of `feed` that has any puts on
/// the Backlog, and of those it takes off.
pub(crate) async fn moved(
    feed: &mut ensemblr_client::integrations::TrackersFeed,
) -> (Vec<String>, Vec<String>) {
    let id = |key: &TrackerKey| match key {
        TrackerKey::Linear { issue, .. } => issue.to_string(),
        other => panic!("not a Linear issue: {other:?}"),
    };
    loop {
        let event = tokio::time::timeout(PATIENCE, feed.next()).await;
        let TrackersEvent::Changed {
            upserts, removed, ..
        } = event.expect("the Backlog changes").unwrap()
        else {
            continue;
        };
        if !upserts.is_empty() || !removed.is_empty() {
            return (
                upserts.iter().map(|issue| id(&issue.key)).collect(),
                removed.iter().map(id).collect(),
            );
        }
    }
}

/// Follows the Setup subscription `feed` until its Kaneo check stands at
/// `state`.
pub(crate) async fn kaneo_stands(feed: &mut SetupSubscription, state: &CheckState) {
    let stands = |report: &SetupReport| {
        let mut checks = report.checks.iter();
        checks.any(|check| check.id == CheckId::Kaneo && check.state == *state)
    };
    let mut there = stands(feed.start());
    while !there {
        let next = tokio::time::timeout(PATIENCE, feed.next()).await;
        if let Followed::Changed(report) = next.expect("Setup changes").unwrap() {
            there = stands(&report);
        }
    }
}

/// A Machine that is in no Fleet, reaching `fake` for Linear.
async fn machine(fake: Option<&FakeLinear>) -> Node {
    node_with(|config| {
        if let Some(fake) = fake {
            config.integrations.linear = Some(fake.endpoints());
        }
    })
    .await
}

/// Points the `origin` of the checkout at `root` to `address`.
fn set_origin(root: &Path, address: &str) {
    git(root, &["remote", "set-url", "origin", address]);
}

impl Node {
    /// Makes `change` to the links for `tracker` of `project`, as Settings does.
    async fn change(
        &self,
        project: ProjectId,
        tracker: LinkTracker,
        change: LinkChange,
    ) -> Result<(), ClientError> {
        self.client
            .change_issue_links(project, tracker, change)
            .await
    }

    /// Makes a Workspace of `project` from `source`.
    async fn create(&self, project: ProjectId, source: SourceRequest) -> Result<(), ClientError> {
        let new = NewWorkspace {
            id: None,
            project,
            source,
            base: None,
            name: None,
            prompt: None,
        };
        self.client.create_workspace(new).await.map(drop)
    }

    /// Adds a link to the Linear team `id` for `project`.
    async fn add(&self, project: ProjectId, id: &str) {
        let link = container(id);
        self.change(project, LinkTracker::Linear, LinkChange::Add { link })
            .await
            .unwrap();
    }

    /// The ids picked for Linear in `project`, joined; `None` for no list.
    async fn linear(&self, project: ProjectId) -> Option<String> {
        let ids = picked(&self.client, project, LinkTracker::Linear).await;
        ids.map(|ids| ids.join(" "))
    }
}

/// Whether `answer` is the refusal `failure`.
fn is_refusal(answer: &Result<(), ClientError>, failure: &Failure) -> bool {
    matches!(answer, Err(ClientError::Daemon(said)) if said == failure)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_first_origin_changes_nothing_here_until_the_pick_is_shared() {
    for change in [
        LinkChange::Share,
        LinkChange::Add {
            link: container("more"),
        },
    ] {
        let a = machine(None).await;
        let (first, root) = a.project(None).await;
        a.add(first, "own").await;
        git(&root, &["remote", "add", "origin", ORIGIN]);
        let (clone, _) = a.project(Some(SAME_ORIGIN)).await;

        assert_eq!(a.linear(first).await.as_deref(), Some("own"));
        assert_eq!(a.linear(clone).await, None, "nothing moves by itself");
        let info = a.client.issue_links(first).await.unwrap();
        assert_eq!(info.reach, LinkReach::ThisClone);
        assert!(info.linear.this_clone && !info.kaneo.this_clone);

        a.change(first, LinkTracker::Linear, change).await.unwrap();

        let now = a.linear(first).await;
        assert!(now.as_deref().unwrap().starts_with("own"));
        assert_eq!(a.linear(clone).await, now);
        let info = a.client.issue_links(first).await.unwrap();
        assert_eq!(info.reach, LinkReach::OutsideFleet);
        assert_eq!(count(a.shared(), "scope = 'project'"), 0);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_copied_from_a_list_the_file_lost_a_part_of() {
    let a = machine(None).await;
    let (project, root) = a.project(Some(ORIGIN)).await;
    let tracker = LinkTracker::Linear;
    let add = |id: &str| LinkChange::Add {
        link: container(id),
    };
    let file = root.join(ensemblr_core::settings::FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    for (text, path) in [
        (
            "[linear]\nteams = [\"ENG\"]\nprojects = \"Website\"\n",
            "$.linear.projects",
        ),
        (
            "[linear]\nteams = \"ENG\"\nprojects = [\"Website\"]\n",
            "$.linear.teams",
        ),
        ("[linear\n", "$"),
    ] {
        std::fs::write(&file, text).unwrap();
        let path = path.to_owned();
        let unread = Failure::Integrations(IntegrationsFailure::IssueLinksFileUnread { path });

        let refused = a.change(project, tracker, add("apps")).await;

        assert!(is_refusal(&refused, &unread), "{text}: {refused:?}");
        assert_eq!(a.linear(project).await, None);
    }

    pick(a.shared(), project, tracker, Some(&[container("own")]), 1).await;
    a.add(project, "more").await;
    assert_eq!(a.linear(project).await.as_deref(), Some("own more"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_over_a_list_only_another_clone_has_can_be_dropped() {
    let a = machine(None).await;
    let (project, _) = a.project(Some(ORIGIN)).await;
    let (_, other) = a.project(Some(SAME_ORIGIN)).await;
    let source = async || {
        let info = a.client.issue_links(project).await.unwrap();
        info.linear.source
    };
    a.add(project, "team").await;
    assert_eq!(source().await, LinkSource::Picked);

    let file = other.join(ensemblr_core::settings::FILE);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "[linear]\nteams = [\"ENG\"]\n").unwrap();

    assert_eq!(source().await, LinkSource::PickedOverFile);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_origin_that_has_a_pick_counts_at_once() {
    let a = machine(None).await;
    let (clone, _) = a.project(Some(ORIGIN)).await;
    a.add(clone, "the-origins").await;
    let (first, root) = a.project(None).await;
    a.add(first, "own").await;

    git(&root, &["remote", "add", "origin", SAME_ORIGIN]);

    assert_eq!(a.linear(first).await.as_deref(), Some("the-origins"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_waits_under_its_origin_and_returns_with_it() {
    let a = machine(None).await;
    let (project, root) = a.project(Some(ORIGIN)).await;
    a.add(project, "one").await;

    set_origin(&root, OTHER_ORIGIN);
    assert_eq!(a.linear(project).await, None);
    a.add(project, "other").await;
    assert_eq!(a.linear(project).await.as_deref(), Some("other"));

    set_origin(&root, SAME_ORIGIN);
    assert_eq!(a.linear(project).await.as_deref(), Some("one"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_outlives_its_clones_and_a_projects_own_goes_with_it() {
    let a = machine(None).await;
    let (one, root) = a.project(Some(ORIGIN)).await;
    let (two, _) = a.project(Some(SAME_ORIGIN)).await;
    let (lonely, lonely_root) = a.project(None).await;
    a.add(one, "team").await;
    a.add(lonely, "own").await;
    git(&lonely_root, &["remote", "add", "origin", OTHER_ORIGIN]);
    assert_eq!(a.linear(two).await.as_deref(), Some("team"));

    for project in [one, two, lonely] {
        a.client.remove_project(project).await.unwrap();
    }

    let again = a.client.add_project(&root).await.unwrap().id;
    assert_eq!(a.linear(again).await.as_deref(), Some("team"));
    let again = a.client.add_project(&lonely_root).await.unwrap().id;
    assert_eq!(a.linear(again).await, None);
    assert_eq!(count(a.shared(), "true"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn leaving_the_fleet_brings_back_the_pick_from_before_the_origin() {
    let a = machine(None).await;
    a.client.fleet_join().await.unwrap();
    let (first, root) = a.project(None).await;
    a.add(first, "own").await;
    let (clone, _) = a.project(Some(ORIGIN)).await;
    a.add(clone, "shared").await;
    git(&root, &["remote", "add", "origin", ORIGIN]);
    assert_eq!(a.linear(first).await.as_deref(), Some("shared"));

    let me = items::me(a.shared()).unwrap();
    a.client.fleet_remove(me).await.unwrap();

    assert_eq!(a.linear(first).await.as_deref(), Some("own"));
    assert_eq!(a.linear(clone).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn following_the_file_hides_an_older_pick_for_good() {
    let a = machine(None).await;
    let (first, root) = a.project(None).await;
    let (other, other_root) = a.project(None).await;
    a.add(first, "own").await;
    a.add(other, "others-own").await;
    for root in [&root, &other_root] {
        git(root, &["remote", "add", "origin", ORIGIN]);
    }

    a.change(first, LinkTracker::Linear, LinkChange::FollowFile)
        .await
        .unwrap();

    assert_eq!(a.linear(first).await, None);
    assert_eq!(
        a.linear(other).await,
        None,
        "it is the repository's choice, not this clone's"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn two_changes_made_from_one_old_pane_both_hold() {
    let a = machine(None).await;
    let (project, root) = a.project(Some(ORIGIN)).await;
    std::fs::create_dir_all(root.join(".ensemblr")).unwrap();
    std::fs::write(
        root.join(".ensemblr/settings.toml"),
        "[linear]\nteams = [\"ENG\", \"OPS\"]\n",
    )
    .unwrap();
    let remove = |id: &str| LinkChange::Remove {
        kind: LinkKind::Container,
        id: id.to_owned(),
    };

    a.add(project, "new").await;
    a.change(project, LinkTracker::Linear, remove("OPS"))
        .await
        .unwrap();
    assert_eq!(a.linear(project).await.as_deref(), Some("ENG new"));

    a.change(project, LinkTracker::Linear, remove("gone"))
        .await
        .unwrap();
    a.add(project, "new").await;
    assert_eq!(a.linear(project).await.as_deref(), Some("ENG new"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_that_changes_nothing_writes_nothing() {
    let a = machine(None).await;
    let (project, _) = a.project(Some(ORIGIN)).await;
    for change in [LinkChange::FollowFile, LinkChange::Share] {
        a.change(project, LinkTracker::Linear, change)
            .await
            .unwrap();
    }
    assert_eq!(count(a.shared(), "true"), 0);

    pick(a.shared(), project, LinkTracker::Linear, Some(&[]), 7).await;
    let gone = LinkChange::Remove {
        kind: LinkKind::Container,
        id: "gone".to_owned(),
    };
    a.change(project, LinkTracker::Linear, gone).await.unwrap();
    assert_eq!(count(a.shared(), "picked_at = 7"), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_list_the_tracker_cant_keep_and_an_unknown_project_are_refused() {
    let a = machine(None).await;
    let (project, _) = a.project(None).await;
    let add = |project, link| a.change(project, LinkTracker::Kaneo, LinkChange::Add { link });
    let invalid = Failure::InvalidRequest {
        field: "change".to_owned(),
    };

    assert!(is_refusal(
        &add(project, project_link("next")).await,
        &invalid
    ));
    assert!(is_refusal(&add(project, container("")).await, &invalid));
    let nobody = ProjectId::from_uuid(uuid::Uuid::nil());
    let unknown = Failure::UnknownProject { project: nobody };
    assert!(is_refusal(&add(nobody, container("web")).await, &unknown));
    assert!(a.client.issue_links(nobody).await.is_err());
    assert_eq!(count(a.shared(), "true"), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pick_that_cant_be_read_hides_no_other_and_only_the_file_replaces_it() {
    let fake = linear_with_issues().await;
    let a = machine(Some(&fake)).await;
    let account = sign_in(a.shared(), &fake, "org").await;
    let tracker = LinkTracker::Linear;
    let (broken, _) = a.project(Some(ORIGIN)).await;
    a.add(broken, "team").await;
    damage(a.shared(), "github.com/acme/web", tracker);
    a.client.refresh_trackers(true).await.unwrap();
    assert!(backlog(&a.client).await.is_empty(), "it takes nothing");
    let mut feed = a.client.subscribe_trackers().await.unwrap();

    let (other, _) = a.project(None).await;
    let next = LinkChange::Add {
        link: project_link("next"),
    };
    pick(a.shared(), other, tracker, Some(&[container("none")]), 1).await;
    a.change(other, tracker, next.clone()).await.unwrap();
    until("the other repository's issue is listed", || async {
        backlog(&a.client).await == ["ENG-1"]
    })
    .await;

    let info = a.client.issue_links(broken).await.unwrap().linear;
    assert_eq!(info.source, LinkSource::Unreadable);
    assert_eq!((info.rows.len(), info.this_clone), (0, false));
    assert!(is_refusal(
        &a.change(broken, tracker, next).await,
        &UNREADABLE
    ));
    let issue = SourceRequest::LinearIssue {
        account,
        issue: LinearIssueId::new("one"),
    };
    assert!(is_refusal(&a.create(broken, issue).await, &UNREADABLE));
    assert_eq!(damaged(a.shared()), 1);

    a.change(broken, tracker, LinkChange::FollowFile)
        .await
        .unwrap();
    assert_eq!(damaged(a.shared()), 0);
    while !moved(&mut feed).await.0.contains(&"two".to_owned()) {}
    assert_eq!(backlog(&a.client).await, ["ENG-1", "ENG-2"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kaneo_pick_and_each_clone_that_has_it_have_setup_look_again() {
    let a = machine(None).await;
    let mut setup = a.client.subscribe_setup().await.unwrap();
    let unconnected = CheckState::Warning(CheckProblem::KaneoNotConnected);
    let (project, root) = a.project(Some(ORIGIN)).await;
    kaneo_stands(&mut setup, &CheckState::Passed).await;
    let web = LinkChange::Add {
        link: container("web"),
    };
    let not_web = LinkChange::Remove {
        kind: LinkKind::Container,
        id: "web".to_owned(),
    };

    for (change, stands) in [
        (web.clone(), &unconnected),
        (not_web, &CheckState::Passed),
        (web, &unconnected),
    ] {
        a.change(project, LinkTracker::Kaneo, change).await.unwrap();
        kaneo_stands(&mut setup, stands).await;
    }

    a.client.remove_project(project).await.unwrap();
    kaneo_stands(&mut setup, &CheckState::Passed).await;
    a.client.add_project(&root).await.unwrap();
    kaneo_stands(&mut setup, &unconnected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn another_origin_in_a_watched_checkout_changes_the_backlog_and_setup() {
    let fake = linear_with_issues().await;
    let a = node_with(|config| {
        config.integrations.linear = Some(fake.endpoints());
        config.watch_files = true;
    })
    .await;
    sign_in(a.shared(), &fake, "org").await;
    a.client.refresh_trackers(true).await.unwrap();
    let (project, root) = a.project(Some(ORIGIN)).await;
    let next = [project_link("next")];
    pick(a.shared(), project, LinkTracker::Linear, Some(&next), 1).await;
    let web = [container("web")];
    pick(a.shared(), project, LinkTracker::Kaneo, Some(&web), 1).await;
    a.create(project, SourceRequest::DefaultBranch)
        .await
        .unwrap();
    until("only the project's issue is listed", || async {
        backlog(&a.client).await == ["ENG-1"]
    })
    .await;
    let mut feed = a.client.subscribe_trackers().await.unwrap();
    let mut setup = a.client.subscribe_setup().await.unwrap();
    let unconnected = CheckState::Warning(CheckProblem::KaneoNotConnected);
    kaneo_stands(&mut setup, &unconnected).await;

    set_origin(&root, OTHER_ORIGIN);

    assert_eq!(moved(&mut feed).await, (vec!["two".to_owned()], vec![]));
    kaneo_stands(&mut setup, &CheckState::Passed).await;
}
