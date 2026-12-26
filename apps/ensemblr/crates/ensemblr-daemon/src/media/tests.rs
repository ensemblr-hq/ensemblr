//! The rules a picture in an answer follows, as Concierge's daemon has
//! them: a file only inside the worktree, the web only over https under the
//! setting, public addresses only, and *Load image* once.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_core::SessionId;
use ensemblr_media::fetch::MAX_PICTURE;
use ensemblr_media::testing::{Server, redirect, route};
use ensemblr_protocol::{BlobFailure, BlockReason, Failure, Media, MediaProblem};
use url::Url;

use super::{Asked, FETCHER, Fetches, Reach, allowed, file_within, local_places, picture, resolve};
use crate::blobs::readable;
use crate::context_files::trust_context_link;
use ensemblr_media::picture::{MAX_FETCHES, available_permits};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n not really";

const ON: Asked = Asked::ByAnswer {
    load_from_web: true,
};

const OFF: Asked = Asked::ByAnswer {
    load_from_web: false,
};

fn session() -> SessionId {
    "00000000-0000-7000-8000-000000000001".parse().unwrap()
}

fn blocked(name: &str, reason: BlockReason) -> Media {
    Media::Blocked {
        name: name.to_owned(),
        reason,
    }
}

/// A worktree holding `in.png`, a directory beside it holding `out.png`,
/// and a cache, canonical.
struct Places {
    _top: tempfile::TempDir,
    worktree: PathBuf,
    outside: PathBuf,
    cache: PathBuf,
}

fn places() -> Places {
    let top = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(top.path()).unwrap();
    let (worktree, outside) = (root.join("worktree"), root.join("outside"));
    for directory in [&worktree, &outside] {
        std::fs::create_dir_all(directory).unwrap();
    }
    std::fs::write(worktree.join("in.png"), PNG).unwrap();
    std::fs::write(outside.join("out.png"), PNG).unwrap();
    Places {
        _top: top,
        cache: root.join("cache"),
        worktree,
        outside,
    }
}

fn reach<'a>(places: &Places, fetches: &'a Fetches) -> Reach<'a> {
    Reach {
        session: session(),
        worktree: places.worktree.clone(),
        cache: places.cache.clone(),
        fetcher: FETCHER.reaching_local(),
        fetches,
    }
}

async fn shown(reach: &Reach<'_>, reference: &str) -> Media {
    resolve(reach, reference, false, ON).await
}

fn path_of(path: &Path) -> String {
    path.display().to_string()
}

#[tokio::test]
async fn a_file_shows_inside_the_worktree_and_not_outside_it() {
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let inside = places.worktree.join("in.png");
    let file = Media::File {
        path: inside.clone(),
    };
    assert_eq!(shown(&reach, &path_of(&inside)).await, file);
    assert_eq!(shown(&reach, "in.png").await, file);
    assert_eq!(
        shown(&reach, &format!("file://{}", path_of(&inside))).await,
        file
    );
    assert_eq!(
        shown(&reach, &path_of(&places.outside.join("out.png"))).await,
        blocked("out.png", BlockReason::OutsideWorktree)
    );
    assert_eq!(
        shown(&reach, "../outside/out.png").await,
        blocked("out.png", BlockReason::OutsideWorktree)
    );
    assert_eq!(
        shown(&reach, "nowhere.png").await,
        blocked("nowhere.png", BlockReason::Failed(MediaProblem::Missing))
    );
}

#[tokio::test]
async fn a_link_in_the_worktree_to_a_file_outside_it_doesnt_show() {
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    std::os::unix::fs::symlink(
        places.outside.join("out.png"),
        places.worktree.join("link.png"),
    )
    .unwrap();
    std::os::unix::fs::symlink(&places.outside, places.worktree.join("away")).unwrap();
    for (reference, name) in [("link.png", "link.png"), ("away/out.png", "out.png")] {
        assert_eq!(
            shown(&reach, reference).await,
            blocked(name, BlockReason::OutsideWorktree),
            "{reference}"
        );
    }
}

#[tokio::test]
async fn a_shared_context_swapped_after_it_was_read_shows_nothing_outside() {
    let places = places();
    let root = places.outside.with_file_name("root");
    let context = root.join(".context");
    std::fs::create_dir_all(&context).unwrap();
    std::fs::write(context.join("shared.png"), PNG).unwrap();
    std::os::unix::fs::symlink(&context, places.worktree.join(".context")).unwrap();
    trust_context_link(&places.worktree, &root).unwrap();

    let within = local_places(&places.worktree);
    let shared = Path::new(".context/shared.png");
    assert_eq!(
        file_within(&within, &places.worktree, shared).await,
        Media::File {
            path: context.join("shared.png")
        }
    );

    std::fs::remove_dir_all(&context).unwrap();
    std::os::unix::fs::symlink(&places.outside, &context).unwrap();
    let media = file_within(&within, &places.worktree, Path::new(".context/out.png")).await;
    assert_eq!(media, blocked("out.png", BlockReason::OutsideWorktree));
    assert_eq!(
        readable(media),
        Err(Failure::Blob(BlobFailure::OutsideReach))
    );
}

#[tokio::test]
async fn a_script_named_as_a_picture_shows_nothing() {
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    std::fs::write(places.worktree.join("run.sh"), b"#!/bin/sh\n").unwrap();
    std::os::unix::fs::symlink(
        places.worktree.join("run.sh"),
        places.worktree.join("clip.mp4"),
    )
    .unwrap();
    std::fs::write(places.worktree.join("notes.txt"), b"hi").unwrap();
    for reference in ["clip.mp4", "notes.txt"] {
        assert_eq!(
            shown(&reach, reference).await,
            blocked(reference, BlockReason::Failed(MediaProblem::NotAnImage)),
            "{reference}"
        );
    }
}

#[test]
fn an_answer_reaches_only_https_and_only_while_the_setting_is_on() {
    let https = Url::parse("https://example.com/a.png").unwrap();
    let http = Url::parse("http://example.com/a.png").unwrap();
    assert_eq!(allowed(&https, ON), Ok(()));
    assert_eq!(allowed(&http, ON), Err(BlockReason::NotHttps));
    assert_eq!(allowed(&https, OFF), Err(BlockReason::WebOff));
    assert_eq!(allowed(&http, Asked::Once), Ok(()));
}

#[tokio::test]
async fn an_http_picture_a_link_or_any_with_the_setting_off_is_never_requested() {
    let server = Server::start(vec![route("/a.png", "image/png", PNG)]);
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let url = server.url("/a.png");
    assert_eq!(
        resolve(&reach, url.as_str(), false, ON).await,
        blocked("127.0.0.1", BlockReason::NotHttps)
    );
    assert_eq!(
        resolve(&reach, url.as_str(), false, OFF).await,
        blocked("127.0.0.1", BlockReason::WebOff)
    );
    assert_eq!(resolve(&reach, url.as_str(), true, ON).await, Media::Link);
    assert_eq!(server.hits(), 0);
}

#[tokio::test]
async fn load_image_fetches_once_into_the_cache_without_cookies_or_a_referrer() {
    let server = Server::start(vec![route("/a.png", "image/png", PNG)]);
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let url = server.url("/a.png");

    let Media::File { path } = resolve(&reach, url.as_str(), false, Asked::Once).await else {
        panic!("not fetched");
    };
    assert!(path.starts_with(&places.cache), "{}", path.display());
    assert!(!path.starts_with(&places.worktree), "{}", path.display());
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
    let again = resolve(&reach, url.as_str(), false, Asked::Once).await;
    assert_eq!(again, Media::File { path });
    assert_eq!(server.hits(), 1, "the second resolve is a cache hit");
    let head = server.heads()[0].to_ascii_lowercase();
    assert!(
        !head.contains("\ncookie:") && !head.contains("\nreferer:"),
        "{head}"
    );
    assert!(head.contains("\nuser-agent: ensemblr"), "{head}");
    assert!(head.contains("\naccept: image/*"), "{head}");
}

#[tokio::test]
async fn load_image_never_reads_a_file() {
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let inside = path_of(&places.worktree.join("in.png"));
    assert_eq!(
        resolve(&reach, &inside, false, Asked::Once).await,
        blocked(&inside, BlockReason::Failed(MediaProblem::Missing))
    );
}

#[tokio::test]
async fn a_redirect_is_followed_a_hop_at_a_time_and_not_forever() {
    let server = Server::start(vec![
        route("/a.png", "image/png", PNG),
        redirect("/moved.png", "/a.png"),
        redirect("/loop.png", "/loop.png"),
    ]);
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let moved = picture(&reach, &server.url("/moved.png"), Asked::Once).await;
    assert!(matches!(moved, Ok(Media::File { .. })), "{moved:?}");
    assert_eq!(
        picture(&reach, &server.url("/loop.png"), Asked::Once).await,
        Err(MediaProblem::Unreachable)
    );
}

#[tokio::test]
async fn a_picture_over_ten_megabytes_or_not_a_picture_is_refused() {
    let big = vec![0u8; usize::try_from(MAX_PICTURE).unwrap() + 1];
    let server = Server::start(vec![
        route("/big.png", "image/png", &big),
        route("/unsized.png", "image/png", &big).unsized_body(),
        route("/page", "text/html", b"<html></html>"),
    ]);
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    for (path, problem) in [
        ("/big.png", MediaProblem::TooLarge),
        ("/unsized.png", MediaProblem::TooLarge),
        ("/page", MediaProblem::NotAnImage),
        ("/missing.png", MediaProblem::Unreachable),
    ] {
        assert_eq!(
            picture(&reach, &server.url(path), Asked::Once).await,
            Err(problem),
            "{path}"
        );
    }
    assert_eq!(
        std::fs::read_dir(&places.cache).map_or(0, Iterator::count),
        0
    );
}

#[tokio::test]
async fn this_computer_and_its_network_are_never_reached() {
    let server = Server::start(vec![route("/a.png", "image/png", PNG)]);
    let places = places();
    let fetches = Fetches::default();
    let reach = Reach {
        fetcher: FETCHER,
        ..reach(&places, &fetches)
    };
    for url in [
        server.url("/a.png"),
        Url::parse("https://localhost/a.png").unwrap(),
        Url::parse("https://192.168.1.1/a.png").unwrap(),
        Url::parse("https://[::1]/a.png").unwrap(),
    ] {
        assert_eq!(
            picture(&reach, &url, Asked::Once).await,
            Err(MediaProblem::LocalAddress),
            "{url}"
        );
    }
    assert_eq!(server.hits(), 0);
}

#[tokio::test]
async fn a_picture_another_request_is_fetching_is_pending() {
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let url = Url::parse("http://127.0.0.1:9/a.png").unwrap();
    let _fetching = fetches.start(session(), url.as_str()).unwrap();
    assert_eq!(picture(&reach, &url, Asked::Once).await, Ok(Media::Pending));
}

#[tokio::test]
async fn a_fetch_whose_request_went_away_keeps_its_mark_and_its_permit_until_it_ends() {
    let slow = route("/slow.png", "image/png", PNG).delayed(Duration::from_secs(1));
    let server = Server::start(vec![slow]);
    let places = places();
    let fetches = Fetches::default();
    let reach = reach(&places, &fetches);
    let url = server.url("/slow.png");
    let asked = picture(&reach, &url, Asked::Once);
    let gone = tokio::time::timeout(Duration::from_millis(300), asked).await;
    assert!(gone.is_err(), "the request goes away mid-fetch");
    assert_eq!(picture(&reach, &url, Asked::Once).await, Ok(Media::Pending));
    // nextest runs each test in a process of its own, so no other fetch
    // holds one.
    assert_eq!(available_permits(), MAX_FETCHES - 1);
}
