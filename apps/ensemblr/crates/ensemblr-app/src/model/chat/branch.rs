//! A Session branch's tab, from the press to its summary (spec 6): a draft
//! tab opens in front at once, saying "Branching…", named for the id the
//! app gave the branch, so [`ChatTabs::adopt`] makes it the branch's tab
//! when the summary lands, however that races the daemon's answer. A
//! refused branch's tab goes and the tab it came from opens again.

use ensemblr_core::{SessionId, WorkspaceId};

use super::{ChatTabs, TabKey};

impl ChatTabs {
    /// Opens draft tab `draft` of `workspace`, in front, for the Session
    /// branch the app named `id`.
    pub(crate) fn branching(&mut self, workspace: WorkspaceId, draft: u32, id: SessionId) {
        let tabs = self.workspaces.entry(workspace).or_default();
        tabs.drafts.push(draft);
        tabs.branching.push(draft);
        tabs.active = Some(TabKey::Draft(draft));
        self.opening(workspace, draft, id);
    }

    /// Whether `workspace`'s draft tab `draft` stands for a branch on its
    /// way.
    pub(crate) fn is_branching(&self, workspace: WorkspaceId, draft: u32) -> bool {
        self.workspaces
            .get(&workspace)
            .is_some_and(|tabs| tabs.branching.contains(&draft))
    }

    /// The daemon opened the branch of draft tab `draft`: the tab is the
    /// branch's already, or becomes it when the summary lands.
    pub(crate) fn branch_opened(&mut self, workspace: WorkspaceId, draft: u32) {
        // Not settled as opened: an answer ahead of the summary keeps the
        // tab waiting to become the branch's.
        self.settle(workspace, draft, false);
    }

    /// The daemon refused the branch `id` of draft tab `draft`: the tab
    /// goes, and `back`'s, the tab it came from, opens again if the
    /// branch's was in front.
    pub(crate) fn branch_refused(
        &mut self,
        workspace: WorkspaceId,
        draft: u32,
        id: SessionId,
        back: SessionId,
    ) {
        let Some(tabs) = self.workspaces.get_mut(&workspace) else {
            return;
        };
        tabs.drafts.retain(|kept| *kept != draft);
        tabs.branching.retain(|kept| *kept != draft);
        tabs.opening.retain(|opening| opening.draft != draft);
        if matches!(tabs.active, Some(TabKey::Draft(open)) if open == draft)
            || tabs.active == Some(TabKey::Session(id))
        {
            tabs.active = Some(TabKey::Session(back));
        }
        self.drafts.remove(&TabKey::Draft(draft));
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
    use ensemblr_core::{HarnessId, SessionId};

    use super::super::{ChatTabs, TabKey};
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::workspace_id;

    fn session_id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn summary(n: u128) -> SessionSummary {
        SessionSummary::new(
            session_id(n),
            workspace_id(1),
            HarnessId::ClaudeCode,
            None,
            SessionState::Starting,
        )
    }

    #[test]
    fn a_branch_opens_its_tab_in_front_at_once() {
        let mut chat = ChatTabs::default();
        chat.branching(workspace_id(1), 7, session_id(2));
        let tabs = &chat.workspaces[&workspace_id(1)];
        assert_eq!(tabs.active, Some(TabKey::Draft(7)));
        assert!(chat.is_branching(workspace_id(1), 7));
    }

    #[test]
    fn the_branchs_summary_makes_the_tab_its_own() {
        let mut chat = ChatTabs::default();
        chat.branching(workspace_id(1), 7, session_id(2));
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(vec![summary(2)]));
        chat.adopt(&store);
        chat.branch_opened(workspace_id(1), 7);
        let tabs = &chat.workspaces[&workspace_id(1)];
        assert_eq!(tabs.active, Some(TabKey::Session(session_id(2))));
        assert!(!chat.is_branching(workspace_id(1), 7));
        assert!(
            tabs.drafts.is_empty() && tabs.opening.is_empty(),
            "{tabs:?}"
        );
    }

    #[test]
    fn an_answer_ahead_of_the_summary_keeps_the_tab_waiting_for_it() {
        let mut chat = ChatTabs::default();
        chat.branching(workspace_id(1), 7, session_id(2));
        chat.branch_opened(workspace_id(1), 7);
        let mut store = Store::default();
        store.apply(WorkspacesEvent::SessionsChanged(vec![summary(2)]));
        chat.adopt(&store);
        let tabs = &chat.workspaces[&workspace_id(1)];
        assert_eq!(tabs.active, Some(TabKey::Session(session_id(2))));
    }

    #[test]
    fn a_refused_branchs_tab_goes_and_its_source_opens_again() {
        let mut chat = ChatTabs::default();
        chat.branching(workspace_id(1), 7, session_id(2));
        chat.branch_refused(workspace_id(1), 7, session_id(2), session_id(1));
        let tabs = &chat.workspaces[&workspace_id(1)];
        assert_eq!(tabs.active, Some(TabKey::Session(session_id(1))));
        assert!(tabs.drafts.is_empty() && tabs.opening.is_empty() && tabs.branching.is_empty());
    }
}
