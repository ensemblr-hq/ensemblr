//! Where a Session's conversation stands for a branch (phase 6): the
//! point a Harness kept after a replay, and where each turn ended.

use ensemblr_core::events::WorkspaceEvent;

use super::Publisher;
use crate::workspaces;

impl Publisher {
    /// The Harness kept a prompt it replayed: the Session resumes from now
    /// on, and a branch at the first prompt since the last replay forks at
    /// `branch_point`.
    pub(super) fn kept(&mut self, branch_point: Option<String>) {
        let branch_point = branch_point.or_else(|| self.last_tail());
        let prompts = std::mem::take(&mut self.unkept);
        let point = prompts.first().copied().zip(branch_point);
        let first = !std::mem::replace(&mut self.resumable, true);
        let id = self.id;
        let stored = if !first && point.is_none() {
            Ok(())
        } else if first {
            let event = WorkspaceEvent::SessionResumable { session: id };
            workspaces::record(&self.shared, self.workspace, &event, |sql| {
                crate::sessions::branch::put_point(sql, id, point.as_ref())
            })
        } else {
            self.shared
                .state
                .store()
                .local(|sql| crate::sessions::branch::put_point(sql, id, point.as_ref()))
                .map_err(|error| workspaces::internal(&error))
        };
        if let Err(failure) = stored {
            tracing::warn!(session = %id, ?failure, "couldn't record that a Harness kept a prompt");
        }
    }

    /// Keeps where the conversation stood when a turn ended.
    pub(super) fn tail(&self, point: &str) {
        let tail = (crate::sessions::branch::TAIL, point.to_owned());
        let stored = self
            .shared
            .state
            .store()
            .local(|sql| crate::sessions::branch::put_point(sql, self.id, Some(&tail)));
        if let Err(error) = stored {
            tracing::warn!(session = %self.id, %error, "couldn't keep where a turn ended");
        }
    }

    /// Where the conversation stood when the last turn ended, as kept.
    fn last_tail(&self) -> Option<String> {
        let read = self
            .shared
            .state
            .store()
            .read(|sql| crate::sessions::branch::tail(sql, self.id));
        read.unwrap_or_else(|error| {
            tracing::warn!(session = %self.id, %error, "couldn't read where a turn ended");
            None
        })
    }
}
