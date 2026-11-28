//! Connectors down in one turn: one notice for them all.

use std::collections::HashSet;
use std::path::PathBuf;

use ensemblr_core::failure::{ConnectorTrouble, DetailSource, FailureDetail};
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineSeq};
use ensemblr_ui::timeline::{Entry, Notice};
use serde_json::json;

use super::tests::{call, facts, prompt, row};
use super::{Facts, Row, build};
use crate::ui::snapshots::chat::fixtures::{entry, idle_detail};

/// A notice at `seq` of turn 1 that Connector `name` is down with
/// `trouble`, and what the Harness `said`.
fn down(seq: u64, name: &str, trouble: ConnectorTrouble, said: Option<&str>) -> Row {
    row(
        entry(
            seq,
            1,
            EntryKind::Notice {
                notice: SessionNotice::ConnectorDown {
                    name: name.to_owned(),
                    trouble,
                },
                detail: said.map(|text| FailureDetail {
                    source: DetailSource::Harness,
                    text: text.to_owned(),
                    http_status: None,
                    cut: false,
                }),
            },
        ),
        Vec::new(),
    )
}

/// The notices `rows` draw, with the entries in `open` opened.
fn notices(rows: &[Row], open: &[u64]) -> Vec<Notice> {
    let detail = idle_detail();
    let ignored: HashSet<PathBuf> = HashSet::new();
    let flipped: HashSet<TimelineSeq> = open.iter().copied().map(TimelineSeq).collect();
    build(
        rows,
        &Facts {
            flipped: &flipped,
            ..facts(&detail, &ignored)
        },
    )
    .lines
    .into_iter()
    .filter_map(|line| match line.entry {
        Entry::Notice(notice) => Some(notice),
        _ => None,
    })
    .collect()
}

#[test]
fn many_connectors_signed_out_say_so_in_one_notice_with_their_names_behind_details() {
    let compaction = row(
        entry(
            3,
            1,
            EntryKind::Notice {
                notice: SessionNotice::CompactionFailed,
                detail: None,
            },
        ),
        Vec::new(),
    );
    let rows = [
        down(2, "claude.ai Dropbox", ConnectorTrouble::NeedsSignIn, None),
        compaction,
        down(4, "claude.ai Notion", ConnectorTrouble::NeedsSignIn, None),
        down(5, "claude.ai Canva", ConnectorTrouble::NeedsSignIn, None),
    ];

    let shown = notices(&rows, &[]);
    let [compacting, connectors] = shown.as_slice() else {
        panic!("the compaction's notice, then one for the Connectors: {shown:?}");
    };
    assert_eq!(compacting.text, "Compacting the conversation failed");
    assert_eq!(connectors.text, "3 Connectors need you to sign in");
    assert_eq!(connectors.action.as_deref(), Some("Open Connectors"));
    let names = connectors.detail.clone().expect("their names");
    assert_eq!(
        names.text,
        ["claude.ai Dropbox", "claude.ai Notion", "claude.ai Canva"]
    );
    assert!(!names.open);

    let opened = notices(&rows, &[5]);
    assert!(opened[1].detail.as_ref().is_some_and(|names| names.open));
}

#[test]
fn signed_out_and_failed_connectors_are_counted_apart_and_keep_what_the_harness_said() {
    let rows = [
        down(2, "linear", ConnectorTrouble::NeedsSignIn, None),
        down(3, "github", ConnectorTrouble::Failed, Some("exit 1\nstack")),
    ];

    let shown = notices(&rows, &[]);
    let [connectors] = shown.as_slice() else {
        panic!("one notice: {shown:?}");
    };
    assert_eq!(
        connectors.text,
        "2 Connectors are down: 1 needs you to sign in, 1 failed to start"
    );
    assert_eq!(
        connectors.detail.clone().expect("their names").text,
        [
            "linear (needs you to sign in)",
            "github (failed to start)",
            "  exit 1",
            "  stack"
        ]
    );
}

#[test]
fn one_connector_reported_twice_keeps_its_own_notices() {
    let rows = [
        down(2, "linear", ConnectorTrouble::Failed, Some("exit 1")),
        down(3, "linear", ConnectorTrouble::NeedsSignIn, None),
    ];

    let texts: Vec<_> = notices(&rows, &[])
        .into_iter()
        .map(|notice| notice.text)
        .collect();
    assert_eq!(
        texts,
        [
            "The linear Connector failed to start",
            "The linear Connector needs you to sign in"
        ]
    );
}

#[test]
fn a_settled_turn_keeps_the_notice_in_view_when_its_calls_came_after_it() {
    let rows = [
        prompt(1, 1, false),
        down(2, "linear", ConnectorTrouble::NeedsSignIn, None),
        down(3, "github", ConnectorTrouble::NeedsSignIn, None),
        call(
            4,
            1,
            "Read",
            json!({"file_path": "src/lib.rs"}),
            Some(false),
        ),
    ];

    let shown = notices(&rows, &[]);
    let [connectors] = shown.as_slice() else {
        panic!("one notice in view: {shown:?}");
    };
    assert_eq!(connectors.text, "2 Connectors need you to sign in");
}

#[test]
fn a_settled_turn_keeps_the_notice_in_view_when_one_connector_went_down_after_its_last_call() {
    let rows = [
        prompt(1, 1, false),
        down(2, "linear", ConnectorTrouble::NeedsSignIn, None),
        call(
            3,
            1,
            "Read",
            json!({"file_path": "src/lib.rs"}),
            Some(false),
        ),
        down(5, "github", ConnectorTrouble::NeedsSignIn, None),
    ];

    let shown = notices(&rows, &[]);
    let [connectors] = shown.as_slice() else {
        panic!("one notice in view: {shown:?}");
    };
    assert_eq!(connectors.text, "2 Connectors need you to sign in");
}

#[test]
fn only_the_first_turn_with_connectors_down_shows_them() {
    let later = |seq, turn, name: &str| {
        row(
            entry(
                seq,
                turn,
                EntryKind::Notice {
                    notice: SessionNotice::ConnectorDown {
                        name: name.to_owned(),
                        trouble: ConnectorTrouble::NeedsSignIn,
                    },
                    detail: None,
                },
            ),
            Vec::new(),
        )
    };
    let rows = [
        down(2, "linear", ConnectorTrouble::NeedsSignIn, None),
        later(3, 2, "linear"),
        later(4, 2, "github"),
        later(5, 3, "linear"),
    ];

    let texts: Vec<_> = notices(&rows, &[])
        .into_iter()
        .map(|notice| notice.text)
        .collect();
    assert_eq!(texts, ["The linear Connector needs you to sign in"]);
}
