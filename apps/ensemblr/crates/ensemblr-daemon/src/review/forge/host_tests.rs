//! A signed-in `glab` host makes its checkout origin GitLab (ADR 0239).

use ensemblr_core::forge::{Forge, ForgeSetting};

use super::fixture::World;
use crate::glab::GlabHost;

/// A `glab` host signed in with a stored token.
fn host(name: &str) -> GlabHost {
    GlabHost {
        host: name.to_owned(),
        user: None,
        source: ensemblr_core::setup::TokenSource::Stored,
    }
}

#[tokio::test]
async fn a_signed_in_host_makes_its_origin_gitlab_and_a_stranger_has_none() {
    let world = World::new().await;
    let shared = &world.shared;
    let url = "git@git.example.test:team/app/api.git";
    assert_eq!(
        crate::forge::classify_url(shared, url, ForgeSetting::Auto),
        None
    );

    shared.review.hosts.set(vec![host("Git.Example.Test")]);
    let repo = crate::forge::classify_url(shared, url, ForgeSetting::Auto).unwrap();
    assert_eq!(repo.forge, Forge::Gitlab);
    assert_eq!(repo.path, "team/app/api");
    assert_eq!(repo.web_url, "https://git.example.test/team/app/api");

    assert_eq!(
        crate::forge::classify_url(shared, url, ForgeSetting::None),
        None
    );
    assert_eq!(
        crate::forge::classify_url(
            shared,
            "https://github.com.evil.example/o/r.git",
            ForgeSetting::Auto
        ),
        None
    );
}

/// A host `glab` signs in to after `gh` spoke for it is GitLab's from then on:
/// what `gh` verified there is neither shown nor acted on.
#[tokio::test]
async fn a_host_that_became_gitlab_withdraws_what_gh_said_of_it() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    world.set_origin("git@git.example.test:octocat/demo.git");
    super::refresh(shared, workspace, false).await.unwrap();
    assert!(super::current(shared, workspace).await.is_some());

    shared.review.hosts.set(vec![host("git.example.test")]);

    assert!(super::current(shared, workspace).await.is_none());
    let checks = super::view::checks_view(shared, workspace).await;
    assert_eq!(checks.forge, Some(Forge::Gitlab));
}
