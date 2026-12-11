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
