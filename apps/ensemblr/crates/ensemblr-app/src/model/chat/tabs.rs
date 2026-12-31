//! A Workspace's chat tabs (phase 8, Builder C): unlimited (Ensemblr 0.2
//! ADR 0039), its Sessions' in their delegation trees' order (each root by
//! the daemon's `(rank, id)`, closed ones gone, followed by its own
//! sub-agents: `sub_agent::in_trees`), then its draft tabs; at least one,
//! so a Workspace always shows a composer. A root and the sub-agents after
//! it are a group, and the strip draws a divider between two adjacent
//! groups when either has sub-agents ([`dividers`]), so another chat's
//! tabs never mix with an Orchestrator's. A sub-agent's tab shows only its
//! icon until it is the open one ([`shown_width`]), and closes only while
//! it isn't working ([`closable`]). What fits the strip keeps the open tab
//! and puts the rest in "N more"; ⌘1–⌘8 go to that tab and ⌘9 to the
//! last; next and previous wrap.

pub(crate) mod drag;

use std::collections::HashSet;
use std::rc::Rc;
use unicode_width::UnicodeWidthStr;

use ensemblr_client::{SessionState, SessionSummary};
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{Lifecycle, SessionId, WorkspaceId};
use gpui::SharedString;

use super::composer::appended;
use super::draft::Draft;
use super::sub_agent::{Kind, ancestors, in_trees, kind};
use super::{ChatTabs, TabKey, Unwanted};
use crate::model::activity_marks::Marks;
use crate::model::workspaces::Store;

/// The narrowest a tab gets: its chrome and a short word.
pub(crate) const TAB_MIN: f32 = 64.;

/// The widest a tab gets; a longer label is cut short.
pub(crate) const TAB_MAX: f32 = 220.;

/// The "N more" button's width, kept free once tabs overflow.
pub(crate) const MORE_WIDTH: f32 = 96.;

/// What a tab spends besides its label: its padding on both sides, its
/// mark and the gap after it. Its × lies over its end and takes no room
/// (`ensemblr_ui::tab_strip::Close`).
const TAB_CHROME: f32 = ICON_TAB + ensemblr_ui::space::INLINE;

/// How wide a sub-agent's tab is while it isn't the open one: its padding
/// on both sides and its icon, with no label.
pub(crate) const ICON_TAB: f32 =
    2. * ensemblr_ui::tab_strip::TAB_PAD + crate::ui::status_mark::TAB_ICON;

/// The room a group divider takes before the tab that starts its group: a
/// small gap, the hairline's logical pixel, a small gap.
pub(crate) const DIVIDER_ROOM: f32 =
    2. * ensemblr_ui::space::TIGHT + ensemblr_ui::tab_strip::HAIRLINE;

/// How tall a group divider is, centred on the labels' line.
pub(crate) const DIVIDER_HEIGHT: f32 = 16.;

/// An average character's width in the tab's 13 px label, at 600.
const CHAR_WIDTH: f32 = 7.4;

/// One Workspace's tabs, as the app keeps them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WorkspaceTabs {
    /// The open tab, once one was opened.
    pub(crate) active: Option<TabKey>,
    /// Its draft tabs, in the order they were opened (`TabKey::Draft`).
    pub(crate) drafts: Vec<u32>,
    /// The draft tab Ensemblr opened itself, the Workspace having no tab: a
    /// Session that arrives takes its place
    /// ([`ChatTabs::replace_auto_drafts`]).
    pub(crate) auto: Option<u32>,
    /// Draft tabs whose first message is opening a Session, until the
    /// daemon answers.
    pub(crate) opening: Vec<Opening>,
    /// Draft tabs standing for a Session branch on its way, which say
    /// "Branching…" until its summary lands (`model::chat::branch`).
    pub(crate) branching: Vec<u32>,
    /// Sessions whose tab the user closed, until the daemon answers: the
    /// tab goes at once, and comes back if the daemon refuses.
    pub(crate) closing: Vec<SessionId>,
    /// A Session an agent brought forward before its summary showed it
    /// open (a sub-agent its Orchestrator reopened, say): its tab opens
    /// once it does.
    pub(crate) focus_when_open: Option<SessionId>,
}

/// A draft tab whose first message opens the Session the app named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opening {
    /// The draft tab (`TabKey::Draft`).
    pub(crate) draft: u32,
    /// The Session it opens.
    pub(crate) session: SessionId,
    /// The tab became the Session's.
    pub(crate) adopted: bool,
}

impl WorkspaceTabs {
    /// Whether draft tab `draft` is opening or branching a Session.
    fn busy(&self, draft: u32) -> bool {
        self.opening.iter().any(|opening| opening.draft == draft) || self.branching.contains(&draft)
    }
}

impl ChatTabs {
    /// `workspace`'s `session` is closing: its tab goes now.
    pub(crate) fn closing(&mut self, workspace: WorkspaceId, session: SessionId) {
        let tabs = self.workspaces.entry(workspace).or_default();
        if !tabs.closing.contains(&session) {
            tabs.closing.push(session);
        }
    }

    /// The daemon answered `session`'s close: closed, its summary says so
    /// from now on, or refused, its tab comes back where it was.
    pub(crate) fn closed(&mut self, workspace: WorkspaceId, session: SessionId) {
        if let Some(tabs) = self.workspaces.get_mut(&workspace) {
            tabs.closing.retain(|closing| *closing != session);
        }
    }

    /// Drops what `tab` holds unsent, as closing it does: its draft, its
    /// echoes, what waits for its composer to take back, and what it asked
    /// back to edit.
    pub(crate) fn discard(&mut self, tab: TabKey) {
        self.drafts.remove(&tab);
        self.echoes.remove(&tab);
        self.given_back.remove(&tab);
        self.unstored.remove(&tab);
        self.takes
            .retain(|take| TabKey::Session(take.session) != tab);
        *self.discards.entry(tab).or_default() += 1;
    }

    /// How often `tab`'s holder was discarded ([`Self::discard`]). Returns
    /// that count.
    pub(crate) fn discards(&self, tab: TabKey) -> u32 {
        self.discards.get(&self.holder(tab)).copied().unwrap_or(0)
    }

    /// Whether an attachment asked for `tab`'s holder is still being stored:
    /// one the user took out, or whose tab was discarded since, doesn't count.
    pub(crate) fn is_storing(&self, tab: TabKey) -> bool {
        self.storing.iter().any(|storing| {
            self.holder(storing.tab) == tab
                && storing.asked == self.discards(storing.tab)
                && !storing.unwanted.borrow().contains(&storing.id)
        })
    }

    /// The daemon answered for the attachment `id` of the composer that shares
    /// `unwanted`: it is no longer on its way.
    pub(crate) fn store_answered(&mut self, id: &SharedString, unwanted: &Unwanted) {
        self.storing
            .retain(|storing| storing.id != *id || !Rc::ptr_eq(&storing.unwanted, unwanted));
    }

    /// `workspace`'s draft tab `draft` is opening `session`.
    pub(crate) fn opening(&mut self, workspace: WorkspaceId, draft: u32, session: SessionId) {
        let tabs = self.workspaces.entry(workspace).or_default();
        let known = |opening: &Opening| opening.draft == draft && opening.session == session;
        if tabs.opening.iter().any(known) {
            return;
        }
        tabs.opening.retain(|opening| opening.draft != draft);
        tabs.opening.push(Opening {
            draft,
            session,
            adopted: false,
        });
    }

    /// The Session `workspace`'s draft tab `draft` is opening and hasn't
    /// adopted yet: a second send names it again, so the daemon, which may
    /// already have recorded it, sees one Session.
    pub(crate) fn pending_opening(&self, workspace: WorkspaceId, draft: u32) -> Option<SessionId> {
        let tabs = self.workspaces.get(&workspace)?;
        tabs.opening
            .iter()
            .find(|opening| opening.draft == draft && !opening.adopted)
            .map(|opening| opening.session)
    }

    /// `workspace`'s open tab, when it is a draft tab free to open a
    /// Session: not already opening or branching one.
    pub(crate) fn free_front_draft(&self, workspace: WorkspaceId) -> Option<u32> {
        let tabs = self.workspaces.get(&workspace)?;
        let Some(TabKey::Draft(draft)) = tabs.active else {
            return None;
        };
        (tabs.drafts.contains(&draft) && !tabs.busy(draft)).then_some(draft)
    }

    /// Whether `workspace`'s draft tab `draft` holds nothing to lose: no
    /// Session on its way, nothing typed, attached, refused or being stored,
    /// and no model, mode, linked directory or worktree picked.
    pub(crate) fn is_blank_draft(&self, workspace: WorkspaceId, draft: u32) -> bool {
        let tab = TabKey::Draft(draft);
        let busy = self
            .workspaces
            .get(&workspace)
            .is_some_and(|tabs| tabs.busy(draft));
        !busy
            && !self.is_storing(tab)
            && !self.given_back.contains_key(&tab)
            && !self.unstored.contains_key(&tab)
            && self.drafts.get(&tab).is_none_or(|held| {
                held.message.is_blank()
                    && held.model.is_none()
                    && held.thinking.is_none()
                    && held.modes == SessionModes::default()
                    && held.linked.is_empty()
                    && held.worktree.is_none()
            })
    }

    /// The user acted in `tab`: when it is the draft tab Ensemblr opened on
    /// its own, it is theirs now, and nothing replaces it.
    ///
    /// # Arguments
    ///
    /// * `tab` - the tab acted in.
    pub(crate) fn claim(&mut self, tab: TabKey) {
        for tabs in self.workspaces.values_mut() {
            if tabs.auto.map(TabKey::Draft) == Some(tab) {
                tabs.auto = None;
            }
        }
    }

    /// What `tab` holds unsent, for a write the user asked for: the tab is
    /// claimed ([`Self::claim`]), so changing something back leaves it
    /// theirs. The app's own bookkeeping writes `drafts` directly.
    ///
    /// # Arguments
    ///
    /// * `tab` - the tab written in.
    ///
    /// # Returns
    ///
    /// Its draft, made when it has none.
    pub(crate) fn edit_draft(&mut self, tab: TabKey) -> &mut Draft {
        self.claim(tab);
        self.drafts.entry(tab).or_default()
    }

    /// Takes `workspace`'s automatic draft tab away while it is untouched:
    /// still the app's own ([`Self::claim`]) and blank. The open tab is left
    /// as it was.
    ///
    /// # Arguments
    ///
    /// * `workspace` - whose tabs.
    ///
    /// # Returns
    ///
    /// The draft tab taken; `None` when there is no untouched one.
    pub(crate) fn drop_untouched(&mut self, workspace: WorkspaceId) -> Option<u32> {
        let held = self.workspaces.get(&workspace)?;
        let draft = held.auto.filter(|draft| {
            held.drafts.contains(draft) && self.is_blank_draft(workspace, *draft)
        })?;
        self.discard(TabKey::Draft(draft));
        let tabs = self.workspaces.get_mut(&workspace)?;
        tabs.drafts.retain(|kept| *kept != draft);
        tabs.auto = None;
        Some(draft)
    }

    /// Takes away each untouched automatic draft tab
    /// ([`Self::drop_untouched`]) whose Workspace `store` now holds an open
    /// root Session in, from whichever client, automation or agent started
    /// it. The first of them is open instead when the draft tab was. A
    /// sub-agent alone leaves the draft tab, the one place to type, and so
    /// does an archived copy: `store` lists it in the live Workspace's place
    /// while the Machine that holds that one is away.
    ///
    /// # Arguments
    ///
    /// * `store` - the Sessions there are.
    pub(crate) fn replace_auto_drafts(&mut self, store: &Store) {
        let arrived: Vec<(WorkspaceId, SessionId)> = self
            .workspaces
            .iter()
            .filter(|(_, tabs)| tabs.auto.is_some())
            .filter(|(workspace, _)| {
                store
                    .workspace(**workspace)
                    .is_none_or(|held| held.lifecycle == Lifecycle::Live)
            })
            .filter_map(|(&workspace, _)| {
                let (first, _) = tree(store, self, workspace).into_iter().find(|(id, _)| {
                    store
                        .sessions
                        .get(id)
                        .is_some_and(|session| session.depth == 0)
                })?;
                Some((workspace, first))
            })
            .collect();
        for (workspace, first) in arrived {
            let Some(draft) = self.drop_untouched(workspace) else {
                continue;
            };
            if let Some(tabs) = self.workspaces.get_mut(&workspace)
                && tabs.active == Some(TabKey::Draft(draft))
            {
                tabs.active = Some(TabKey::Session(first));
            }
        }
    }

    /// Every draft tab whose Session `store` now holds becomes its tab,
    /// open if the draft tab was, keeping what was typed meanwhile: the
    /// Session's summary may land before the daemon answers, or with no
    /// answer at all, and must never show as a tab of its own.
    pub(crate) fn adopt(&mut self, store: &Store) {
        let mut moved = Vec::new();
        for tabs in self.workspaces.values_mut() {
            for opening in &mut tabs.opening {
                let draft = opening.draft;
                if opening.adopted
                    || !store.sessions.contains_key(&opening.session)
                    || !tabs.drafts.contains(&draft)
                {
                    continue;
                }
                opening.adopted = true;
                tabs.drafts.retain(|kept| *kept != draft);
                tabs.branching.retain(|kept| *kept != draft);
                let (from, to) = (TabKey::Draft(draft), TabKey::Session(opening.session));
                if tabs.active == Some(from) {
                    tabs.active = Some(to);
                }
                moved.push((from, to));
            }
        }
        for (from, to) in moved {
            self.became.insert(from, to);
            if let Some((typed, why)) = self.unstored.remove(&from) {
                self.keep_unstored(to, typed, why);
            }
            self.move_echoes(from, to);
            let Some(typed) = self.drafts.remove(&from) else {
                continue;
            };
            if !typed.message.is_blank() && !self.drafts.contains_key(&to) {
                let draft = Draft {
                    message: typed.message,
                    cursor: typed.cursor,
                    ..Draft::default()
                };
                self.drafts.insert(to, draft);
            }
        }
    }

    /// The tab that was `tab` when something was asked for it: its
    /// Session's once a draft tab became it, else `tab`.
    pub(crate) fn holder(&self, tab: TabKey) -> TabKey {
        self.became.get(&tab).copied().unwrap_or(tab)
    }

    /// Keeps `typed`, which couldn't be stored for `why`, for the composer of
    /// `tab`'s holder. What an earlier failure left stays, in front, and a
    /// blank `typed` adds nothing to it.
    pub(crate) fn keep_unstored(&mut self, tab: TabKey, typed: Message, why: String) {
        let tab = self.holder(tab);
        let message = match self.unstored.remove(&tab) {
            Some((earlier, _)) if typed.is_blank() => earlier,
            Some((earlier, _)) => appended(earlier, typed),
            None => typed,
        };
        self.unstored.insert(tab, (message, why));
    }

    /// The daemon answered draft tab `draft`'s first message, which
    /// `opened` its Session or was refused. The tab the message belongs to
    /// now: the Session's once the draft tab became it, else the draft
    /// tab. A refused one keeps waiting until its draft tab became the
    /// Session's: the daemon may have recorded the Session before its
    /// start failed, and its summary may still be on its way.
    pub(crate) fn settle(&mut self, workspace: WorkspaceId, draft: u32, opened: bool) -> TabKey {
        let Some(tabs) = self.workspaces.get_mut(&workspace) else {
            return TabKey::Draft(draft);
        };
        let Some(at) = tabs
            .opening
            .iter()
            .position(|opening| opening.draft == draft)
        else {
            return TabKey::Draft(draft);
        };
        let opening = tabs.opening.get(at).copied();
        match opening {
            Some(opening) if opening.adopted => {
                tabs.opening.remove(at);
                TabKey::Session(opening.session)
            }
            _ => {
                if opened {
                    tabs.opening.remove(at);
                }
                TabKey::Draft(draft)
            }
        }
    }
}

/// `workspace`'s tabs in the strip's order: its Sessions that aren't
/// closed or closing in their delegation trees' order (each root by
/// `(rank, id)`, then its sub-agents; a sub-agent whose parent isn't open
/// stands as a root), then its draft tabs.
pub(crate) fn order(store: &Store, tabs: &ChatTabs, workspace: WorkspaceId) -> Vec<TabKey> {
    let drafts = tabs
        .workspaces
        .get(&workspace)
        .map(|tabs| tabs.drafts.as_slice())
        .unwrap_or_default();
    tree(store, tabs, workspace)
        .into_iter()
        .map(|(session, _)| TabKey::Session(session))
        .chain(drafts.iter().copied().map(TabKey::Draft))
        .collect()
}

/// The open Sessions of `workspace` in `store` as a preorder tree, with their
/// displayed depths after excluding the locally closing `tabs`.
pub(crate) fn tree(store: &Store, tabs: &ChatTabs, workspace: WorkspaceId) -> Vec<(SessionId, u8)> {
    let closing = tabs
        .workspaces
        .get(&workspace)
        .map(|tabs| tabs.closing.as_slice())
        .unwrap_or_default();
    let open: Vec<&SessionSummary> = store
        .sessions_of(workspace)
        .filter(|session| session.state != SessionState::Closed && !closing.contains(&session.id))
        .collect();
    in_trees(&open, |id| {
        store.sessions.get(&id).and_then(|summary| summary.parent)
    })
    .into_iter()
    .map(|(summary, depth)| (summary.id, depth))
    .collect()
}

/// For each tab of `order`, whether it is a sub-agent's, listed in the
/// group of the root before it: its parent (`parent_of`), or the nearest
/// ancestor above a closed one, is an earlier tab. A draft tab, a root and
/// a sub-agent with no open ancestor start a group of their own.
pub(crate) fn joins(
    order: &[TabKey],
    parent_of: impl Fn(SessionId) -> Option<SessionId>,
) -> Vec<bool> {
    let mut earlier = HashSet::new();
    order
        .iter()
        .map(|key| match key {
            TabKey::Session(session) => {
                let follows =
                    ancestors(parent_of(*session), &parent_of).any(|at| earlier.contains(&at));
                earlier.insert(*session);
                follows
            }
            TabKey::Draft(_) => false,
        })
        .collect()
}

/// For each tab, whether a group divider goes before it. `joins` says which
/// tabs join the group before them ([`joins`]); the first tab always starts
/// one. A divider goes between two adjacent groups when either has
/// sub-agents, so plain chats next to plain chats get none.
pub(crate) fn dividers(joins: &[bool]) -> Vec<bool> {
    let groups = groups(joins);
    (0..groups.len())
        .map(|at| {
            at.checked_sub(1)
                .and_then(|before| groups.get(before))
                .zip(groups.get(at))
                .is_some_and(|(before, after)| divides(*before, *after))
        })
        .collect()
}

/// A tab's group: the place of its first tab in the order, and whether
/// sub-agents are in it.
pub(crate) type Group = (usize, bool);

/// For each tab, its [`Group`], from [`joins`]: a tab that joins is in the
/// group before it, any other starts one.
pub(crate) fn groups(joins: &[bool]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::with_capacity(joins.len());
    for (at, joined) in joins.iter().enumerate() {
        let group = match groups.last() {
            Some(&(start, _)) if *joined => (start, true),
            _ => (at, false),
        };
        groups.push(group);
    }
    // A group has sub-agents if any tab of it joined: tell its first tabs.
    let with_sub_agents: HashSet<usize> = groups
        .iter()
        .filter(|(_, sub_agents)| *sub_agents)
        .map(|(start, _)| *start)
        .collect();
    groups
        .into_iter()
        .map(|(start, _)| (start, with_sub_agents.contains(&start)))
        .collect()
}

/// Whether a divider goes between a tab of group `before` and the next
/// shown tab, of group `after`: they are other groups, and either has
/// sub-agents. Tabs "N more" holds may lie between them.
pub(crate) const fn divides(before: Group, after: Group) -> bool {
    before.0 != after.0 && (before.1 || after.1)
}

/// How wide a tab of `kind` draws: a sub-agent's is its icon alone
/// ([`ICON_TAB`]) until it is the open one `active`, and every other tab
/// is as wide as its label, `label` px (`tab_width_for`).
pub(crate) const fn shown_width(kind: Kind, active: bool, label: f32) -> f32 {
    if active || matches!(kind, Kind::Chat) {
        label
    } else {
        ICON_TAB
    }
}

/// How much of the strip a tab takes: [`shown_width`] and, when a group
/// divider goes before it, [`DIVIDER_ROOM`]. What [`fit`] counts.
pub(crate) const fn slot_width(kind: Kind, active: bool, label: f32, divider: bool) -> f32 {
    shown_width(kind, active, label) + if divider { DIVIDER_ROOM } else { 0. }
}

/// Whether `state` is a Session working or waiting on the user: a plan waiting
/// for review still holds its turn for the tab strip. Returns the answer.
pub(crate) const fn is_working(state: &SessionState) -> bool {
    state.in_turn() || matches!(state, SessionState::AwaitingPlanReview)
}

/// Whether `summary`'s tab can be closed: a root's always (it asks first
/// when that loses something, [`close_loss`]), a sub-agent's only while it
/// isn't working: its parent steers it, and closing it mid-turn would cut
/// the parent's work off.
pub(crate) const fn closable(summary: &SessionSummary) -> bool {
    matches!(kind(summary), Kind::Chat) || !is_working(&summary.state)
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

/// The mark `summary`'s tab shows: [`mark`] of its state, except that a
/// Session whose Harness didn't start or resume (`problem`) shows Failed
/// once nothing works or waits on the user (phase 23).
pub(crate) fn summary_mark(summary: &SessionSummary, unread: bool) -> Mark {
    let mark = mark(summary.state, unread);
    match mark {
        Mark::Working | Mark::NeedsYou { .. } => mark,
        _ if summary.problem.is_some() => Mark::Failed {
            failure: TurnFailure::Other,
        },
        _ => mark,
    }
}

/// What `summary`'s mark says when it shows a start or resume problem:
/// `None` for any other mark, which `strings::sidebar::mark_name` words.
pub(crate) fn problem_said(summary: &SessionSummary) -> Option<&'static str> {
    summary
        .problem
        .as_ref()
        .filter(|_| matches!(summary_mark(summary, false), Mark::Failed { .. }))
        .map(|problem| crate::strings::chat::problems::problem_mark(problem.kind))
}

/// What `summary`'s Session says when it failed: a start or resume
/// problem's mark, else its failed turn's. `None` for a Session that
/// didn't fail, or whose turn the user stopped.
pub(crate) fn said(summary: &SessionSummary) -> Option<&'static str> {
    problem_said(summary).or(match summary.state {
        SessionState::Failed {
            failure: TurnFailure::Interrupted,
        } => None,
        SessionState::Failed { failure } => Some(crate::strings::chat::problems::mark(failure)),
        _ => None,
    })
}

/// The Session a Workspace's failed mark is about: the first of the
/// user's own (depth 0) in `sessions` that failed, its name and what it
/// said. `None` while none failed.
pub(crate) fn failed_session<'a>(
    sessions: impl IntoIterator<Item = &'a SessionSummary>,
) -> Option<(String, &'static str)> {
    sessions
        .into_iter()
        .filter(|summary| summary.depth == 0 && summary.state != SessionState::Closed)
        .find_map(|summary| {
            said(summary).map(|said| {
                (
                    crate::strings::chat::tabs::label(Some(summary)).to_owned(),
                    said,
                )
            })
        })
}

/// How wide a tab labelled `label` is, where nothing can measure it: its
/// label estimated at [`CHAR_WIDTH`] a column it takes, a wide letter two (`tab_width_for`).
#[expect(
    clippy::cast_precision_loss,
    reason = "a label's length is far below 2^23"
)]
pub(crate) fn tab_width(label: &str) -> f32 {
    tab_width_for(UnicodeWidthStr::width(label) as f32 * CHAR_WIDTH)
}

/// How wide a tab whose label is `label` px wide is: the label plus its
/// chrome, between [`TAB_MIN`] and [`TAB_MAX`], so a tab is as wide as
/// its title and no wider.
pub(crate) fn tab_width_for(label: f32) -> f32 {
    (TAB_CHROME + label).clamp(TAB_MIN, TAB_MAX)
}

/// The room "N more" keeps free: [`MORE_WIDTH`] for its label and chevron,
/// plus the marks of the chats it hides, which sit inside the button.
/// `marks` is the sum over every tab, an upper bound on the hidden ones that
/// holds at most a four-digit count and a goal glyph, so the controls never
/// overflow whichever tabs end up hidden.
pub(crate) fn more_room(marks: Option<Marks>) -> f32 {
    MORE_WIDTH + marks.map_or(0., Marks::width)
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
/// tab `active` in the strip; once they overflow, `more_room` (see
/// [`more_room`]) stays free for "N more".
pub(crate) fn fit(widths: &[f32], available: f32, active: Option<usize>, more_room: f32) -> Fit {
    if widths.iter().sum::<f32>() <= available {
        return Fit {
            shown: (0..widths.len()).collect(),
            more: Vec::new(),
        };
    }
    let budget = available - more_room;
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
/// waiting (`None` for a draft tab), `draft` written, tray included, and
/// what else it `held` unsent (a failed send, an attachment being stored).
/// Nothing when it is idle, empty and has nothing queued.
pub(crate) fn close_loss(
    state: Option<&SessionState>,
    queued: u32,
    draft: Option<&Message>,
    held: bool,
) -> Option<CloseLoss> {
    if state.is_some_and(is_working) {
        Some(CloseLoss::Turn)
    } else if queued > 0 {
        Some(CloseLoss::Queued(queued))
    } else if held || draft.is_some_and(|draft| !draft.is_blank()) {
        Some(CloseLoss::Text)
    } else {
        None
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod problem_marks {
    use ensemblr_client::{ProblemKind, SessionProblem, SessionState, SessionSummary};
    use ensemblr_core::activity::Mark;
    use ensemblr_core::failure::StartCause;
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};

    use super::{problem_said, summary_mark};

    /// A Session summary in `state`, carrying a start problem when
    /// `problem`, for the tab mark tests.
    fn summary(state: SessionState, problem: bool) -> SessionSummary {
        let mut summary = SessionSummary::new(
            SessionId::from_uuid(uuid::Uuid::from_u128(1)),
            WorkspaceId::from_uuid(uuid::Uuid::from_u128(2)),
            HarnessId::Codex,
            None,
            state,
        );
        summary.problem = problem.then_some(SessionProblem {
            kind: ProblemKind::StartFailed {
                cause: StartCause::NotSignedIn,
            },
            detail: None,
        });
        summary
    }

    #[test]
    fn a_start_problem_shows_failed_unless_the_session_works() {
        let failed =
            |summary: &SessionSummary| matches!(summary_mark(summary, false), Mark::Failed { .. });
        assert!(failed(&summary(SessionState::Idle, true)));
        assert!(!failed(&summary(SessionState::Idle, false)));
        assert!(!failed(&summary(SessionState::Running, true)));
        assert_eq!(
            problem_said(&summary(SessionState::Idle, true)),
            Some("Failed: not signed in")
        );
        assert_eq!(problem_said(&summary(SessionState::Running, true)), None);
        assert_eq!(problem_said(&summary(SessionState::Idle, false)), None);
    }
}
