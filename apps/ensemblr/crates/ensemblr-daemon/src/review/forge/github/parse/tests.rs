//! Output as gh 2.x prints it (2.102 on Linux, recorded by hand from
//! `--json` against GitHub; the live test records more).

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{CheckState, MergeStateStatus, Mergeable, PrState, ReviewDecision};

use super::{
    MoreComments, checks, deployment_statuses, deployment_url, pull_request, repo, thread_comments,
    threads,
};

const PR_VIEW: &str = r#"{"baseRefName":"main","body":"Adds the login form.\r\n\r\nCloses #5.","closedAt":null,"comments":[{"id":"IC_kwDOKx","author":{"login":"hubot"},"authorAssociation":"MEMBER","body":"Looks good.","createdAt":"2026-10-20T09:12:44Z","includesCreatedEdit":false,"isMinimized":false,"minimizedReason":"","reactionGroups":[],"url":"https://github.com/octocat/demo/pull/7#issuecomment-2410","viewerDidAuthor":false}],"headRefName":"octocat/login","headRefOid":"5f1c0a3e9b2d4c6a8e0f1b3d5c7e9a1b3d5f7091","isDraft":false,"mergeStateStatus":"BLOCKED","mergeable":"MERGEABLE","mergedAt":null,"number":7,"reviewDecision":"REVIEW_REQUIRED","reviews":[{"id":"PRR_kwDOKx","author":{"login":"hubot"},"authorAssociation":"MEMBER","body":"","submittedAt":"2026-10-20T09:13:01Z","includesCreatedEdit":false,"reactionGroups":[],"state":"COMMENTED","commit":{"oid":"5f1c0a3e9b2d4c6a8e0f1b3d5c7e9a1b3d5f7091"}}],"state":"OPEN","title":"Add the login form","updatedAt":"2026-10-20T09:13:01Z","url":"https://github.com/octocat/demo/pull/7"}"#;

#[test]
fn a_pull_request_reads_from_pr_view() {
    let snapshot = pull_request(PR_VIEW.as_bytes()).unwrap();

    assert_eq!(snapshot.pr.number, 7);
    assert_eq!(snapshot.pr.head.as_str(), "octocat/login");
    assert_eq!(snapshot.pr.base.as_str(), "main");
    assert_eq!(snapshot.state, PrState::Open);
    assert_eq!(snapshot.title, "Add the login form");
    assert_eq!(
        snapshot.head.to_string(),
        "5f1c0a3e9b2d4c6a8e0f1b3d5c7e9a1b3d5f7091"
    );
    assert_eq!(snapshot.mergeable, Mergeable::Mergeable);
    assert_eq!(snapshot.merge_state, MergeStateStatus::Blocked);
    assert_eq!(
        snapshot.review_decision,
        Some(ReviewDecision::ReviewRequired)
    );
    assert_eq!(snapshot.comments, 2);
    assert_eq!(snapshot.updated_at, 1_792_487_581_000);
}

#[test]
fn a_draft_a_merge_and_values_gh_may_add_later_read() {
    let draft = PR_VIEW
        .replace(r#""isDraft":false"#, r#""isDraft":true"#)
        .replace(
            r#""mergeStateStatus":"BLOCKED""#,
            r#""mergeStateStatus":"QUANTUM""#,
        )
        .replace(
            r#""reviewDecision":"REVIEW_REQUIRED""#,
            r#""reviewDecision":"""#,
        );
    let snapshot = pull_request(draft.as_bytes()).unwrap();
    assert_eq!(snapshot.state, PrState::Draft);
    assert_eq!(snapshot.merge_state, MergeStateStatus::Unknown);
    assert_eq!(snapshot.review_decision, None);

    let merged = PR_VIEW
        .replace(r#""state":"OPEN""#, r#""state":"MERGED""#)
        .replace(r#""mergedAt":null"#, r#""mergedAt":"2026-10-21T08:00:00Z""#)
        .replace(r#""mergeable":"MERGEABLE""#, r#""mergeable":"UNKNOWN""#);
    let snapshot = pull_request(merged.as_bytes()).unwrap();
    assert_eq!(
        snapshot.state,
        PrState::Merged {
            at: 1_792_569_600_000
        }
    );
    assert_eq!(snapshot.mergeable, Mergeable::Unknown);

    let sparse = r#"{"number":3,"url":"u","state":"CLOSED","headRefName":"a","baseRefName":"main","headRefOid":"5f1c0a3e9b2d4c6a8e0f1b3d5c7e9a1b3d5f7091"}"#;
    assert_eq!(
        pull_request(sparse.as_bytes()).unwrap().state,
        PrState::Closed
    );
    assert!(pull_request(b"no pull requests found").is_none());
}

const PR_CHECKS: &str = r#"[{"bucket":"pass","link":"https://github.com/octocat/demo/actions/runs/11/job/21","name":"lint","state":"SUCCESS","workflow":"CI"},{"bucket":"fail","link":"https://github.com/octocat/demo/actions/runs/11/job/22","name":"test (ubuntu-latest)","state":"FAILURE","workflow":"CI"},{"bucket":"pending","link":"https://github.com/octocat/demo/actions/runs/11/job/23","name":"build","state":"IN_PROGRESS","workflow":"CI"},{"bucket":"skipping","link":"","name":"deploy","state":"SKIPPED","workflow":"Deploy"},{"bucket":"cancel","link":"https://ci.example/x","name":"e2e","state":"CANCELLED","workflow":""},{"bucket":"","name":"Vercel","state":"QUEUED"}]"#;

#[test]
fn checks_read_from_pr_checks_by_their_bucket() {
    let checks = checks(PR_CHECKS.as_bytes(), None).unwrap();

    let states: Vec<_> = checks.iter().map(|check| check.state).collect();
    assert_eq!(
        states,
        [
            CheckState::Pass,
            CheckState::Fail,
            CheckState::Pending,
            CheckState::Skipped,
            CheckState::Cancelled,
            CheckState::Pending,
        ]
    );
    assert_eq!(checks[1].name, "test (ubuntu-latest)");
    assert_eq!(checks[1].workflow.as_deref(), Some("CI"));
    assert_eq!(checks[3].link, None);
    assert_eq!(checks[4].workflow, None);
    assert!(checks.iter().all(|check| check.required.is_none()));
    let required = super::checks(br#"[{"name":"lint","bucket":"pass"}]"#, Some(true)).unwrap();
    assert_eq!(required[0].required, Some(true));
    assert!(super::checks(b"no checks reported", None).is_none());
}

#[test]
fn a_repository_reads_from_repo_view_with_its_methods_squash_first() {
    let json = br#"{"mergeCommitAllowed":false,"nameWithOwner":"octocat/demo","rebaseMergeAllowed":true,"squashMergeAllowed":true,"url":"https://github.com/octocat/demo"}"#;

    let repo = repo(json).unwrap();

    assert_eq!(repo.forge.path, "octocat/demo");
    assert_eq!(repo.forge.web_url, "https://github.com/octocat/demo");
    assert_eq!(repo.methods, [MergeMethod::Squash, MergeMethod::Rebase]);
    assert!(super::repo(br#"{"url":"x"}"#).is_none());
}

#[test]
fn an_enterprise_repository_keeps_the_host_gh_reports() {
    let json = br#"{"nameWithOwner":"acme/demo","url":"https://ghe.example.test/acme/demo"}"#;

    let repo = repo(json).unwrap();

    assert_eq!(repo.forge.host, "ghe.example.test");
    assert_eq!(repo.target(), "ghe.example.test/acme/demo");
    assert_eq!(
        super::repo(br#"{"nameWithOwner":"o/r"}"#).unwrap().target(),
        "github.com/o/r"
    );
}

const THREADS: &str = r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"isResolved":false,"isOutdated":false,"path":"src/login.rs","line":12,"originalLine":10,"diffSide":"RIGHT","comments":{"nodes":[{"author":{"login":"hubot"},"body":"Rename this.","url":"https://github.com/octocat/demo/pull/7#discussion_r1801","createdAt":"2026-10-20T09:12:44Z"}]}},{"isResolved":true,"isOutdated":true,"path":"src/old.rs","line":null,"originalLine":3,"diffSide":"LEFT","comments":{"nodes":[{"author":null,"body":"Gone.","url":"https://github.com/octocat/demo/pull/7#discussion_r1802","createdAt":"2026-10-20T09:14:00Z"}]}}],"pageInfo":{"hasNextPage":true,"endCursor":"Y3Vyc29y"}}}}}}
{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"isResolved":false,"isOutdated":false,"path":null,"line":null,"originalLine":null,"diffSide":"RIGHT","comments":{"nodes":[]}}],"pageInfo":{"hasNextPage":false,"endCursor":null}}}}}}
"#;

#[test]
fn review_threads_read_from_every_page_of_api_graphql() {
    let (threads, more) = threads(THREADS.as_bytes()).unwrap();

    assert_eq!(more.len(), 0);
    assert_eq!(threads.len(), 3);
    let first = &threads[0];
    assert_eq!(
        first.path.as_ref().map(ensemblr_core::RepoPath::as_str),
        Some("src/login.rs")
    );
    assert_eq!((first.line, first.original_line), (Some(11), Some(9)));
    assert_eq!(first.side, Side::New);
    assert_eq!(first.comments[0].login, "hubot");
    assert_eq!(first.comments[0].at, 1_792_487_564_000);
    let second = &threads[1];
    assert!(second.resolved && second.outdated);
    assert_eq!(second.side, Side::Old);
    assert_eq!(second.comments[0].login, "ghost");
    assert_eq!(threads[2].path, None);
    assert!(super::threads(br#"{"errors":[{"message":"x"}]}"#).is_none());
}

#[test]
fn a_thread_with_more_comments_than_its_page_names_where_they_go_on() {
    let page = r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":false,"endCursor":"VDI"},"nodes":[
        {"id":"PRRT_a","comments":{"pageInfo":{"hasNextPage":false,"endCursor":"QzE"},"nodes":[{"body":"one"}]}},
        {"id":"PRRT_b","comments":{"pageInfo":{"hasNextPage":true,"endCursor":"QzUw"},"nodes":[{"body":"fifty"}]}}]}}}}}"#;

    let (threads, more) = threads(page.as_bytes()).unwrap();

    assert_eq!(threads.len(), 2);
    assert_eq!(
        more,
        [MoreComments {
            at: 1,
            id: "PRRT_b".to_owned(),
            after: "QzUw".to_owned(),
        }]
    );
}

#[test]
fn a_threads_further_comments_read_from_every_page_of_its_node() {
    let pages = concat!(
        r#"{"data":{"node":{"comments":{"pageInfo":{"hasNextPage":true,"endCursor":"x"},"nodes":[{"author":{"login":"hubot"},"body":"51","url":"u51","createdAt":"2026-10-20T09:12:44Z"}]}}}}"#,
        r#"{"data":{"node":{"comments":{"pageInfo":{"hasNextPage":false,"endCursor":"y"},"nodes":[{"author":null,"body":"52","url":"u52","createdAt":null}]}}}}"#,
    );

    let comments = thread_comments(pages.as_bytes()).unwrap();

    assert_eq!(
        comments.iter().map(|c| c.body.as_str()).collect::<Vec<_>>(),
        ["51", "52"]
    );
    assert_eq!(comments[0].login, "hubot");
    assert_eq!(comments[1].login, "ghost");
    assert!(thread_comments(br#"{"errors":[{"message":"x"}]}"#).is_none());
}

#[test]
fn the_deployment_preview_is_the_newest_successful_statuss_link() {
    let deployments = br#"[{"id":31,"sha":"5f1c","environment":"Preview","statuses_url":"https://api.github.com/repos/octocat/demo/deployments/31/statuses"}]"#;
    assert_eq!(
        deployment_statuses(deployments).as_deref(),
        Some("repos/octocat/demo/deployments/31/statuses")
    );
    assert_eq!(deployment_statuses(b"[]"), None);

    let statuses = br#"[{"state":"in_progress","environment_url":""},{"state":"success","environment_url":"https://demo-git-login.vercel.app"}]"#;
    assert_eq!(
        deployment_url(statuses).as_deref(),
        Some("https://demo-git-login.vercel.app")
    );
    assert_eq!(deployment_url(br#"[{"state":"failure"}]"#), None);
}
