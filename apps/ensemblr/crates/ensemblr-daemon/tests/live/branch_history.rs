//! Checks the copied timeline before a live branch receives a new prompt.

use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TimelineSeq};

/// Compares the branch's copied entries with the parent's, allowing only
/// startup Connector status and Harness warnings after the branch point.
pub(crate) fn check(parent: &[TimelineEntry], branch: &[TimelineEntry], at: TimelineSeq) {
    let (expected, _) = parent.split_at(parent.partition_point(|entry| entry.seq < at));
    let (copied, startup) = branch.split_at(branch.partition_point(|entry| entry.seq < at));

    if expected != copied {
        let field = expected
            .iter()
            .zip(copied)
            .find_map(|(left, right)| different_field(left, right))
            .unwrap_or("entry count");
        panic!(
            "branch point {}; copied row differs in {field}; parent {:?}; branch {:?}",
            at.0,
            metadata(parent),
            metadata(branch)
        );
    }

    for entry in startup {
        assert!(
            matches!(
                entry.kind,
                EntryKind::Notice {
                    notice: SessionNotice::HarnessWarning { .. }
                        | SessionNotice::ConnectorDown { .. },
                    ..
                }
            ),
            "branch point {}; unexpected startup kind {}; parent {:?}; branch {:?}",
            at.0,
            kind_name(entry),
            metadata(parent),
            metadata(branch)
        );
    }
}

/// Names the first field that differs, without including either value.
fn different_field(parent: &TimelineEntry, branch: &TimelineEntry) -> Option<&'static str> {
    [
        (parent.seq != branch.seq, "seq"),
        (parent.turn != branch.turn, "turn"),
        (parent.at != branch.at, "at"),
        (parent.parent_call != branch.parent_call, "parent_call"),
        (parent.kind != branch.kind, "kind"),
    ]
    .into_iter()
    .find_map(|(different, name)| different.then_some(name))
}

/// Returns only sequence numbers, turn numbers and entry types for a timeline.
fn metadata(entries: &[TimelineEntry]) -> Vec<(u64, u32, &'static str)> {
    entries
        .iter()
        .map(|entry| (entry.seq.0, entry.turn, kind_name(entry)))
        .collect()
}

/// Names an entry type without exposing any part of its content.
fn kind_name(entry: &TimelineEntry) -> &'static str {
    match &entry.kind {
        EntryKind::Notice {
            notice: SessionNotice::HarnessWarning { .. },
            ..
        } => "HarnessWarning",
        EntryKind::Notice {
            notice: SessionNotice::ConnectorDown { .. },
            ..
        } => "ConnectorDown",
        kind => kind.code(),
    }
}
