//! The diagnostics bundle and compacting the store (phase 15 §1.11, §2.4,
//! Builder B). The bundle is built here in each code's English fallback
//! (ADR 0115): the app's facts, the daemon's, the places with home as `~`,
//! the config's state with which keys are set and from where, never their
//! values, the setup checks with their trimmed output, the Harnesses,
//! counts by state with no names, the watcher, and the last 200 lines of
//! `daemon.log`. Then it is redacted (phase 14's secrets, live control
//! tokens, `$HOME`, the user's name, account ids), saved under
//! `<data>/diagnostics/`, and returned.
//!
//! Codes are written as their wire tags (`gh_signed_out`), the one form
//! every code has; a value never is.

mod redact;

pub(crate) use redact::Redaction;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::Path;
use std::sync::Arc;

use ensemblr_core::config::spec::SettingId;
use ensemblr_core::config::{self, Unparseable};
use ensemblr_core::{HarnessId, Lifecycle};
use ensemblr_protocol::settings::{AppFacts, SettingsResponse};
use ensemblr_protocol::{Failure, PROTOCOL_VERSION, Request, Response};
use serde::Serialize;
use serde_json::Value;

use crate::shared::Shared;
use crate::store::StoreError;
use crate::{files, sessions, setup};

/// How much of `daemon.log` the bundle carries.
const LOG_LINES: usize = 200;

/// How far from its end `daemon.log` is read for its last lines.
const LOG_TAIL_BYTES: u64 = 256 * 1024;

/// The folder under the data directory bundles are saved in.
const FOLDER: &str = "diagnostics";

/// Builds, redacts and saves the bundle → `Bundle`.
///
/// # Errors
///
/// `write_failed`.
pub(crate) async fn bundle(shared: &Arc<Shared>, app: AppFacts) -> Result<Response, Failure> {
    let models = match Box::pin(sessions::handle(shared, Request::ListModels)).await {
        Ok(Response::Models { catalogue }) => catalogue
            .groups
            .iter()
            .flat_map(|group| &group.models)
            .fold(BTreeMap::new(), |mut counts, model| {
                *counts.entry(model.harness).or_insert(0_usize) += 1;
                counts
            }),
        _ => BTreeMap::new(),
    };
    let shared = Arc::clone(shared);
    tokio::task::spawn_blocking(move || write(&shared, &app, &models))
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "building the diagnostics bundle failed");
            Err(Failure::Internal)
        })
}

/// How many models each Harness offers.
type Models = BTreeMap<HarnessId, usize>;

/// The bundle, redacted, saved.
fn write(shared: &Shared, app: &AppFacts, models: &Models) -> Result<Response, Failure> {
    let now = chrono::Utc::now();
    let text = Redaction::of(shared).apply(&text(shared, app, models, &now.to_rfc3339()));
    let folder = shared.config.places.data_dir.join(FOLDER);
    let saved = folder.join(format!(
        "ensemblr-diagnostics-{}.txt",
        now.format("%Y%m%dT%H%M%SZ")
    ));
    std::fs::create_dir_all(&folder)
        .and_then(|()| files::write_atomic(&saved, text.as_bytes()))
        .map_err(|error| {
            tracing::warn!(%error, path = %saved.display(), "couldn't save the diagnostics bundle");
            Failure::Settings(ensemblr_protocol::settings::SettingsFailure::WriteFailed {
                path: saved.clone(),
                kind: io_kind(&error),
            })
        })?;
    Ok(Response::Settings(SettingsResponse::Bundle { text, saved }))
}

fn io_kind(error: &std::io::Error) -> ensemblr_protocol::settings::IoKind {
    use ensemblr_protocol::settings::IoKind;
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => IoKind::PermissionDenied,
        std::io::ErrorKind::StorageFull => IoKind::NoSpace,
        std::io::ErrorKind::ReadOnlyFilesystem => IoKind::ReadOnly,
        _ => IoKind::Other,
    }
}

/// The bundle before redaction.
fn text(shared: &Shared, app: &AppFacts, models: &Models, at: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Ensemblr diagnostics bundle, {at}");
    section(&mut out, "App");
    app_facts(&mut out, app);
    section(&mut out, "Daemon");
    daemon(&mut out, shared);
    section(&mut out, "config.json");
    config_file(&mut out, &shared.config.places.config_file());
    section(&mut out, "Setup");
    checks(&mut out, shared);
    section(&mut out, "Harnesses");
    harnesses(&mut out, shared, models);
    section(&mut out, "Forge variables");
    forge_variables(&mut out, shared);
    section(&mut out, "Counts");
    counts(&mut out, shared);
    section(&mut out, &format!("daemon.log, last {LOG_LINES} lines"));
    out.push_str(&log_tail(&shared.config.places.log_file()));
    out
}

fn section(out: &mut String, title: &str) {
    let _ = write!(out, "\n## {title}\n\n");
}

fn line(out: &mut String, name: &str, value: impl std::fmt::Display) {
    let _ = writeln!(out, "{name}: {value}");
}

fn app_facts(out: &mut String, app: &AppFacts) {
    line(out, "version", &app.version);
    line(out, "display", app.display.as_deref().unwrap_or("unknown"));
    line(out, "chrome", &app.chrome);
    line(out, "scale", format!("{}%", app.scale_percent));
    line(
        out,
        "window",
        format!("{}x{}", app.window_width, app.window_height),
    );
    line(out, "reduce motion", app.reduce_motion);
    line(out, "increase contrast", app.increase_contrast);
    line(out, "palette", &app.palette);
}

/// Which of the variables the forge CLIs read (ADR 0240) are set, by name
/// and as "set" or "not set": every value of them is a secret.
///
/// # Arguments
///
/// * `out` - The bundle's text.
/// * `shared` - The daemon's state, whose configuration holds the login
///   shell's variables.
fn forge_variables(out: &mut String, shared: &Shared) {
    for (name, set) in crate::spawn::forge_variable_names_set(&shared.config) {
        line(out, name, if set { "set" } else { "not set" });
    }
}

fn daemon(out: &mut String, shared: &Shared) {
    let places = &shared.config.places;
    line(out, "version", env!("CARGO_PKG_VERSION"));
    line(out, "protocol", PROTOCOL_VERSION);
    line(out, "pid", std::process::id());
    line(out, "os", std::env::consts::OS);
    line(out, "socket", places.socket.display());
    line(out, "root", places.root.display());
    line(out, "config dir", places.config_dir.display());
    line(out, "data dir", places.data_dir.display());
    line(out, "log file", places.log_file().display());
    line(out, "harnesses looked for", shared.config.harnesses);
    line(out, "fake harness", shared.config.fake.is_some());
}

/// The file's state, its diagnostics as paths and codes, and which
/// settings it and the managed layer set: never a value.
fn config_file(out: &mut String, path: &Path) {
    line(out, "path", path.display());
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            line(out, "state", "missing");
            return;
        }
        Err(error) => {
            line(out, "state", format!("unreadable ({:?})", error.kind()));
            return;
        }
    };
    let loaded = match config::parse(&text) {
        Ok(loaded) => loaded,
        Err(Unparseable { line: at, column }) => {
            line(out, "state", format!("unparseable at {at}:{column}"));
            return;
        }
    };
    line(out, "state", "parsed");
    for diagnostic in &loaded.diagnostics {
        let _ = writeln!(
            out,
            "diagnostic: {} {} ({})",
            diagnostic.path,
            tag(&diagnostic.code, "code"),
            tag(&diagnostic.severity, ""),
        );
    }
    let managed = loaded.raw.pointer("/managed/values");
    for id in SettingId::ALL {
        let mut sources = Vec::new();
        if at(&loaded.raw, *id).is_some() {
            sources.push("config");
        }
        if managed.is_some_and(|values| at(values, *id).is_some()) {
            sources.push("managed");
        }
        if !sources.is_empty() {
            let _ = writeln!(out, "set: {} ({})", id.key(), sources.join(", "));
        }
    }
    if let Some(locked) = loaded
        .raw
        .pointer("/managed/locked")
        .and_then(Value::as_array)
    {
        for key in locked.iter().filter_map(Value::as_str) {
            let _ = writeln!(out, "locked: {key}");
        }
    }
}

/// What `value` holds at `id`'s key, by its segments.
fn at(value: &Value, id: SettingId) -> Option<&Value> {
    id.segments()
        .try_fold(value, |value, segment| value.get(segment))
}

/// A code's wire tag: the `key` field of its JSON, or the JSON string
/// itself for a plain enum.
fn tag(code: &impl Serialize, key: &str) -> String {
    match serde_json::to_value(code) {
        Ok(Value::String(text)) => text,
        Ok(Value::Object(fields)) => fields
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_owned(),
        _ => "unknown".to_owned(),
    }
}

/// Writes `shared`'s checks and safe facts to `out`, omitting raw forge sign-in output.
fn checks(out: &mut String, shared: &Shared) {
    let (report, output) = setup::snapshot(shared);
    line(out, "ready", report.ready);
    for check in &report.checks {
        let state = serde_json::to_value(&check.state).unwrap_or(Value::Null);
        let name = state
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let problem = state
            .pointer("/problem/code")
            .and_then(Value::as_str)
            .map(|code| format!(" ({code})"))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "{}: {name}{problem}, {}",
            tag(&check.id, "check") + &harness_of(check.id),
            tag(&check.role, ""),
        );
        for fact in &check.facts {
            match fact {
                ensemblr_core::setup::Fact::Version(version) => line(out, "    version", version),
                ensemblr_core::setup::Fact::Program(program) => {
                    line(out, "    program", program.display());
                }
                ensemblr_core::setup::Fact::GitProtocol(protocol) => {
                    line(out, "    git protocol", protocol);
                }
                ensemblr_core::setup::Fact::Accounts(accounts) => {
                    for account in accounts {
                        line(out, "    host", &account.host);
                        line(out, "    token source", tag(&account.source, "source"));
                    }
                }
                _ => {}
            }
        }
        if !matches!(
            check.id,
            ensemblr_core::setup::CheckId::GhSignedIn | ensemblr_core::setup::CheckId::GlabSignedIn
        ) && let Some(text) = output.get(&check.id)
        {
            for printed in text.lines() {
                let _ = writeln!(out, "    {printed}");
            }
        }
    }
}

/// ` claude-code` for a Harness check, else nothing.
fn harness_of(id: ensemblr_core::setup::CheckId) -> String {
    match id {
        ensemblr_core::setup::CheckId::Harness(harness) => format!(" {}", harness.word()),
        _ => String::new(),
    }
}

fn harnesses(out: &mut String, shared: &Shared, models: &Models) {
    for info in shared.live.hub.harnesses() {
        let readiness = serde_json::to_value(&info.readiness).unwrap_or(Value::Null);
        let state = tag(&info.readiness, "state");
        let version = readiness
            .get("version")
            .and_then(Value::as_str)
            .map(|version| format!(" {version}"))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "{}: {state}{version}, {} models, program {}",
            info.harness.word(),
            models.get(&info.harness).copied().unwrap_or(0),
            info.program.as_deref().map_or_else(
                || "none".to_owned(),
                |program| program.display().to_string()
            ),
        );
    }
}

fn counts(out: &mut String, shared: &Shared) {
    let (projects, live, archived) = {
        let records = shared.state.records();
        let live = records
            .workspaces
            .values()
            .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
            .count();
        (
            records.projects.len(),
            live,
            records.workspaces.len() - live,
        )
    };
    line(out, "projects", projects);
    line(out, "workspaces live", live);
    line(out, "workspaces archived", archived);
    let mut sessions: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_harness: BTreeMap<&'static str, usize> = BTreeMap::new();
    for feed in shared.live.hub.session_feeds() {
        let summary = feed.read_summary();
        *sessions.entry(tag(&summary.state, "state")).or_default() += 1;
        *by_harness.entry(summary.harness.word()).or_default() += 1;
    }
    for (state, count) in sessions {
        line(out, &format!("sessions {state}"), count);
    }
    for (harness, count) in by_harness {
        line(out, &format!("sessions on {harness}"), count);
    }
    let watched = shared
        .live
        .hub
        .summaries()
        .iter()
        .filter(|summary| shared.live.hub.followed(summary.id))
        .count();
    line(out, "workspaces watched", watched);
}

/// The last [`LOG_LINES`] lines of `path`, or why there are none.
fn log_tail(path: &Path) -> String {
    if !path.is_file() {
        return "(none: the daemon logs to the journal, or hasn't logged yet)\n".to_owned();
    }
    let Some(lines) = log_lines(path, LOG_LINES) else {
        return "(unreadable)\n".to_owned();
    };
    let mut tail = lines.join("\n");
    tail.push('\n');
    tail
}

/// The last `count` lines of the log at `path`, from at most its last
/// [`LOG_TAIL_BYTES`]; `None` when there is no such file or it can't be read.
pub(crate) fn log_lines(path: &Path, count: usize) -> Option<Vec<String>> {
    let mut file = std::fs::File::open(path).ok()?;
    let length = file.metadata().map_or(0, |metadata| metadata.len());
    let start = length.saturating_sub(LOG_TAIL_BYTES);
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    // The first line read from mid-file is likely cut.
    let skip = usize::from(start > 0);
    let from = lines.len().saturating_sub(count).max(skip);
    Some(
        lines
            .get(from..)
            .unwrap_or_default()
            .iter()
            .map(|line| (*line).to_owned())
            .collect(),
    )
}

/// Reclaims the store's free pages under its write lock, through
/// `ensemblr-log`'s `compact` → `Compacted`.
///
/// # Errors
///
/// `internal` when the store refuses.
pub(crate) async fn compact(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let shared = Arc::clone(shared);
    let compacted = tokio::task::spawn_blocking(move || {
        // The store's lock is its write lock: nothing writes meanwhile.
        let store = shared.state.store();
        store.read(|connection| ensemblr_log::compact(connection).map_err(StoreError::from))
    })
    .await
    .map_err(|error| {
        tracing::error!(%error, "compacting the store failed");
        Failure::Internal
    })?
    .map_err(|error| {
        tracing::warn!(%error, "couldn't compact the store");
        Failure::Internal
    })?;
    Ok(Response::Settings(SettingsResponse::Compacted {
        before: compacted.before,
        after: compacted.after,
    }))
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::{LOG_LINES, log_tail};

    #[test]
    fn the_log_tail_is_its_last_lines() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("daemon.log");
        let mut file = std::fs::File::create(&path).unwrap();
        for n in 0..1_000 {
            writeln!(file, "line {n}").unwrap();
        }

        let tail = log_tail(&path);

        assert_eq!(tail.lines().count(), LOG_LINES);
        assert!(tail.starts_with("line 800\n"));
        assert!(tail.ends_with("line 999\n"));
        assert!(log_tail(&directory.path().join("none")).starts_with("(none"));
    }
}
