//! The Connectors down, said once per Session. A Harness that starts with
//! many Connectors signed out reports each one; when two or more are down,
//! the turn draws one notice for them all, with one Open Connectors and
//! their names behind Details, at the last notice's row, so it stays in
//! view whenever one of them would have. Only the first turn with any
//! shows them: the daemon records them once per Session, and a timeline
//! recorded before that holds them again at every Harness run.

use ensemblr_core::failure::ConnectorTrouble;
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineSeq};
use ensemblr_ui::timeline::{Detail, Entry, Line, Notice};

use super::{Facts, Source};
use crate::model::chat::failure::Recovery;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::strings::chat::timeline as words;

/// The turn of the first Connector notice among `rows`, the loaded part of
/// a timeline; `None` when they hold none.
pub(super) fn first_turn(rows: &[Row]) -> Option<u32> {
    rows.iter().find_map(|row| match row {
        Row::Entry(entry) if is_connector_notice(&entry.entry.kind) => Some(entry.entry.turn),
        _ => None,
    })
}

/// Whether `kind` says a Connector is down.
const fn is_connector_notice(kind: &EntryKind) -> bool {
    matches!(
        kind,
        EntryKind::Notice {
            notice: SessionNotice::ConnectorDown { .. },
            ..
        }
    )
}

/// One Connector down, as the turn last reported it.
#[derive(Debug)]
struct Down {
    name: String,
    trouble: ConnectorTrouble,
    /// What the Harness said about it.
    said: Option<String>,
}

/// The Connector notices of one turn: every notice's entry, each Connector
/// once, in the order it was first reported, and whether the turn shows
/// them.
#[derive(Debug, Default)]
pub(super) struct DownConnectors {
    seqs: Vec<TimelineSeq>,
    down: Vec<Down>,
    shown: bool,
}

impl DownConnectors {
    /// The Connector notices among `group`, one turn's rows, which it
    /// `shows` when it is the first turn with any: every notice's entry,
    /// and each Connector once. A Connector reported again, its trouble
    /// changed, keeps its place and takes the new trouble.
    pub(super) fn of(group: &[(usize, &EntryRow)], shows: bool) -> Self {
        let mut connectors = Self {
            shown: shows,
            ..Self::default()
        };
        for (_, row) in group {
            let EntryKind::Notice {
                notice: SessionNotice::ConnectorDown { name, trouble },
                detail,
            } = &row.entry.kind
            else {
                continue;
            };
            connectors.seqs.push(row.entry.seq);
            let down = Down {
                name: name.clone(),
                trouble: *trouble,
                said: detail.as_ref().map(|detail| detail.text.clone()),
            };
            match connectors.down.iter_mut().find(|seen| seen.name == *name) {
                Some(seen) => *seen = down,
                None => connectors.down.push(down),
            }
        }
        connectors
    }

    /// The lines of `row`, a row of the turn [`Self::of`] read: nothing for
    /// a Connector notice of a turn that doesn't show them; when the turn
    /// shows two or more Connectors down, the one notice at the last of
    /// their notices, its Details open as `facts` say, and nothing at the
    /// rest. `None` for a row that is no Connector notice, and for a shown
    /// turn with one Connector down, whose notices keep their own lines.
    pub(super) fn lines(&self, row: &EntryRow, facts: &Facts<'_>) -> Option<Vec<Line>> {
        let seq = row.entry.seq;
        if !self.seqs.contains(&seq) {
            return None;
        }
        if !self.shown {
            return Some(Vec::new());
        }
        let ([_, _, ..], Some(last)) = (self.down.as_slice(), self.seqs.last()) else {
            return None;
        };
        if seq != *last {
            return Some(Vec::new());
        }
        let notice = self.notice(facts.open(seq, false));
        Some(vec![Line::new(
            Source::Entry(seq).id(seq.0.to_string()),
            Entry::Notice(notice),
        )])
    }

    /// The one notice the turn draws: how many are down and why, Open
    /// Connectors, and behind Details each one's name, with its trouble
    /// when both kinds are down and what the Harness said under it, `open`
    /// when the user opened it.
    fn notice(&self, open: bool) -> Notice {
        let sign_in = self
            .down
            .iter()
            .filter(|down| down.trouble == ConnectorTrouble::NeedsSignIn)
            .count();
        let failed = self.down.len() - sign_in;
        let mixed = sign_in > 0 && failed > 0;
        let text = self
            .down
            .iter()
            .flat_map(|down| {
                let said = down.said.as_deref().unwrap_or_default();
                std::iter::once(words::connector_down_line(
                    &down.name,
                    mixed.then_some(down.trouble),
                ))
                .chain(said.lines().map(words::connector_said_line))
            })
            .collect();
        Notice {
            text: words::connectors_down(sign_in, failed).into(),
            action: Some(words::recovery(Recovery::OpenConnectors).into()),
            detail: Some(Detail {
                label: crate::strings::chat::problems::DETAILS.into(),
                text,
                status: None,
                open,
            }),
        }
    }
}
