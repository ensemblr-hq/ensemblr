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

/// A `muse` at `bin/muse` that says `version` and, over `muse serve`,
/// answers the handshake with required capabilities, the account as `signed_in`
/// says and one model.
/// Returns its path.
pub(crate) fn fake_muse(bin: &Path, version: &str, signed_in: bool) -> PathBuf {
    let account = if signed_in { "loggedIn" } else { "loggedOut" };
    let script = [
        format!("case \"$1\" in\n  --version) echo 'Muse Code {version} ({version}-test)' ;;\n"),
        "  serve)\n    while IFS= read -r line; do\n".to_owned(),
        r#"      id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
      [ -n "$id" ] || continue
      case "$line" in
        *'"initialize"'*) result='{"serverInfo":{"name":"muse","version":"VERSION"},"grantedCapabilities":["sessionMcp","userShell"]}' ;;
        *'"hook/declare"'*) result='{}' ;;
        *'"account/read"'*) result='{"state":"ACCOUNT","credentialRequired":true}' ;;
        *'"model/list"'*) result='{"providerId":"meta","models":[{"modelId":"muse-ember-1.0","displayLabel":"Muse Ember","contextLimit":100000,"isDefault":true}]}' ;;
        *) printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32601,"message":"Unsupported fake Muse request"}}\n' "$id"; continue ;;
      esac
      printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$result"
    done ;;
esac"#
            .replace("VERSION", version)
            .replace("ACCOUNT", account),
    ]
    .concat();
    program(bin, "muse", &script)
}

/// The scripted `muse` both daemons' tests share.
const SCRIPTED_MUSE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-fake-harness/scripts/fake-muse"
);

/// The shared scripted `muse` at `bin/muse`, keeping its records and switches
/// in the directory `state`. Returns its path.
pub(crate) fn scripted_muse(bin: &Path, state: &Path) -> PathBuf {
    fs::create_dir_all(state).unwrap();
    let script = format!(
        "FAKE_MUSE_DIR='{}'; export FAKE_MUSE_DIR\nexec /bin/sh '{SCRIPTED_MUSE}' \"$@\"",
        state.display()
    );
    program(bin, "muse", &script)
}

/// The scripted `pi` both daemons' tests share.
const SCRIPTED_PI: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-fake-harness/scripts/fake-pi"
);

/// The shared scripted `pi` at `bin/pi`, which keeps its sign-ins in the
/// directory `home` and its records and switches in the directory `state`.
/// Returns its path.
pub(crate) fn scripted_pi(bin: &Path, home: &Path, state: &Path) -> PathBuf {
    fs::create_dir_all(state).unwrap();
    let (home, state) = (home.display(), state.display());
    let script = format!(
        "export FAKE_PI_HOME='{home}' FAKE_PI_ARGS='{state}/args' FAKE_PI_STDIN='{state}/stdin' \
         FAKE_PI_NO_MODELS='{state}/no-models' FAKE_PI_BROKEN='{state}/broken' \
         FAKE_PI_HOLD='{state}/hold'\nexec /bin/sh '{SCRIPTED_PI}' \"$@\""
    );
    program(bin, "pi", &script)
}

/// A program at `directory/name` running `script`. Returns its path.
pub(crate) fn program(directory: &Path, name: &str, script: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let path = directory.join(name);
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// Writes the config.json of `places` naming `claude`, `codex` and `pi`, in
/// that order, as the Harness programs, and as `muse` the file of that name
/// beside `claude`, whether or not it is there: a test daemon must never find
/// the developer's own.
pub(crate) fn name_harness_programs(places: &Places, programs: [&Path; 3]) {
    fs::create_dir_all(&places.config_dir).unwrap();
    let [claude, codex, pi] = programs;
    let config = serde_json::json!({
        "schemaVersion": 1,
        "repositoryDefaults": {
            "claudeExecutablePath": claude,
            "codexExecutablePath": codex,
            "piExecutablePath": pi,
            "museExecutablePath": claude.with_file_name("muse"),
        },
    });
    fs::write(places.config_file(), config.to_string()).unwrap();
}
