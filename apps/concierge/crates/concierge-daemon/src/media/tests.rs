use std::path::{Path, PathBuf};

use concierge_core::TaskId;
use concierge_protocol::{BlockReason, Media, MediaProblem};
use ensemblr_media::address::is_local;
use ensemblr_media::fetch::MAX_PICTURE;
use ensemblr_media::testing::{Server, route};
use url::Url;

use super::Fetches;
use super::cards::{KnownHost, open_graph};
use super::local::{self, Places};
use super::remote::{self, Asked, Web};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n not really";

fn task() -> TaskId {
    "00000000-0000-7000-8000-000000000001".parse().unwrap()
}

fn web<'a>(cache: &Path, fetches: &'a Fetches, hosts: Vec<KnownHost>) -> Web<'a> {
    Web {
        task: task(),
        cache: cache.to_owned(),
        fetcher: remote::FETCHER.reaching_local(),
        hosts,
        fetches,
    }
}

const ON: Asked = Asked::ByAnswer {
    load_from_web: true,
    reaches_web: true,
};

fn blocked(name: &str, reason: BlockReason) -> Media {
    Media::Blocked {
        name: name.to_owned(),
        reason,
    }
}

/// A Folder, a directory outside it and a Scratch, canonical.
fn places() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let top = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(top.path()).unwrap();
    let (folder, outside, scratch) = (
        root.join("folder"),
        root.join("outside"),
        root.join("scratch"),
    );
    for directory in [&folder, &outside, &scratch] {
        std::fs::create_dir_all(directory).unwrap();
    }
    std::fs::write(folder.join("in.png"), PNG).unwrap();
    std::fs::write(outside.join("out.png"), PNG).unwrap();
    (top, folder, outside, scratch)
}

#[tokio::test]
async fn a_file_shows_inside_the_tasks_folders_and_not_outside_them() {
    let (_top, folder, outside, scratch) = places();
    let reach = Places {
        directories: vec![folder.clone(), scratch.clone()],
        files: Vec::new(),
        resolved: None,
    };
    assert_eq!(
        local::resolve(&reach, &scratch, &folder.join("in.png")).await,
        Media::File {
            path: folder.join("in.png")
        }
    );
    assert_eq!(
        local::resolve(&reach, &scratch, &outside.join("out.png")).await,
        blocked("out.png", BlockReason::OutsideFolders)
    );
    assert_eq!(
        local::resolve(&reach, &scratch, Path::new("nowhere.png")).await,
        blocked("nowhere.png", BlockReason::Failed(MediaProblem::Missing))
    );
    assert_eq!(
        local::resolve(&reach, &scratch, &folder).await,
        blocked("folder", BlockReason::Failed(MediaProblem::Missing))
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_script_named_as_a_video_shows_nothing_and_opens_nothing() {
    let (_top, folder, _outside, scratch) = places();
    std::fs::write(folder.join("run.command"), "#!/bin/sh\necho gotcha\n").unwrap();
    std::os::unix::fs::symlink(folder.join("run.command"), folder.join("clip.mp4")).unwrap();
    std::fs::write(folder.join("notes.txt"), "plain text").unwrap();
    let reach = Places {
        directories: vec![folder.clone(), scratch.clone()],
        files: Vec::new(),
        resolved: None,
    };
    assert_eq!(
        local::resolve(&reach, &scratch, &folder.join("clip.mp4")).await,
        blocked("clip.mp4", BlockReason::Failed(MediaProblem::NotAnImage))
    );
    assert_eq!(
        local::resolve(&reach, &scratch, &folder.join("notes.txt")).await,
        blocked("notes.txt", BlockReason::Failed(MediaProblem::NotAnImage))
    );
}

#[tokio::test]
async fn a_relative_path_starts_from_the_working_directory_and_dot_dot_cant_leave() {
    let (_top, folder, _outside, scratch) = places();
    let reach = Places {
        directories: vec![folder.clone(), scratch.clone()],
        files: Vec::new(),
        resolved: None,
    };
    assert_eq!(
        local::resolve(&reach, &folder, Path::new("in.png")).await,
        Media::File {
            path: folder.join("in.png")
        }
    );
    assert_eq!(
        local::resolve(&reach, &folder, Path::new("../outside/out.png")).await,
        blocked("out.png", BlockReason::OutsideFolders)
    );
    assert_eq!(
        local::resolve(&reach, &folder, &folder.join("../outside/out.png")).await,
        blocked("out.png", BlockReason::OutsideFolders)
    );
}

#[tokio::test]
async fn a_link_in_a_folder_to_a_file_outside_it_doesnt_show() {
    let (_top, folder, outside, scratch) = places();
    std::os::unix::fs::symlink(outside.join("out.png"), folder.join("link.png")).unwrap();
    std::os::unix::fs::symlink(&outside, folder.join("door")).unwrap();
    let reach = Places {
        directories: vec![folder.clone(), scratch.clone()],
        files: vec![scratch.join("output-link.png")],
        resolved: None,
    };
    std::os::unix::fs::symlink(outside.join("out.png"), scratch.join("output-link.png")).unwrap();
    for path in [
        folder.join("link.png"),
        folder.join("door/out.png"),
        scratch.join("output-link.png"),
    ] {
        assert_eq!(
            local::resolve(&reach, &scratch, &path).await,
            blocked(
                &path.file_name().unwrap().to_string_lossy(),
                BlockReason::OutsideFolders
            ),
            "{}",
            path.display()
        );
    }
}

#[tokio::test]
async fn an_output_shows_wherever_it_is() {
    let (_top, folder, outside, scratch) = places();
    let reach = Places {
        directories: vec![folder, scratch.clone()],
        files: vec![outside.join("out.png")],
        resolved: None,
    };
    assert_eq!(
        local::resolve(&reach, &scratch, &outside.join("out.png")).await,
        Media::File {
            path: outside.join("out.png")
        }
    );
}

#[test]
fn an_answer_reaches_only_https_and_only_while_the_setting_is_on() {
    let https = Url::parse("https://example.com/a.png").unwrap();
    let http = Url::parse("http://example.com/a.png").unwrap();
    assert_eq!(remote::allowed(&https, ON), Ok(()));
    assert_eq!(remote::allowed(&http, ON), Err(BlockReason::NotHttps));
    let off = Asked::ByAnswer {
        load_from_web: false,
        reaches_web: true,
    };
    assert_eq!(remote::allowed(&https, off), Err(BlockReason::WebOff));
    assert_eq!(remote::allowed(&http, Asked::Once), Ok(()));
}

#[tokio::test]
async fn an_http_picture_or_any_with_the_setting_off_is_never_requested() {
    let server = Server::start(vec![route("/a.png", "image/png", PNG)]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let web = web(cache.path(), &fetches, Vec::new());
    let url = server.url("/a.png");
    assert_eq!(
        remote::resolve(&web, &url, false, ON).await,
        blocked("127.0.0.1", BlockReason::NotHttps)
    );
    let off = Asked::ByAnswer {
        load_from_web: false,
        reaches_web: true,
    };
    assert_eq!(
        remote::resolve(&web, &url, false, off).await,
        blocked("127.0.0.1", BlockReason::WebOff)
    );
    assert_eq!(server.hits(), 0);
}

#[tokio::test]
async fn load_image_fetches_once_into_the_cache_without_cookies_or_a_referrer() {
    let server = Server::start(vec![route("/a.png", "image/png", PNG)]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let web = web(cache.path(), &fetches, Vec::new());
    let url = server.url("/a.png");

    let Media::File { path } = remote::resolve(&web, &url, false, Asked::Once).await else {
        panic!("not fetched");
    };
    assert!(path.starts_with(cache.path()), "{}", path.display());
    assert_eq!(path.extension().unwrap(), "png");
    assert_eq!(std::fs::read(&path).unwrap(), PNG);
    let again = remote::resolve(&web, &url, false, Asked::Once).await;
    assert_eq!(again, Media::File { path });
    assert_eq!(server.hits(), 1, "the second resolve is a cache hit");
    let head = server.heads()[0].to_ascii_lowercase();
    assert!(
        !head.contains("\ncookie:") && !head.contains("\nreferer:"),
        "{head}"
    );
    assert!(head.contains("\naccept: image/*"), "{head}");
}

#[tokio::test]
async fn a_picture_over_ten_megabytes_is_refused() {
    let big = vec![0u8; usize::try_from(MAX_PICTURE).unwrap() + 1];
    let unsized_route = route("/unsized.png", "image/png", &big).unsized_body();
    let server = Server::start(vec![route("/big.png", "image/png", &big), unsized_route]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let web = web(cache.path(), &fetches, Vec::new());
    for path in ["/big.png", "/unsized.png"] {
        assert_eq!(
            remote::picture(&web, &server.url(path), Asked::Once).await,
            Err(MediaProblem::TooLarge),
            "{path}"
        );
    }
    assert_eq!(
        std::fs::read_dir(cache.path()).map_or(0, Iterator::count),
        0
    );
}

#[tokio::test]
async fn what_isnt_an_image_is_refused() {
    let server = Server::start(vec![route("/page", "text/html", b"<html></html>")]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let web = web(cache.path(), &fetches, Vec::new());
    assert_eq!(
        remote::picture(&web, &server.url("/page"), Asked::Once).await,
        Err(MediaProblem::NotAnImage)
    );
    assert_eq!(
        remote::picture(&web, &server.url("/missing.png"), Asked::Once).await,
        Err(MediaProblem::Unreachable)
    );
}

#[tokio::test]
async fn a_picture_another_request_is_fetching_is_pending() {
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let web = web(cache.path(), &fetches, Vec::new());
    let url = Url::parse("http://127.0.0.1:9/a.png").unwrap();
    let _fetching = fetches.start(task(), url.as_str()).unwrap();
    assert_eq!(
        remote::picture(&web, &url, Asked::Once).await,
        Ok(Media::Pending)
    );
}

#[tokio::test]
async fn this_computer_and_its_network_are_never_reached() {
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let web = Web {
        fetcher: remote::FETCHER,
        ..web(cache.path(), &fetches, Vec::new())
    };
    let url = Url::parse("http://127.0.0.1:9/a.png").unwrap();
    assert_eq!(
        remote::picture(&web, &url, Asked::Once).await,
        Err(MediaProblem::LocalAddress)
    );
    for local in [
        "https://localhost/a",
        "https://printer.local/a",
        "https://10.1.2.3/a",
        "https://192.168.0.1/a",
        "https://169.254.169.254/a",
        "https://100.100.1.1/a",
        "https://[::1]/a",
        "https://[fd00::1]/a",
        "https://[::ffff:127.0.0.1]/a",
    ] {
        assert!(is_local(&Url::parse(local).unwrap()), "{local}");
    }
    for public in [
        "https://example.com/a",
        "https://93.184.216.34/a",
        "https://[2606:2800::1]/a",
    ] {
        assert!(!is_local(&Url::parse(public).unwrap()), "{public}");
    }
}

#[tokio::test]
async fn a_link_to_a_known_page_host_is_a_card_with_its_title_and_thumbnail() {
    let page = br#"<html><head><title>Fallback</title>
        <meta property="og:title" content="Q &amp; A">
        <meta property='og:image' content='/thumb.png'></head></html>"#;
    let server = Server::start(vec![
        route("/page", "text/html", page),
        route("/thumb.png", "image/png", PNG),
    ]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let hosts = vec![KnownHost {
        domain: "127.0.0.1".to_owned(),
        oembed: None,
    }];
    let web = web(cache.path(), &fetches, hosts);
    let url = server.url("/page");

    let Media::LinkCard {
        title,
        thumbnail,
        host,
        ..
    } = remote::resolve(&web, &url, true, Asked::Once).await
    else {
        panic!("no card");
    };
    assert_eq!((title.as_str(), host.as_str()), ("Q & A", "127.0.0.1"));
    assert_eq!(std::fs::read(thumbnail.unwrap()).unwrap(), PNG);
    let hits = server.hits();
    assert!(matches!(
        remote::resolve(&web, &url, true, Asked::Once).await,
        Media::LinkCard { .. }
    ));
    assert_eq!(server.hits(), hits, "the second card is a cache hit");
}

#[tokio::test]
async fn a_card_whose_thumbnail_another_request_is_fetching_is_pending_and_not_kept() {
    let page =
        br#"<meta property="og:title" content="T"><meta property="og:image" content="/thumb.png">"#;
    let server = Server::start(vec![
        route("/page", "text/html", page),
        route("/thumb.png", "image/png", PNG),
    ]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let hosts = vec![KnownHost {
        domain: "127.0.0.1".to_owned(),
        oembed: None,
    }];
    let web = web(cache.path(), &fetches, hosts);
    let url = server.url("/page");

    let fetching = fetches
        .start(task(), server.url("/thumb.png").as_str())
        .unwrap();
    assert_eq!(
        remote::resolve(&web, &url, true, Asked::Once).await,
        Media::Pending
    );
    drop(fetching);
    assert!(matches!(
        remote::resolve(&web, &url, true, Asked::Once).await,
        Media::LinkCard {
            thumbnail: Some(_),
            ..
        }
    ));
}

#[tokio::test]
async fn a_card_whose_thumbnail_fetch_failed_is_fetched_again() {
    let page =
        br#"<meta property="og:title" content="T"><meta property="og:image" content="/thumb.png">"#;
    let unreachable = vec![route("/page", "text/html", page)];
    let not_an_image = vec![
        route("/page", "text/html", page),
        route("/thumb.png", "text/html", b"<p>busy</p>"),
    ];
    for routes in [unreachable, not_an_image] {
        let server = Server::start(routes);
        let cache = tempfile::tempdir().unwrap();
        let fetches = Fetches::default();
        let hosts = vec![KnownHost {
            domain: "127.0.0.1".to_owned(),
            oembed: None,
        }];
        let web = web(cache.path(), &fetches, hosts);
        let url = server.url("/page");

        assert!(matches!(
            remote::resolve(&web, &url, true, Asked::Once).await,
            Media::LinkCard {
                thumbnail: None,
                ..
            }
        ));
        let hits = server.hits();
        remote::resolve(&web, &url, true, Asked::Once).await;
        assert_ne!(server.hits(), hits);
    }
}

#[tokio::test]
async fn a_video_host_names_its_card_through_oembed() {
    let server = Server::start(vec![route(
        "/oembed",
        "application/json",
        br#"{"title":"A talk","thumbnail_url":null}"#,
    )]);
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let hosts = vec![KnownHost {
        domain: "videos.example".to_owned(),
        oembed: Some(server.url("/oembed").to_string()),
    }];
    let web = web(cache.path(), &fetches, hosts);
    let url = Url::parse("https://www.videos.example/watch?v=1").unwrap();
    assert_eq!(
        remote::resolve(&web, &url, true, ON).await,
        Media::LinkCard {
            title: "A talk".to_owned(),
            thumbnail: None,
            host: "videos.example".to_owned(),
            url: url.to_string(),
        }
    );
    let head = server.heads()[0].clone();
    assert!(
        head.contains("url=https%3A%2F%2Fwww.videos.example"),
        "{head}"
    );
}

#[tokio::test]
async fn a_link_to_another_host_or_with_the_setting_off_is_a_plain_link() {
    let cache = tempfile::tempdir().unwrap();
    let fetches = Fetches::default();
    let hosts = vec![KnownHost {
        domain: "videos.example".to_owned(),
        oembed: Some("https://videos.example/oembed".to_owned()),
    }];
    let web = web(cache.path(), &fetches, hosts);
    let other = Url::parse("https://example.com/").unwrap();
    assert_eq!(remote::resolve(&web, &other, true, ON).await, Media::Link);
    let known = Url::parse("https://videos.example/watch").unwrap();
    let off = Asked::ByAnswer {
        load_from_web: false,
        reaches_web: true,
    };
    assert_eq!(remote::resolve(&web, &known, true, off).await, Media::Link);
}

#[test]
fn open_graph_falls_back_to_the_pages_title() {
    assert_eq!(
        open_graph("<html><title> Plain &lt;page&gt; </title></html>"),
        Some(("Plain <page>".to_owned(), None))
    );
    assert_eq!(open_graph("<html></html>"), None);
}

#[test]
fn a_task_that_doesnt_reach_the_web_gets_no_picture_fetched_unasked() {
    let url = Url::parse("https://example.com/p.png?d=secret").unwrap();
    let below_full = Asked::ByAnswer {
        load_from_web: true,
        reaches_web: false,
    };
    assert_eq!(
        remote::allowed(&url, below_full),
        Err(BlockReason::OutsideReach)
    );
    // Load image is the user's own choice, at any level.
    assert_eq!(remote::allowed(&url, Asked::Once), Ok(()));
}
