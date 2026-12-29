//! Programs installed with Homebrew, which need parts of its prefix
//! (ADR 0311).

use std::fs;
use std::os::unix::fs::symlink;

use ensemblr_base::AccessLevel;

use super::{Fixture, Reach, Show};
use crate::config::Config;
use crate::places::Places;

/// The levels below Full access.
const LEVELS: [AccessLevel; 3] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
];

/// What a made-up prefix holds, under its own directory.
const FILES: [&str; 11] = [
    "bin/brew",
    "Cellar/tool/1.0/bin/tool",
    "Caskroom/app/1/x",
    "lib/data",
    "include/tool.h",
    "share/tool/x",
    "etc/ca-certificates/cert.pem",
    "etc/openssl@3/private/key.pem",
    "etc/service.conf",
    "var/db/rows",
    "Library/Homebrew/brew.sh",
];

/// A home with a made-up prefix at `prefix` under it, and a link from
/// `opt/tool` to its keg.
fn fixture(prefix: &str) -> Fixture {
    let mut files: Vec<String> = FILES
        .iter()
        .map(|file| format!("{prefix}/{file}"))
        .collect();
    for file in ["etc/openssl@3/cert.pem", "etc/openssl@3/openssl.cnf"] {
        files.push(format!("{prefix}/{file}"));
    }
    files.push("Documents/x".to_owned());
    let home = Fixture::new(&files.iter().map(String::as_str).collect::<Vec<_>>());
    let prefix = home.home.join(prefix);
    fs::create_dir_all(prefix.join("opt")).unwrap();
    symlink("../Cellar/tool/1.0", prefix.join("opt/tool")).unwrap();
    home
}

/// What a Task at `level` reaches when the user's programs are in
/// `programs`, each relative to the home, with `folders`.
fn reach(home: &Fixture, level: AccessLevel, programs: &[&str], folders: &[&str]) -> Reach {
    let places = Places {
        programs: programs.iter().map(|path| home.home.join(path)).collect(),
        ..home.places(
            None,
            folders.iter().map(|path| home.home.join(path)).collect(),
        )
    };
    Reach::new(level, &places, &Config::default()).unwrap()
}

#[test]
fn a_prefix_is_found_from_its_bin_and_from_a_keg_on_the_path() {
    let home = fixture("tools/brew");
    for program in ["tools/brew/bin", "tools/brew/opt/tool/bin"] {
        for level in LEVELS {
            let reach = reach(&home, level, &[program], &[]);
            for path in [
                "Cellar",
                "Caskroom",
                "lib",
                "include",
                "share",
                "opt",
                "etc/ca-certificates",
                "etc/openssl@3/cert.pem",
                "etc/openssl@3/openssl.cnf",
            ] {
                let path = format!("tools/brew/{path}");
                assert_eq!(
                    home.shown(&reach, &path),
                    Show::Read,
                    "{level} {program}: {path}"
                );
                assert!(!reach.editable.get(&home.home.join(&path)), "{path}");
            }
        }
    }
}

#[test]
fn service_data_and_configuration_stay_out() {
    let home = fixture("tools/brew");
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        let reach = reach(&home, level, &["tools/brew/bin"], &[]);
        for path in [
            "var/db/rows",
            "etc/service.conf",
            "etc/openssl@3/private/key.pem",
            "Library/Homebrew/brew.sh",
        ] {
            let path = format!("tools/brew/{path}");
            assert_eq!(home.shown(&reach, &path), Show::Omit, "{level}: {path}");
        }
    }
}

#[test]
fn a_cellar_without_brew_shows_nothing_more() {
    let home = fixture("tools/brew");
    fs::remove_file(home.home.join("tools/brew/bin/brew")).unwrap();
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        let reach = reach(&home, level, &["tools/brew/bin"], &[]);

        assert_eq!(home.shown(&reach, "tools/brew/lib/data"), Show::Omit);
        assert_eq!(home.shown(&reach, "tools/brew/Cellar"), Show::Omit);
    }
}

#[test]
fn a_link_out_of_the_prefix_opens_nothing() {
    let home = fixture("tools/brew");
    let share = home.home.join("tools/brew/share");
    fs::remove_dir_all(&share).unwrap();
    symlink(home.home.join("Documents"), &share).unwrap();
    for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
        for folders in [&[][..], &["tools"]] {
            let reach = reach(&home, level, &["tools/brew/bin"], folders);

            assert_eq!(home.shown(&reach, "Documents/x"), Show::Omit, "{level}");
        }
    }
}

#[test]
fn a_writable_prefix_keeps_what_the_users_brew_runs_read_only() {
    let home = fixture("tools/brew");
    let cases = [
        (AccessLevel::HomeAccess, &[][..]),
        (AccessLevel::FolderAccess, &["tools"][..]),
        (AccessLevel::FolderAccess, &["tools/brew"][..]),
    ];
    for (level, folders) in cases {
        let reach = reach(&home, level, &["tools/brew/bin"], folders);
        for path in [
            "bin/brew",
            "Cellar/tool/1.0/bin/tool",
            "lib/data",
            "etc/service.conf",
            "etc/homebrew/brew.env",
            "Library/Homebrew/brew.sh",
            "Homebrew",
            ".git/hooks/x",
        ] {
            let path = format!("tools/brew/{path}");
            assert_ne!(
                home.shown(&reach, &path),
                Show::Write,
                "{level} {folders:?}: {path}"
            );
            assert!(!reach.editable.get(&home.home.join(&path)), "{path}");
        }
        assert_eq!(home.shown(&reach, "tools/brew/var/db/rows"), Show::Write);
    }
}

#[test]
fn a_folder_attached_inside_the_prefix_stays_writable() {
    let home = fixture("tools/brew");

    let reach = reach(
        &home,
        AccessLevel::FolderAccess,
        &["tools/brew/bin"],
        &["tools/brew/Cellar"],
    );

    assert_eq!(home.shown(&reach, "tools/brew/Cellar/tool"), Show::Write);
}

/// Replaces the made-up prefix's `share` with a link to `target`, under the
/// home, holding one file.
fn link_share(home: &Fixture, target: &str) {
    let target = home.home.join(target);
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("x"), "").unwrap();
    let share = home.home.join("tools/brew/share");
    fs::remove_dir_all(&share).unwrap();
    symlink(target, share).unwrap();
}

#[test]
fn a_link_in_a_writable_prefix_stays_while_what_it_hides_stays_hidden() {
    let cases = [
        (AccessLevel::HomeAccess, &[][..], ".ssh"),
        (
            AccessLevel::FolderAccess,
            &["tools", ".local"][..],
            ".local/share/keyrings",
        ),
    ];
    for (level, folders, target) in cases {
        let home = fixture("tools/brew");
        link_share(&home, target);

        let reach = reach(&home, level, &["tools/brew/bin"], folders);

        assert_eq!(
            home.shown(&reach, "tools/brew/share"),
            Show::Read,
            "{level}"
        );
        let secret = format!("{target}/x");
        assert_eq!(home.shown(&reach, &secret), Show::Omit, "{level}");
    }
}

#[test]
fn a_link_into_another_writable_folder_leads_to_a_read_only_target() {
    let home = fixture("tools/brew");
    link_share(&home, "elsewhere/share");

    let reach = reach(
        &home,
        AccessLevel::FolderAccess,
        &["tools/brew/bin"],
        &["tools/brew", "elsewhere"],
    );

    assert_eq!(home.shown(&reach, "tools/brew/share"), Show::Read);
    assert_eq!(home.shown(&reach, "elsewhere/share/x"), Show::Read);
    let target = home.home.join("elsewhere/share/x");
    assert!(!reach.editable.get(&target));
    assert_eq!(home.shown(&reach, "elsewhere/other"), Show::Write);
}
