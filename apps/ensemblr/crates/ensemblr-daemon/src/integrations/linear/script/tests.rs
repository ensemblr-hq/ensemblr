use std::fs;
use std::os::unix::fs::symlink;

use ensemblr_protocol::{Failure, IntegrationsFailure, LinearScriptKind};

use super::{read, write};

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
    let args: &[&str] = &["linear", "open"];
    #[cfg(target_os = "linux")]
    let (executable, args) = ensemblr_core::appimage::launcher(
        Some(&daemon),
        ensemblr_update::daemon::appimage_path().map(std::path::PathBuf::into_os_string),
        std::env::var_os("APPDIR"),
    )
    .map_or((executable, args), |path| {
        (path, &["cli", "linear", "open"])
    });
    assert_eq!(json["openIssue"]["path"], executable.to_str().unwrap());
    assert_eq!(json["openIssue"]["args"], serde_json::json!(args));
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
/// Identifies both invocation forms from their argument prefixes.
fn recognizes_another_install() {
    let home = tempfile::tempdir().unwrap();
    let path = read(home.path()).unwrap().path;
    fs::create_dir(path.parent().unwrap()).unwrap();

    for args in [
        &["linear", "open", "--extra"][..],
        &["cli", "linear", "open"][..],
    ] {
        let json = serde_json::json!({"openIssue":{"path":"/old/ensemblr","args":args}});
        fs::write(&path, json.to_string()).unwrap();
        assert_eq!(
            read(home.path()).unwrap().kind,
            LinearScriptKind::OtherEnsemblr {
                path: "/old/ensemblr".into()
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
