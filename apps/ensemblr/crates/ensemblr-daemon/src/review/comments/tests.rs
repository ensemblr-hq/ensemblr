//! The shapes phase 12's Control layer calls (plan §6 "done when" #5):
//! resolve one way, an agent's comment stamped as the agent's, and the
//! list without GitHub's threads.

use ensemblr_core::RepoPath;
use ensemblr_core::SessionId;
use ensemblr_core::review::CommentId;
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_protocol::{NewComment, Request, ReviewRequest};

use super::{add, list, resolve};
use crate::ops;
use crate::review::forge::fixture::World;

fn new(line: Option<u32>, body: &str) -> NewComment {
    NewComment {
        path: RepoPath::parse("README.md").unwrap(),
        line,
        side: Side::New,
        body: body.to_owned(),
    }
}

#[tokio::test]
async fn an_agent_resolves_one_way_and_what_it_cant_resolve_is_one_bucket() {
    let world = World::new().await;
    let other = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let agent = CommentAuthor::Agent { session };
    let ids = add(
        shared,
        workspace,
        agent.clone(),
        vec![new(Some(0), "one"), new(None, "two"), new(None, "three")],
    )
    .await
    .unwrap();
    let foreign = add(
        &other.shared,
        other.workspace,
        CommentAuthor::User,
        vec![new(None, "x")],
    )
    .await
    .unwrap()[0];
    resolve(shared, workspace, vec![ids[1]], CommentAuthor::User)
        .await
        .unwrap();
    ops::answer(
        shared,
        Request::Review(ReviewRequest::DeleteComment {
            workspace,
            comment: ids[2],
        }),
    )
    .await
    .unwrap();
    let unknown = CommentId::from_uuid(uuid::Uuid::now_v7());

    let resolved = resolve(
        shared,
        workspace,
        vec![ids[0], ids[1], ids[2], foreign, unknown],
        agent.clone(),
    )
    .await
    .unwrap();

    assert_eq!(resolved.changed, [ids[0]]);
    assert_eq!(resolved.not_found, [ids[1], ids[2], foreign, unknown]);
    let listed = list(shared, workspace, None, false).await.unwrap();
    assert_eq!(listed.len(), 2);
    assert!(
        listed
            .iter()
            .all(|view| view.comment.author == agent || view.comment.id == ids[1])
    );
    assert_eq!(
        listed[0].comment.author, agent,
        "written by the agent, stamped as it"
    );
}

#[tokio::test]
async fn the_list_leaves_githubs_threads_out_unless_asked() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    world.write(
        "threads-7.json",
        r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"nodes":[{"isResolved":false,"isOutdated":false,"path":"README.md","line":1,"originalLine":1,"diffSide":"RIGHT","comments":{"nodes":[{"author":{"login":"hubot"},"body":"Nice.","url":"https://github.com/octocat/demo/pull/7#discussion_r1","createdAt":"2026-10-20T09:12:44Z"}]}}],"pageInfo":{"hasNextPage":false,"endCursor":null}}}}}}"#,
    );
    crate::review::forge::refresh(shared, workspace, false)
        .await
        .unwrap();
    add(
        shared,
        workspace,
        CommentAuthor::User,
        vec![new(None, "ours")],
    )
    .await
    .unwrap();

    let ours = list(shared, workspace, None, false).await.unwrap();
    let all = list(shared, workspace, None, true).await.unwrap();

    assert_eq!(ours.len(), 1);
    assert_eq!(all.len(), 2);
    let github = |views: &[ensemblr_protocol::CommentView]| {
        views
            .iter()
            .find(|view| matches!(&view.comment.author, CommentAuthor::Github { login, .. } if login == "hubot"))
            .map(|view| view.comment.id)
    };
    let again = list(shared, workspace, None, true).await.unwrap();
    assert!(github(&all).is_some());
    assert_eq!(github(&again), github(&all), "a thread's id is stable");
}

/// Ten lines, the fifth `let answer = 42;`, two `}` lines.
const LIB: &str = "fn one() {}\nfn two() {}\n\nfn main() {\n    let answer = 42;\n    println!(\"{answer}\");\n}\n\nfn three() {\n}\n";

/// A comment on `line` of `lib.rs` as `LIB` has it, then `lib.rs` as
/// `edit` makes it, relocated.
async fn relocated(
    line: u32,
    edit: impl FnOnce(&std::path::Path),
) -> ensemblr_core::review::anchor::Placement {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    std::fs::write(world.worktree.join("lib.rs"), LIB).unwrap();
    let mut comment = new(Some(line), "here");
    comment.path = RepoPath::parse("lib.rs").unwrap();
    let id = add(shared, workspace, CommentAuthor::User, vec![comment])
        .await
        .unwrap()[0];
    edit(&world.worktree);
    super::positions::relocate(shared, workspace, |_| true).await;
    let comment = shared
        .review
        .records
        .read(workspace, |state| state.comments[&id].clone());
    super::positions::placement(shared, workspace, &comment)
}

#[tokio::test]
async fn a_comment_follows_lines_inserted_above_it() {
    let placement = relocated(4, |worktree| {
        std::fs::write(worktree.join("lib.rs"), format!("// a\n// b\n// c\n{LIB}")).unwrap();
    })
    .await;

    assert_eq!(
        placement,
        ensemblr_core::review::anchor::Placement::At { line: 7 }
    );
}

#[tokio::test]
async fn a_comment_whose_line_was_edited_or_whose_file_went_is_outdated() {
    let edited = relocated(4, |worktree| {
        std::fs::write(worktree.join("lib.rs"), LIB.replace("42", "43")).unwrap();
    })
    .await;
    let gone = relocated(4, |worktree| {
        std::fs::remove_file(worktree.join("lib.rs")).unwrap();
    })
    .await;

    assert_eq!(edited, ensemblr_core::review::anchor::Placement::Outdated);
    assert_eq!(gone, ensemblr_core::review::anchor::Placement::Outdated);
}

#[tokio::test]
async fn a_comment_comes_back_with_its_file_restored_byte_for_byte() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    let lib = world.worktree.join("lib.rs");
    std::fs::write(&lib, LIB).unwrap();
    let mut comment = new(Some(4), "here");
    comment.path = RepoPath::parse("lib.rs").unwrap();
    let id = add(shared, workspace, CommentAuthor::User, vec![comment])
        .await
        .unwrap()[0];
    std::fs::remove_file(&lib).unwrap();
    super::positions::relocate(shared, workspace, |_| true).await;
    std::fs::write(&lib, LIB).unwrap();

    super::positions::relocate(shared, workspace, |_| true).await;

    let comment = shared
        .review
        .records
        .read(workspace, |state| state.comments[&id].clone());
    assert_eq!(
        super::positions::placement(shared, workspace, &comment),
        ensemblr_core::review::anchor::Placement::At { line: 4 }
    );
}

#[tokio::test]
async fn a_comment_on_one_of_two_identical_lines_comes_back_in_identical_bytes() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    let twins = world.worktree.join("twins.txt");
    std::fs::write(&twins, "same\nsame\n").unwrap();
    let mut comment = new(Some(1), "here");
    comment.path = RepoPath::parse("twins.txt").unwrap();
    let id = add(shared, workspace, CommentAuthor::User, vec![comment])
        .await
        .unwrap()[0];
    std::fs::remove_file(&twins).unwrap();
    super::positions::relocate(shared, workspace, |_| true).await;
    std::fs::write(&twins, "same\nsame\n").unwrap();

    super::positions::relocate(shared, workspace, |_| true).await;

    let comment = shared
        .review
        .records
        .read(workspace, |state| state.comments[&id].clone());
    let at_one = ensemblr_core::review::anchor::Placement::At { line: 1 };
    assert_eq!(
        super::positions::placement(shared, workspace, &comment),
        at_one
    );

    let stale = super::positions::Position {
        content: comment.anchor.content,
        line: None,
        placement: ensemblr_core::review::anchor::Placement::Outdated,
    };
    crate::state::lock(&shared.review.comments.positions)
        .entry(workspace)
        .or_default()
        .insert(id, stale);

    super::positions::relocate(shared, workspace, |_| true).await;

    assert_eq!(
        super::positions::placement(shared, workspace, &comment),
        at_one
    );
}

#[tokio::test]
async fn without_the_old_text_a_repeated_line_goes_where_its_context_matches() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    std::fs::write(world.worktree.join("lib.rs"), LIB).unwrap();
    let mut comment = new(Some(6), "this brace");
    comment.path = RepoPath::parse("lib.rs").unwrap();
    let id = add(shared, workspace, CommentAuthor::User, vec![comment])
        .await
        .unwrap()[0];
    // As after a restart: the text it sat in is known by no cache.
    if let Some(position) = crate::state::lock(&shared.review.comments.positions)
        .get_mut(&workspace)
        .and_then(|positions| positions.get_mut(&id))
    {
        position.content = ensemblr_core::review::ContentHash::from_bytes([7; 20]);
    }
    std::fs::write(
        world.worktree.join("lib.rs"),
        format!("fn zero() {{\n}}\n{LIB}"),
    )
    .unwrap();

    super::positions::relocate(shared, workspace, |_| true).await;

    let comment = shared
        .review
        .records
        .read(workspace, |state| state.comments[&id].clone());
    assert_eq!(
        super::positions::placement(shared, workspace, &comment),
        ensemblr_core::review::anchor::Placement::At { line: 8 },
        "the `}}` closing `main`, not the new one above it nor `three`'s"
    );
}
