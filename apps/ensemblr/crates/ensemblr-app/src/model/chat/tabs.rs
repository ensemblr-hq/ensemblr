//! A Workspace's chat tabs (phase 8, Builder C): unlimited (Ensemblr 0.2
//! ADR 0039), its Sessions' in the daemon's order (`SessionSummary::rank`,
//! then id; closed ones gone), then its draft tabs; at least one, so a
//! Workspace always shows a composer. What fits the strip keeps the open
//! tab and puts the rest in "N more"; ⌘1–⌘8 go to that tab and ⌘9 to the
//! last; next and previous wrap.

use ensemblr_client::SessionState;
use ensemblr_core::WorkspaceId;
use ensemblr_core::activity::{Mark, NeedsYou};

use super::{ChatTabs, TabKey};
use crate::model::workspaces::Store;

/// The narrowest a tab gets.
pub(crate) const TAB_MIN: f32 = 96.;

/// The widest a tab gets; a longer label is cut short.
pub(crate) const TAB_MAX: f32 = 220.;

/// The "N more" button's width, kept free once tabs overflow.
pub(crate) const MORE_WIDTH: f32 = 96.;

/// What a tab spends besides its label: padding, the mark, two gaps and
/// the close button, with a little slack for SF Pro (DL §2.7).
const TAB_CHROME: f32 = 12. + 12. + 16. + 24. + 4. + 6.;

/// An average character's width in the tab's 13 px label, at 600.
const CHAR_WIDTH: f32 = 7.4;

/// One Workspace's tabs, as the app keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WorkspaceTabs {
    /// The open tab, once one was opened.
    pub(crate) active: Option<TabKey>,
    /// Its draft tabs, in the order they were opened (`TabKey::Draft`).
    pub(crate) drafts: Vec<u32>,
}

/// `workspace`'s tabs in the strip's order: its Sessions that aren't
/// closed by `(rank, id)`, then its draft tabs.
pub(crate) fn order(store: &Store, tabs: &ChatTabs, workspace: WorkspaceId) -> Vec<TabKey> {
    let mut sessions: Vec<_> = store
        .sessions_of(workspace)
        .filter(|session| session.state != SessionState::Closed)
        .map(|session| (session.rank.as_str(), session.id))
        .collect();
    sessions.sort_unstable();
    let drafts = tabs
        .workspaces
        .get(&workspace)
        .map(|tabs| tabs.drafts.as_slice())
        .unwrap_or_default();
    sessions
        .into_iter()
        .map(|(_, id)| TabKey::Session(id))
        .chain(drafts.iter().copied().map(TabKey::Draft))
        .collect()
}

/// The mark a Session's tab shows (DL §2.3): working while its turn runs,
/// needs you while it waits, failed, finished while unread, else idle.
pub(crate) const fn mark(state: SessionState, unread: bool) -> Mark {
    match state {
        SessionState::Starting | SessionState::Running => Mark::Working,
        SessionState::AwaitingApproval => Mark::NeedsYou {
            why: NeedsYou::Approval,
        },
        SessionState::AwaitingAnswer => Mark::NeedsYou {
            why: NeedsYou::Question,
        },
        SessionState::AwaitingPlanReview => Mark::NeedsYou {
            why: NeedsYou::Plan,
        },
        SessionState::Failed { failure } => Mark::Failed { failure },
        SessionState::Idle if unread => Mark::Finished,
        SessionState::Idle | SessionState::Closed => Mark::Idle,
    }
}

/// How wide a tab labelled `label` is: its label's estimated width, plus
/// its chrome, between [`TAB_MIN`] and [`TAB_MAX`].
// shortcut: estimates the label at 7.4 px a character; measure with the
// text system if tabs ever look wrongly spaced with long labels.
#[expect(
    clippy::cast_precision_loss,
    reason = "a label's length is far below 2^23"
)]
pub(crate) fn tab_width(label: &str) -> f32 {
    let chars = label.chars().count() as f32;
    (TAB_CHROME + chars * CHAR_WIDTH).clamp(TAB_MIN, TAB_MAX)
}

/// Which tabs the strip shows and which go in "N more", by index into the
/// order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Fit {
    /// In the strip, in order.
    pub(crate) shown: Vec<usize>,
    /// In "N more", in order.
    pub(crate) more: Vec<usize>,
}

/// The tabs of `widths` that fit `available`, in order, keeping the open
/// tab `active` in the strip; once they overflow, [`MORE_WIDTH`] stays free
/// for "N more".
pub(crate) fn fit(widths: &[f32], available: f32, active: Option<usize>) -> Fit {
    if widths.iter().sum::<f32>() <= available {
        return Fit {
            shown: (0..widths.len()).collect(),
            more: Vec::new(),
        };
    }
    let budget = available - MORE_WIDTH;
    let active = active.filter(|active| *active < widths.len());
    // The open tab's room is kept first; the strip is then the longest
    // run from the first tab that fits beside it.
    let mut used = active
        .and_then(|active| widths.get(active))
        .copied()
        .unwrap_or(0.);
    let mut shown = Vec::new();
    for (index, width) in widths.iter().enumerate() {
        if Some(index) == active {
            continue;
        }
        if used + width > budget {
            break;
        }
        used += width;
        shown.push(index);
    }
    shown.extend(active);
    shown.sort_unstable();
    let more = (0..widths.len())
        .filter(|index| !shown.contains(index))
        .collect();
    Fit { shown, more }
}

/// The tab ⌘`n` opens: ⌘1–⌘8 the tab at that place, ⌘9 the last.
pub(crate) fn go_to(order: &[TabKey], n: u8) -> Option<TabKey> {
    match n {
        9 => order.last().copied(),
        1..=8 => order.get(usize::from(n) - 1).copied(),
        _ => None,
    }
}

/// The tab after `active`, or before it, round the ends.
pub(crate) use crate::model::step;

/// The tab that opens once `closed` goes: the one after it, else the one
/// before it.
pub(crate) fn after_close(order: &[TabKey], closed: TabKey) -> Option<TabKey> {
    let at = order.iter().position(|key| *key == closed)?;
    order
        .get(at + 1)
        .or_else(|| at.checked_sub(1).and_then(|before| order.get(before)))
        .copied()
}

/// What closing a tab would lose, which the user is asked about first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloseLoss {
    /// A turn still runs, or waits on the user.
    Turn,
    /// Messages wait in its queue.
    Queued(u32),
    /// Text typed and not sent.
    Text,
}

/// What closing a tab loses: its Session in `state` with `queued` messages
/// waiting (`None` for a draft tab), and `text` typed. Nothing when it is
/// idle, empty and has nothing queued.
pub(crate) fn close_loss(
    state: Option<&SessionState>,
    queued: u32,
    text: &str,
) -> Option<CloseLoss> {
    use SessionState as S;
    let running = matches!(
        state,
        Some(
            S::Starting
                | S::Running
                | S::AwaitingApproval
                | S::AwaitingAnswer
                | S::AwaitingPlanReview
        )
    );
    if running {
        Some(CloseLoss::Turn)
    } else if queued > 0 {
        Some(CloseLoss::Queued(queued))
    } else if !text.trim().is_empty() {
        Some(CloseLoss::Text)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
