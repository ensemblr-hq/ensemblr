//! The archive Install against a release served on loopback, with a fake
//! `unzip` and a fake `codesign`, so no real binary is ever downloaded or
//! run and the user's `~/.local/bin` is never touched.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use sha2::{Digest, Sha256};

use super::{ArchiveError, GITHUB_TEAM, install};
use crate::config::Installs;

const ZIP: &[u8] = b"not really a zip";
const NAME: &str = "gh_2.62.0_macOS_arm64";

/// Serves each `(path, body)` for as long as the test lives; its base URL.
/// `routes` gets the base URL, which the release's asset addresses need.
fn serve(routes: impl FnOnce(&str) -> Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let routes = routes(&base);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0_u8; 2048];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            let path = request.split_whitespace().nth(1).unwrap_or("/");
            let body = routes
                .iter()
                .find(|(route, _)| *route == path)
                .map(|(_, body)| body.clone());
            let head = if body.is_some() {
                "200 OK"
            } else {
                "404 Not Found"
            };
            let body = body.unwrap_or_default();
            let _ = write!(
                stream,
                "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(&body);
        }
    });
    base
}

fn sha(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A release at `base` whose checksums file lists `sum` for the archive.
fn release(base: &str, sum: &str) -> Vec<(&'static str, Vec<u8>)> {
    let json = format!(
        r#"{{"tag_name":"v2.62.0","assets":[
            {{"name":"{NAME}.zip","browser_download_url":"{base}/zip"}},
            {{"name":"gh_2.62.0_checksums.txt","browser_download_url":"{base}/sums"}}]}}"#
    );
    vec![
        ("/release", json.into_bytes()),
        ("/zip", ZIP.to_vec()),
        ("/sums", format!("{sum}  {NAME}.zip\n").into_bytes()),
    ]
}

struct World {
    home: tempfile::TempDir,
    tools: tempfile::TempDir,
    installs: Installs,
}

impl World {
    /// Fake tools: `unzip` makes `gh`; `codesign` reports `team`, or fails
    /// its verification when `verifies` is false.
    fn new(
        base_routes: impl FnOnce(&str) -> Vec<(&'static str, Vec<u8>)>,
        team: &str,
        verifies: bool,
    ) -> Self {
        let home = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let unzip = tools.path().join("unzip");
        script(
            &unzip,
            &format!(
                r#"mkdir -p "$4/{NAME}/bin" && printf '#!/bin/sh\necho gh\n' > "$4/{NAME}/bin/gh""#
            ),
        );
        let codesign = tools.path().join("codesign");
        // Verification passes only when asked for Apple's Developer ID
        // requirement of GitHub's team, as `-R=...`.
        let verify = if verifies {
            format!(
                r#"case "$*" in *"-R=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{GITHUB_TEAM}\""*) exit 0 ;; *) echo 'no requirement' >&2; exit 1 ;; esac"#
            )
        } else {
            "echo bad >&2; exit 1".to_owned()
        };
        script(
            &codesign,
            &format!(
                r#"if [ "$1" = "--verify" ]; then {verify}; fi; echo "TeamIdentifier={team}" >&2"#
            ),
        );
        let mut installs = Installs {
            codesign,
            unzip,
            ..Installs::default()
        };
        let base = serve(base_routes);
        installs.gh_release = format!("{base}/release");
        Self {
            home,
            tools,
            installs,
        }
    }

    fn gh(&self) -> PathBuf {
        self.home.path().join(".local/bin/gh")
    }

    fn run(&self, cancelled: &AtomicBool) -> Result<(), ArchiveError> {
        let _ = &self.tools;
        install(
            &self.installs,
            self.home.path(),
            "arm64",
            &|_| {},
            cancelled,
        )
    }
}

#[test]
fn a_checked_and_signed_release_lands_in_local_bin() {
    let world = World::new(|base| release(base, &sha(ZIP)), GITHUB_TEAM, true);

    world.run(&AtomicBool::new(false)).unwrap();

    assert!(world.gh().is_file());
    assert_eq!(
        std::fs::metadata(world.gh()).unwrap().permissions().mode() & 0o777,
        0o755
    );
}

#[test]
fn the_signature_is_checked_against_apples_developer_id_requirement() {
    // The fake `codesign` fails `--verify` without the `-R=` requirement.
    let world = World::new(|base| release(base, &sha(ZIP)), GITHUB_TEAM, true);
    let requirement = super::developer_id_requirement();
    assert!(requirement.starts_with("anchor apple generic"));
    assert!(requirement.contains(GITHUB_TEAM));

    world.run(&AtomicBool::new(false)).unwrap();
}

#[test]
fn a_wrong_checksum_is_refused_and_nothing_is_placed() {
    let world = World::new(
        |base| release(base, &sha(b"something else")),
        GITHUB_TEAM,
        true,
    );

    let refused = world.run(&AtomicBool::new(false));

    assert!(
        matches!(refused, Err(ArchiveError::Checksum)),
        "{refused:?}"
    );
    assert!(!world.gh().exists());
}

#[test]
fn a_binary_signed_by_another_team_is_refused() {
    let world = World::new(|base| release(base, &sha(ZIP)), "ABCDE12345", true);

    let refused = world.run(&AtomicBool::new(false));

    assert!(
        matches!(refused, Err(ArchiveError::Signature(_))),
        "{refused:?}"
    );
    assert!(!world.gh().exists());
}

#[test]
fn an_unsigned_binary_is_refused() {
    let world = World::new(|base| release(base, &sha(ZIP)), GITHUB_TEAM, false);

    let refused = world.run(&AtomicBool::new(false));

    assert!(
        matches!(refused, Err(ArchiveError::Signature(_))),
        "{refused:?}"
    );
    assert!(!world.gh().exists());
}

#[test]
fn a_release_without_the_archive_says_which_file_is_missing() {
    let world = World::new(
        |_| {
            vec![(
                "/release",
                br#"{"tag_name":"v2.62.0","assets":[]}"#.to_vec(),
            )]
        },
        GITHUB_TEAM,
        true,
    );

    let refused = world.run(&AtomicBool::new(false));

    assert!(
        matches!(refused, Err(ArchiveError::MissingAsset(name)) if Path::new(&name).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("zip")))
    );
}

#[test]
fn a_stop_before_the_binary_is_placed_places_nothing() {
    let world = World::new(|base| release(base, &sha(ZIP)), GITHUB_TEAM, true);

    let stopped = world.run(&AtomicBool::new(true));

    assert!(matches!(stopped, Err(ArchiveError::Stopped)));
    assert!(!world.gh().exists());
}

/// A release whose archive arrives at about 50 KB/s, 200 KB in all; its base
/// URL's `/release` is the release.
fn trickling_release() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let json = format!(
        r#"{{"tag_name":"v2.62.0","assets":[
            {{"name":"{NAME}.zip","browser_download_url":"{base}/zip"}},
            {{"name":"gh_2.62.0_checksums.txt","browser_download_url":"{base}/sums"}}]}}"#
    );
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buffer = [0_u8; 2048];
            let read = stream.read(&mut buffer).unwrap_or(0);
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            if request.split_whitespace().nth(1) == Some("/zip") {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: 204800\r\nConnection: close\r\n\r\n"
                );
                for _ in 0..200 {
                    if stream.write_all(&[0_u8; 1024]).is_err() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
            } else {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
                    json.len()
                );
            }
        }
    });
    base
}

#[test]
fn stop_ends_a_slow_download_within_a_chunk_not_at_its_end() {
    let mut world = World::new(|_| Vec::new(), GITHUB_TEAM, true);
    world.installs.gh_release = format!("{}/release", trickling_release());
    let cancelled = std::sync::Arc::new(AtomicBool::new(false));
    let flag = std::sync::Arc::clone(&cancelled);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let started = std::time::Instant::now();

    let result = world.run(&cancelled);

    assert!(matches!(result, Err(ArchiveError::Stopped)), "{result:?}");
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
    assert!(!world.gh().exists());
}
