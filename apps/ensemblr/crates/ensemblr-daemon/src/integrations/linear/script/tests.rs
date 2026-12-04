use std::fs;
use std::os::unix::fs::symlink;

use ensemblr_protocol::{Failure, IntegrationsFailure, LinearScriptKind};

use super::{read, write};

/// Chooses the CLI next to the daemon in new and old Mac bundles.
#[cfg(target_os = "macos")]
#[test]
fn bundled_cli_uses_its_distinct_executable_name_when_present() {
    let root = tempfile::tempdir().unwrap();
    let macos = root.path().join("Ensemblr.app/Contents/MacOS");
    fs::create_dir_all(&macos).unwrap();
    let daemon = macos.join("ensemblr-daemon");
    assert_eq!(super::sibling_cli(&daemon), macos.join("ensemblr"));
    let cli = macos.join("ensemblr-cli");
    fs::write(&cli, "").unwrap();
    assert_eq!(super::sibling_cli(&daemon), cli);
    let old = macos.join("ensemblr");
    let saved = serde_json::json!({ "path": old, "args": ["linear", "open"] });
    assert_eq!(
        super::classify(
            Some(&saved),
            &(cli, super::CLI_ARGS.iter().map(Into::into).collect())
        ),
        LinearScriptKind::OtherEnsemblr { path: old }
    );
    fs::write(root.path().join("ensemblr-cli"), "").unwrap();
    assert_eq!(
        super::sibling_cli(&root.path().join("ensemblr-daemon")),
        root.path().join("ensemblr")
    );
}

#[test]
/// Writes the command on a fresh home and reads it back.
fn creates_the_linear_file() {
    let home = tempfile::tempdir().unwrap();
    let before = read(home.path()).unwrap();
    assert_eq!(before.kind, LinearScriptKind::Missing);
    assert_eq!(before.path, home.path().join(".linear/coding-tools.json"));

    let after = write(home.path(), false).unwrap();
    assert_eq!(after.kind, LinearScriptKind::Ensemblr);
    assert_eq!(read(home.path()).unwrap(), after);
    assert!(!after.path.with_extension("json.bak").exists());
    let json: serde_json::Value = serde_json::from_slice(&fs::read(after.path).unwrap()).unwrap();
    let daemon = std::env::current_exe().unwrap();
    let executable = daemon.with_file_name("ensemblr");
    assert_eq!(json["openIssue"]["path"], executable.to_str().unwrap());
    assert_eq!(
        json["openIssue"]["args"],
        serde_json::json!(["linear", "open"])
    );
    assert_eq!(
        json["openIssue"]["env"],
        serde_json::json!(["LINEAR_ISSUE_IDENTIFIER", "LINEAR_WORK_DIR"])
    );
}

#[test]
/// Keeps an exact backup and leaves unrelated object keys in their original order.
fn replaces_the_command_in_place() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    fs::create_dir(path.parent().unwrap()).unwrap();
    let original = br#"{"z":{"second":2,"first":1},"openIssue":{"path":"/bin/custom","extra":42,"args":[],"env":[]},"a":true}"#;
    fs::write(&path, original).unwrap();

    assert_eq!(
        read(home.path()).unwrap().kind,
        LinearScriptKind::Other {
            path: "/bin/custom".into()
        }
    );
    assert!(matches!(
        write(home.path(), false),
        Err(Failure::Integrations(IntegrationsFailure::LinearScriptOtherCommand { path }))
            if path == std::path::Path::new("/bin/custom")
    ));
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!path.with_extension("json.bak").exists());
    write(home.path(), true).unwrap();

    assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), original);
    let json: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(
        json.as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["z", "openIssue", "a"]
    );
    assert_eq!(
        json["openIssue"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["path", "extra", "args", "env"]
    );
    assert_eq!(json["openIssue"]["extra"], 42);
    assert_eq!(
        json["z"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["second", "first"]
    );
}

#[test]
/// Updates the destination of a relative symlink and backs up the exact original bytes.
fn updates_a_symlinked_configuration() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    let target = home.path().join("managed.json");
    let link = "../managed.json";
    let original = b"{ \"openIssue\": { \"path\": \"/bin/custom\" } }\n";
    fs::create_dir(path.parent().unwrap()).unwrap();
    fs::write(&target, original).unwrap();
    symlink(link, &path).unwrap();

    let after = write(home.path(), true).unwrap();

    assert_eq!(fs::read_link(&path).unwrap(), std::path::Path::new(link));
    assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), original);
    assert_eq!(fs::read(&path).unwrap(), fs::read(&target).unwrap());
    assert!(!target.with_extension("json.bak").exists());
    assert_eq!(after.kind, LinearScriptKind::Ensemblr);
    assert_eq!(read(home.path()).unwrap(), after);
}

#[test]
/// Refuses a dangling symlink before changing the link, target, or backup.
fn refuses_a_dangling_configuration_symlink() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    let target = home.path().join("missing.json");
    let backup = path.with_extension("json.bak");
    fs::create_dir(path.parent().unwrap()).unwrap();
    symlink(&target, &path).unwrap();
    fs::write(&backup, "prior backup").unwrap();

    assert_eq!(
        read(home.path()).unwrap().kind,
        LinearScriptKind::Unreadable
    );
    assert!(matches!(
        write(home.path(), false),
        Err(Failure::Integrations(IntegrationsFailure::LinearScriptUnreadable {
            path: refused
        })) if refused == path
    ));
    assert_eq!(fs::read_link(&path).unwrap(), target);
    assert!(!target.exists());
    assert_eq!(fs::read_to_string(backup).unwrap(), "prior backup");
}

#[test]
/// Identifies native, mounted and extracted invocation forms from their argument prefixes.
fn recognizes_another_install() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    fs::create_dir(path.parent().unwrap()).unwrap();

    for (program, args, expected) in [
        (
            "/old/ensemblr",
            &["linear", "open", "--extra"][..],
            "/old/ensemblr",
        ),
        (
            "/old/ensemblr",
            &["cli", "linear", "open"][..],
            "/old/ensemblr",
        ),
        (
            "/old/ensemblr",
            &["--appimage-extract-and-run", "cli", "linear", "open"][..],
            "/old/ensemblr",
        ),
        (
            "/usr/bin/env",
            &[
                "APPIMAGE_EXTRACT_AND_RUN=1",
                "NO_CLEANUP=1",
                "/old/Ensemblr App.AppImage",
                "cli",
                "linear",
                "open",
            ][..],
            "/old/Ensemblr App.AppImage",
        ),
    ] {
        let json = serde_json::json!({"openIssue":{"path":program,"args":args}});
        fs::write(&path, json.to_string()).unwrap();
        assert_eq!(
            read(home.path()).unwrap().kind,
            LinearScriptKind::OtherEnsemblr {
                path: expected.into()
            }
        );
    }
}

#[test]
/// Leaves both files alone when the configuration cannot be read.
fn refuses_unreadable_configuration() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    let backup = path.with_extension("json.bak");
    fs::create_dir(path.parent().unwrap()).unwrap();
    fs::write(&backup, "prior backup").unwrap();

    for original in ["{", "[]", r#"{"openIssue":null}"#, r#"{"openIssue":{}}"#] {
        fs::write(&path, original).unwrap();
        assert_eq!(
            read(home.path()).unwrap().kind,
            LinearScriptKind::Unreadable
        );
        assert!(matches!(
            write(home.path(), false),
            Err(Failure::Integrations(IntegrationsFailure::LinearScriptUnreadable {
                path: refused
            })) if refused == path
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(fs::read_to_string(&backup).unwrap(), "prior backup");
    }
}

#[test]
/// Leaves the original in place when the backup cannot be published.
fn refuses_to_replace_without_a_backup() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    fs::create_dir_all(path.with_extension("json.bak")).unwrap();
    let original = br#"{"openIssue":{"path":"/bin/custom"}}"#;
    fs::write(&path, original).unwrap();

    assert!(write(home.path(), true).is_err());
    assert_eq!(fs::read(path).unwrap(), original);
}

/// Checks that two unchanged setups and an update keep the original backup.
#[test]
fn the_original_backup_survives_repeated_setup_and_update() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    let backup = path.with_extension("json.bak");
    fs::create_dir(path.parent().unwrap()).unwrap();
    let original = br#"{"openIssue":{"path":"/bin/custom"}}"#;
    fs::write(&path, original).unwrap();

    let installed = write(home.path(), true).unwrap();
    let mut bytes = fs::read(&path).unwrap();
    bytes.push(b' ');
    fs::write(&path, &bytes).unwrap();
    for _ in 0..2 {
        assert_eq!(write(home.path(), false).unwrap(), installed);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::read(&backup).unwrap(), original);
    }

    fs::write(
        &path,
        br#"{"openIssue":{"path":"/old/ensemblr","args":["linear","open"]}}"#,
    )
    .unwrap();
    assert_eq!(write(home.path(), false).unwrap(), installed);
    assert_eq!(read(home.path()).unwrap(), installed);
    assert_eq!(fs::read(&backup).unwrap(), original);
}

/// Checks mounted and extracted commands and the update state of a legacy entry.
#[test]
fn appimage_script_args_follow_the_daemons_launch_mode() {
    let home = tempfile::tempdir().unwrap();
    let image = home.path().join("Ensemblr.AppImage");
    let image_path = image.to_str().unwrap();
    let legacy = serde_json::json!({
        "path": image_path,
        "args": ["--appimage-extract-and-run", "cli", "linear", "open"]
    });
    for (name, expected_program, expected_args) in [
        (
            ".mount_Ensemblr",
            image_path,
            &["cli", "linear", "open"][..],
        ),
        (
            "appimage_extracted_fixture",
            "/usr/bin/env",
            &[
                "APPIMAGE_EXTRACT_AND_RUN=1",
                "NO_CLEANUP=1",
                image_path,
                "cli",
                "linear",
                "open",
            ][..],
        ),
    ] {
        let appdir = home.path().join(name);
        let daemon = appdir.join("ensemblr-daemon");
        fs::create_dir(&appdir).unwrap();
        fs::write(&daemon, []).unwrap();
        let command = super::appimage_command(
            &daemon,
            Some(image.clone().into_os_string()),
            Some(appdir.as_os_str()),
        )
        .unwrap();
        let mut document = serde_json::Map::new();
        super::update_entry(&mut document, &command, &daemon).unwrap();
        assert_eq!(document["openIssue"]["path"], expected_program);
        assert_eq!(
            document["openIssue"]["args"],
            serde_json::json!(expected_args)
        );
        assert_eq!(
            super::classify(document.get("openIssue"), &command),
            LinearScriptKind::Ensemblr
        );
        assert_eq!(
            super::classify(Some(&legacy), &command),
            LinearScriptKind::OtherEnsemblr {
                path: image.clone()
            }
        );
    }
}

/// Refuses to update an Ensemblr command when the config points to its backup.
#[test]
fn does_not_overwrite_a_backup_used_as_the_configuration_target() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    let backup = path.with_extension("json.bak");
    fs::create_dir(path.parent().unwrap()).unwrap();
    let original = br#"{"openIssue":{"path":"/old/ensemblr","args":["linear","open"]}}"#;
    fs::write(&backup, original).unwrap();
    symlink(&backup, &path).unwrap();

    assert!(write(home.path(), false).is_err());
    assert_eq!(fs::read(&backup).unwrap(), original);
    assert_eq!(fs::read_link(path).unwrap(), backup);
}
