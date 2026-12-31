//! The Seatbelt profile, checked against a real file system.

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::{AccessLevel, Harness};

use super::{
    CERTIFICATES, COPY_NAME, COPY_SUFFIX, ancestors, codex_roots, full_profile, keychain, profile,
    quote, regex_escape,
};
use crate::config::{Config, ServerException};
use crate::places::Places;
use crate::reach::Reach;

/// A Claude Code Task's places under `home`, with one Folder.
fn places(home: &Path) -> Places {
    Places {
        home: home.to_owned(),
        harness: Harness::ClaudeCode,
        claude_home: None,
        codex_home: None,
        codex_state: None,
        pi_home: None,
        muse_config: None,
        muse_user_data: None,
        muse_data: None,
        pi_session: None,
        pi_extension: None,
        memory: None,
        skills: None,
        scratch: home.join("data/scratch/me"),
        project: None,
        folders: vec![home.join("Taxes")],
        read_only: Vec::new(),
        mandatory_read_only: Vec::new(),
        private: vec![home.join("data")],
        programs: Vec::new(),
        harness_program: None,
        working_directory: home.join("data/scratch/me"),
        session: None,
        earlier: Vec::new(),
    }
}

fn world() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(root.path()).unwrap().join("home");
    for directory in [".ssh", "Taxes/.git/hooks", "data/scratch/me", ".claude"] {
        fs::create_dir_all(home.join(directory)).unwrap();
    }
    (root, home)
}

/// The line holding `needle`, by its position in the profile.
fn line_of(profile: &str, needle: &str) -> usize {
    profile
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle} in\n{profile}"))
}

#[test]
fn a_profile_denies_everything_first_then_allows_in_path_order() {
    let (_root, home) = world();
    let reach = Reach::new(AccessLevel::HomeAccess, &places(&home), &Config::default()).unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

    assert!(profile.starts_with("(version 1)\n(deny default)\n"));
    let home_text = home.display().to_string();
    let writes_home = line_of(
        &profile,
        &format!("(allow file-read* file-write* (subpath \"{home_text}\"))"),
    );
    let hides_keys = line_of(
        &profile,
        &format!("(deny file-read* file-write* (subpath \"{home_text}/.ssh\"))"),
    );
    assert!(writes_home < hides_keys, "{profile}");
}

#[test]
fn the_sandbox_connects_only_to_its_proxy_and_the_forwarded_ports() {
    let (_root, home) = world();
    let config = Config {
        allow: Vec::new(),
        servers: vec![ServerException {
            name: "mail".to_owned(),
            read: Vec::new(),
            write: Vec::new(),
            hosts: Vec::new(),
            ports: vec![2587],
        }],
    };
    let reach = Reach::new(AccessLevel::Sandboxed, &places(&home), &config).unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();
    let outbound: Vec<&str> = profile
        .lines()
        .filter(|line| line.contains("network-outbound"))
        .collect();

    assert_eq!(
        outbound,
        [
            "(allow network-outbound (remote ip \"localhost:4000\"))",
            "(allow network-outbound (remote ip \"localhost:2587\"))",
        ]
    );
    let binds: Vec<&str> = profile
        .lines()
        .filter(|line| line.contains("network-bind"))
        .collect();
    assert_eq!(
        binds,
        [
            "(allow network-bind (local ip \"localhost:*\"))",
            "(deny network-bind (local ip \"localhost:2587\"))",
        ],
        "a forwarded port stays its app's, the proxy's needs no deny"
    );
    assert!(!profile.contains("unix-socket"));
    assert!(!profile.contains("AF_UNIX"));
    assert!(!profile.contains("trustd"), "an allowlist keeps trustd out");
}

#[test]
fn only_an_open_network_reaches_the_trust_service() {
    let (_root, home) = world();
    let reach = Reach::new(AccessLevel::HomeAccess, &places(&home), &Config::default()).unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

    assert!(profile.contains("com.apple.trustd.agent"));
}

#[test]
fn behind_an_allowlist_codex_trusts_the_systems_certificate_file_it_can_read() {
    let (_root, home) = world();
    let places = Places {
        harness: Harness::Codex,
        ..places(&home)
    };
    let sandboxed = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();
    let open = Reach::new(AccessLevel::HomeAccess, &places, &Config::default()).unwrap();

    let (name, file) = codex_roots(&sandboxed).expect("a certificate file");

    assert_eq!(name, "CODEX_CA_CERTIFICATE");
    assert_eq!(file, CERTIFICATES);
    // Seatbelt decides by the path without links: `/private/etc`.
    assert!(sandboxed.shows(&fs::canonicalize(CERTIFICATES).unwrap()));
    assert_eq!(codex_roots(&open), None, "trustd is reachable there");
}

#[test]
fn a_claude_code_task_behind_an_allowlist_gets_no_codex_certificate_file() {
    let (_root, home) = world();
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        let reach = Reach::new(level, &places(&home), &Config::default()).unwrap();

        assert_eq!(codex_roots(&reach), None, "{level}");
    }
}

#[test]
fn protected_entries_and_every_directory_above_them_stay_in_place() {
    let (_root, home) = world();
    fs::write(home.join("Taxes/.git/config"), "").unwrap();
    let reach = Reach::new(
        AccessLevel::FolderAccess,
        &places(&home),
        &Config::default(),
    )
    .unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

    let git = home.join("Taxes/.git");
    let config = git.join("config").display().to_string();
    let denied = line_of(
        &profile,
        &format!("(deny file-write* (subpath \"{config}\"))"),
    );
    let taxes = home.join("Taxes").display().to_string();
    let writable = line_of(
        &profile,
        &format!("(allow file-read* file-write* (subpath \"{taxes}\"))"),
    );
    assert!(writable < denied, "{profile}");
    for directory in [&git, &home.join("Taxes"), &home] {
        assert!(
            profile.contains(&format!(
                "(deny file-write-unlink file-write-create (literal \"{}\"))",
                directory.display()
            )),
            "{}",
            directory.display()
        );
    }
}

#[test]
fn the_session_gives_its_settings_to_read_and_its_temporary_directory_to_write() {
    let (_root, home) = world();
    let reach = Reach::new(AccessLevel::Sandboxed, &places(&home), &Config::default()).unwrap();
    let session = home.join("data/sandbox/1");

    let profile = profile(&reach, &session, 4000, Path::new("/init")).unwrap();

    let private = line_of(
        &profile,
        &format!(
            "(deny file-read* file-write* (subpath \"{}\"))",
            home.join("data").display()
        ),
    );
    let settings = line_of(
        &profile,
        &format!(
            "(allow file-read* (literal \"{}\"))",
            session.join("settings.json").display()
        ),
    );
    let servers = line_of(
        &profile,
        &format!(
            "(allow file-read* (literal \"{}\"))",
            session.join("mcp.json").display()
        ),
    );
    let temporary = line_of(
        &profile,
        &format!(
            "(allow file-read* file-write* (subpath \"{}\"))",
            session.join("tmp").display()
        ),
    );
    assert!(
        private < settings && private < servers && private < temporary,
        "{profile}"
    );
}

#[test]
fn every_directory_above_is_named_once_root_included() {
    let found = ancestors(&[PathBuf::from("/a/b/c"), PathBuf::from("/a/d")]);

    assert_eq!(
        found.into_iter().collect::<Vec<_>>(),
        ["/", "/a", "/a/b"].map(PathBuf::from)
    );
}

#[test]
fn quotes_and_backslashes_in_a_path_are_escaped() {
    assert_eq!(quote(r#"/a "b"\c"#), r#""/a \"b\"\\c""#);
    assert_eq!(quote("/new\nline"), r#""/new\nline""#);
}

#[test]
fn a_regular_expression_matches_a_path_only_as_written() {
    assert_eq!(
        regex_escape("/Users/a.b/My (Stuff)+"),
        r"/Users/a\.b/My \(Stuff\)\+"
    );
}

#[test]
fn the_login_keychain_is_reached_and_the_rest_of_the_keychains_are_not() {
    let (_root, home) = world();
    fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let reach = Reach::new(AccessLevel::Sandboxed, &places(&home), &Config::default()).unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

    let keychains = home.join("Library/Keychains");
    let hidden = line_of(
        &profile,
        &format!(
            "(deny file-read* file-write* (subpath \"{}\"))",
            keychains.display()
        ),
    );
    let login = line_of(
        &profile,
        &format!(r#"/login\.keychain-db{COPY_SUFFIX}$"))"#),
    );
    assert!(hidden < login, "{profile}");
    assert!(
        profile
            .lines()
            .nth(login)
            .unwrap()
            .starts_with("(allow file-read* file-write* (regex #\"^"),
        "{profile}"
    );
    assert!(profile.contains(COPY_NAME), "{profile}");
}

#[test]
fn a_muse_tasks_keychain_rules_hold_for_muse_alone() {
    let (_root, home) = world();
    let muse = home.join("muse-1.5.5");
    let link = home.join("muse");
    fs::write(&muse, "").unwrap();
    std::os::unix::fs::symlink(&muse, &link).unwrap();
    let profile_of = |program: Option<PathBuf>| {
        let places = Places {
            harness: Harness::Muse,
            harness_program: program,
            ..places(&home)
        };
        let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();
        profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap()
    };

    let found = profile_of(Some(link));
    let opens = format!(
        "(with-filter (process-path \"{}\")\n{})\n",
        muse.display(),
        keychain(&home)
    );
    assert!(found.contains(&opens), "{found}");
    assert_eq!(found.matches(COPY_NAME).count(), 1, "{found}");
    assert!(
        found.contains(&format!(
            "(deny file-write* (literal \"{}\"))",
            muse.display()
        )),
        "{found}"
    );
    for missing in [None, Some(home.join("gone"))] {
        let closed = profile_of(missing);
        assert!(!closed.contains(COPY_NAME), "{closed}");
    }
}

#[test]
fn a_muse_task_lists_the_folders_above_where_it_works() {
    let (_root, home) = world();
    let places = Places {
        harness: Harness::Muse,
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

    assert!(
        profile.contains(&format!(
            "(allow file-read* (literal \"{}\"))",
            home.display()
        )),
        "{profile}"
    );
}

#[test]
fn a_muse_task_alone_can_look_up_the_link_its_file_tools_need() {
    let (_root, home) = world();
    let link = "(allow file-read-metadata (literal \"/var\"))";
    for harness in Harness::ALL {
        let places = Places {
            harness,
            ..places(&home)
        };
        let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();

        let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

        assert_eq!(
            profile.contains(link),
            harness == Harness::Muse,
            "{harness}: {profile}"
        );
    }
}

#[test]
fn a_muse_tasks_full_access_profile_takes_the_other_tasks_data_folders() {
    let (_root, home) = world();
    let own = home.join("data/muse/me");
    let folder = home.join("read-only");
    fs::create_dir_all(&own).unwrap();
    fs::create_dir_all(&folder).unwrap();
    let places = Places {
        harness: Harness::Muse,
        muse_data: Some(own.clone()),
        folders: vec![folder.clone()],
        read_only: vec![folder],
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();

    let profile = full_profile(&reach).unwrap();

    let around = home.join("data/muse");
    let denied = format!(
        "(deny file-read* file-write* (subpath \"{}\"))",
        around.display()
    );
    let allowed = format!(
        "(allow file-read* file-write* (subpath \"{}\"))",
        own.display()
    );
    assert!(
        profile.find(&denied).unwrap() < profile.find(&allowed).unwrap(),
        "{profile}"
    );
}

#[test]
fn a_codex_or_pi_task_gets_no_rule_that_opens_the_login_keychain() {
    let (_root, home) = world();
    fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    for harness in [Harness::Codex, Harness::Pi] {
        for level in [
            AccessLevel::Sandboxed,
            AccessLevel::FolderAccess,
            AccessLevel::HomeAccess,
        ] {
            let places = Places {
                harness,
                ..places(&home)
            };
            let reach = Reach::new(level, &places, &Config::default()).unwrap();

            let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

            assert!(!profile.contains("keychain-db"), "{harness:?} {level}");
            assert!(!profile.contains(COPY_NAME), "{harness:?} {level}");
            assert!(profile.contains("com.apple.SecurityServer"), "{harness:?}");
        }
    }
}

/// The places of [`places`] with `Taxes` read-only.
fn read_only_places(home: &Path) -> Places {
    Places {
        read_only: vec![home.join("Taxes")],
        ..places(home)
    }
}

/// Whether `profile` keeps `directory` from being removed or made again.
fn pins(profile: &str, directory: &Path) -> bool {
    profile.contains(&format!(
        "(deny file-write-unlink file-write-create (literal \"{}\"))",
        directory.display()
    ))
}

#[test]
fn a_read_only_folder_in_the_writable_home_directory_is_denied_writes_and_kept_in_place() {
    let (_root, home) = world();
    let reach = Reach::new(
        AccessLevel::HomeAccess,
        &read_only_places(&home),
        &Config::default(),
    )
    .unwrap();

    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();

    let home_text = home.display().to_string();
    let taxes = home.join("Taxes").display().to_string();
    let writes_home = line_of(
        &profile,
        &format!("(allow file-read* file-write* (subpath \"{home_text}\"))"),
    );
    let reads_taxes = line_of(
        &profile,
        &format!("(allow file-read* (subpath \"{taxes}\"))"),
    );
    let denied = line_of(
        &profile,
        &format!("(deny file-write* (subpath \"{taxes}\"))"),
    );
    assert!(
        writes_home < reads_taxes && reads_taxes < denied,
        "{profile}"
    );
    // Nothing under it is writable, its configuration included.
    assert!(
        !profile.contains(&format!("file-write* (subpath \"{taxes}/")),
        "{profile}"
    );
    for directory in home.ancestors() {
        assert!(pins(&profile, directory), "{}", directory.display());
    }
}

#[test]
fn full_access_allows_everything_but_writing_a_read_only_folder() {
    let (_root, home) = world();
    let reach = Reach::new(
        AccessLevel::FullAccess,
        &read_only_places(&home),
        &Config::default(),
    )
    .unwrap();

    let profile = full_profile(&reach).unwrap();

    assert!(profile.starts_with("(version 1)\n(allow default)\n"));
    assert!(!profile.contains("(deny default)"));
    assert!(!profile.contains("network"), "{profile}");
    let taxes = home.join("Taxes");
    let denied = format!("(deny file-write* (subpath \"{}\"))", taxes.display());
    assert!(profile.contains(&denied), "{profile}");
    for directory in home.ancestors() {
        assert!(pins(&profile, directory), "{}", directory.display());
    }
    assert!(!pins(&profile, &taxes), "the Folder itself is denied whole");
}

#[test]
fn full_access_keeps_the_harnesss_state_and_the_writable_places_in_a_read_only_home() {
    let (_root, home) = world();
    fs::write(home.join(".claude.json"), "{}").unwrap();
    let places = Places {
        folders: vec![home.clone(), home.join("Taxes")],
        read_only: vec![home.clone()],
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();

    let profile = full_profile(&reach).unwrap();

    let rule = |action: &str, relative: &str| {
        let path = if relative.is_empty() {
            home.clone()
        } else {
            home.join(relative)
        };
        line_of(
            &profile,
            &format!("({action} file-write* (subpath \"{}\"))", path.display()),
        )
    };
    let denied = rule("deny", "");
    for writable in [".claude", ".claude.json", "Taxes", "data/scratch/me"] {
        assert!(denied < rule("allow", writable), "{writable}: {profile}");
        // And kept in place: moving it out would change the home directory.
        let pinned = format!(
            "(deny file-write-unlink file-write-create (literal \"{}\"))",
            home.join(writable).display()
        );
        assert!(
            rule("allow", writable) < line_of(&profile, &pinned),
            "{writable}"
        );
    }
    assert!(!profile.contains(&format!("(subpath \"{}\"))", home.join(".ssh").display())));
}

#[test]
fn a_read_only_folder_inside_a_writable_one_inside_a_read_only_one_stays_read_only() {
    let (_root, home) = world();
    fs::create_dir_all(home.join("Taxes/out/ref")).unwrap();
    let places = Places {
        folders: vec![
            home.join("Taxes"),
            home.join("Taxes/out"),
            home.join("Taxes/out/ref"),
        ],
        read_only: vec![home.join("Taxes"), home.join("Taxes/out/ref")],
        ..places(&home)
    };
    let reach = Reach::new(AccessLevel::FullAccess, &places, &Config::default()).unwrap();

    let profile = full_profile(&reach).unwrap();

    let rule = |action: &str, relative: &str| {
        let path = home.join(relative).display().to_string();
        line_of(
            &profile,
            &format!("({action} file-write* (subpath \"{path}\"))"),
        )
    };
    assert!(rule("deny", "Taxes") < rule("allow", "Taxes/out"));
    assert!(rule("allow", "Taxes/out") < rule("deny", "Taxes/out/ref"));
    assert!(pins(&profile, &home.join("Taxes/out")), "{profile}");
}

#[test]
fn a_path_that_isnt_unicode_is_left_out_of_an_allow_and_fails_a_deny() {
    use std::os::unix::ffi::OsStrExt as _;

    let path = Path::new(std::ffi::OsStr::from_bytes(b"/home/ada/\xff"));
    let mut profile = String::new();

    super::allow(&mut profile, "file-read*", "subpath", path);
    let denied = super::deny(&mut profile, "file-write*", "subpath", path);

    assert_eq!(profile, "");
    assert!(
        matches!(denied, Err(crate::sandbox::SandboxError::Unnamed { path: unnamed }) if unnamed == path)
    );
}

#[test]
fn a_writable_transcript_entry_inside_fresh_state_is_pinned() {
    let (_root, home) = world();
    let places = places(&home);
    let transcript = places.transcripts();
    fs::create_dir_all(&transcript).unwrap();
    let reach = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();
    let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init")).unwrap();
    assert!(pins(&profile, &transcript), "{profile}");
}
