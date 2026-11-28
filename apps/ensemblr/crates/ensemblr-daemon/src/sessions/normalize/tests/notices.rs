//! Notices from synthetic Harness events.

use ensemblr_core::failure::{ConnectorTrouble, WarningSource};
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_harness::{CompactionPhase, Event, HarnessWarning, HarnessWarningSource, McpServer};
use serde_json::json;

use super::{init, result, run};
use crate::sessions::normalize::{Change, Normalizer};

/// Returns the notice codes and their disclosed text from `changes`.
fn notices(changes: &[Change]) -> Vec<(&SessionNotice, Option<&str>)> {
    changes
        .iter()
        .filter_map(|change| match change {
            Change::Entry {
                kind: EntryKind::Notice { notice, detail },
                ..
            } => Some((notice, detail.as_ref().map(|detail| detail.text.as_str()))),
            _ => None,
        })
        .collect()
}

#[test]
fn warnings_are_once_per_source_and_name_per_turn_and_their_detail_is_redacted() {
    let mut normalizer = Normalizer::default();
    normalizer.set_redactor(Redactor::with(vec![(
        "KEY".to_owned(),
        b"secret-value".to_vec(),
    )]));
    let warning = |source, name: &str, text: &str| {
        Event::Warning(HarnessWarning {
            source,
            name: Some(name.to_owned()),
            text: text.to_owned(),
        })
    };
    let changes = run(
        &mut normalizer,
        vec![
            warning(HarnessWarningSource::Hook, "first", "secret-value"),
            warning(HarnessWarningSource::Hook, "first", "duplicate"),
            warning(HarnessWarningSource::Hook, "next", "next hook"),
            warning(HarnessWarningSource::Config, "first", "config warning"),
            warning(
                HarnessWarningSource::Extension,
                "first",
                "extension warning",
            ),
            warning(HarnessWarningSource::Harness, "first", "harness warning"),
            result(true),
            warning(HarnessWarningSource::Hook, "first", "next turn"),
        ],
    );
    let expected = |source, name: &str| SessionNotice::HarnessWarning {
        source,
        name: Some(name.to_owned()),
    };
    assert_eq!(
        notices(&changes),
        [
            (
                &expected(WarningSource::Hook, "first"),
                Some("[redacted:KEY]")
            ),
            (&expected(WarningSource::Hook, "next"), Some("next hook")),
            (
                &expected(WarningSource::Config, "first"),
                Some("config warning")
            ),
            (
                &expected(WarningSource::Extension, "first"),
                Some("extension warning")
            ),
            (
                &expected(WarningSource::Harness, "first"),
                Some("harness warning")
            ),
            (&expected(WarningSource::Hook, "first"), Some("next turn")),
        ]
    );
}

#[test]
fn a_failed_compaction_emits_one_notice_per_turn_and_cancellation_emits_none() {
    let failure = || {
        Event::Compaction(CompactionPhase::Failed {
            text: Some("too large".to_owned()),
        })
    };
    let changes = run(
        &mut Normalizer::default(),
        vec![
            Event::Compaction(CompactionPhase::Started),
            failure(),
            failure(),
            result(true),
            Event::Compaction(CompactionPhase::Cancelled),
            failure(),
        ],
    );
    assert_eq!(
        notices(&changes),
        [(&SessionNotice::CompactionFailed, Some("too large")); 2]
    );
}

/// Builds a turn's Init with one Connector at `status` and an optional `error`.
fn connector(status: &str, error: Option<&str>) -> Event {
    let Event::Init(init) = init() else {
        unreachable!()
    };
    Event::Init(ensemblr_harness::Init {
        mcp_servers: vec![McpServer {
            name: "linear".to_owned(),
            status: status.to_owned(),
            extra: json!({"error": error}).as_object().unwrap().clone(),
        }],
        ..init
    })
}

#[test]
fn a_session_says_its_connectors_are_down_once_from_the_first_init_that_has_any() {
    let Event::Init(first) = connector("connected", None) else {
        unreachable!()
    };
    let Event::Init(two_down) = connector("failed", Some("connection refused")) else {
        unreachable!()
    };
    let notes = McpServer {
        name: "notes".to_owned(),
        status: "needs-auth".to_owned(),
        extra: serde_json::Map::new(),
    };
    let two_down = Event::Init(ensemblr_harness::Init {
        mcp_servers: [two_down.mcp_servers, vec![notes]].concat(),
        ..two_down
    });
    let changes = run(
        &mut Normalizer::default(),
        vec![
            Event::Init(first),
            two_down,
            result(true),
            connector("failed", Some("still down")),
            connector("needs-auth", None),
            connector("connected", None),
            connector("failed", Some("connection lost")),
        ],
    );
    let down = |name: &str, trouble| SessionNotice::ConnectorDown {
        name: name.to_owned(),
        trouble,
    };
    assert_eq!(
        notices(&changes),
        [
            (
                &down("linear", ConnectorTrouble::Failed),
                Some("connection refused")
            ),
            (&down("notes", ConnectorTrouble::NeedsSignIn), None),
        ]
    );
}

#[test]
fn a_harness_run_after_the_connectors_were_said_down_says_nothing_of_them() {
    let changes = run(
        &mut Normalizer::new(true),
        vec![connector("failed", Some("connection refused"))],
    );
    assert_eq!(notices(&changes), [] as [(&SessionNotice, Option<&str>); 0]);
    let changes = run(
        &mut Normalizer::new(false),
        vec![connector("failed", Some("connection refused"))],
    );
    assert_eq!(notices(&changes).len(), 1);
}
