//! What the Setup tests share: scripted programs and the config.json that
//! names the Harnesses among them.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers fail the test on a broken fixture"
)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use ensemblr_core::paths::Places;

/// The `app-server)` arm of a fake `codex`: answers each request on its
/// standard input, `model/list` with one model.
pub(crate) const CODEX_APP_SERVER: &str = r#"  app-server)
    while IFS= read -r line; do
      id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
      [ -n "$id" ] || continue
      case "$line" in
        *'"model/list"'*) result='{"data":[{"id":"gpt-test","displayName":"Test"}]}' ;;
        *) result='{}' ;;
      esac
      printf '{"id":%s,"result":%s}\n' "$id" "$result"
    done ;;
"#;

/// A program at `directory/name` running `script`. Returns its path.
pub(crate) fn program(directory: &Path, name: &str, script: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// Writes the config.json of `places` naming `claude`, `codex` and `pi`, in
/// that order, as the Harness programs.
pub(crate) fn name_harness_programs(places: &Places, programs: [&Path; 3]) {
    fs::create_dir_all(&places.config_dir).unwrap();
    let [claude, codex, pi] = programs;
    let config = serde_json::json!({
        "schemaVersion": 1,
        "repositoryDefaults": {
            "claudeExecutablePath": claude,
            "codexExecutablePath": codex,
            "piExecutablePath": pi,
        },
    });
    fs::write(places.config_file(), config.to_string()).unwrap();
}
