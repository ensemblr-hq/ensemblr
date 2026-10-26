//! An in-memory Linear for the tests: accounts, each with its teams,
//! states and issues, and every write it was asked for.

use std::sync::Mutex;

use super::{Backend, Change, Issue, Metadata, Named, NewIssue, Trouble, WorkflowState};
use crate::state::lock;

/// One account's Linear.
#[derive(Debug, Clone, Default)]
pub(crate) struct Account {
    pub(crate) id: String,
    pub(crate) metadata: Metadata,
    pub(crate) issues: Vec<Issue>,
}

/// The double.
#[derive(Debug, Default)]
pub(crate) struct Double {
    pub(crate) accounts: Vec<Account>,
    /// What was written: `(op, account, issue or team)`.
    pub(crate) writes: Mutex<Vec<(String, String, String)>>,
}

impl Double {
    /// An account `id` with team `team` and its five usual states, and the
    /// issues `issues` (keys) in it, each in Todo.
    pub(crate) fn account(id: &str, team: &str, issues: &[&str]) -> Account {
        let state = |name: &str, kind: Option<&str>| WorkflowState {
            id: format!("{team}-{}", name.to_lowercase().replace(' ', "-")),
            name: name.to_owned(),
            kind: kind.map(str::to_owned),
            team_id: team.to_owned(),
        };
        Account {
            id: id.to_owned(),
            metadata: Metadata {
                states: vec![
                    state("Backlog", Some("backlog")),
                    state("Todo", Some("unstarted")),
                    state("In Progress", Some("started")),
                    state("In Review", Some("started")),
                    state("Done", Some("completed")),
                    state("Canceled", Some("canceled")),
                    state("Mystery", None),
                ],
                teams: vec![Named {
                    id: team.to_owned(),
                    name: team.to_uppercase(),
                }],
                viewer: Some(format!("{id}-me")),
                ..Metadata::default()
            },
            issues: issues
                .iter()
                .map(|key| Issue {
                    id: format!("{id}-{key}"),
                    identifier: (*key).to_owned(),
                    title: format!("Work on {key}"),
                    team_id: team.to_owned(),
                    state_id: format!("{team}-todo"),
                    state: Some("Todo".to_owned()),
                    account_id: id.to_owned(),
                    description: Some("What it is.".to_owned()),
                    ..Issue::default()
                })
                .collect(),
        }
    }

    fn of(&self, account: &str) -> Result<&Account, Trouble> {
        self.accounts
            .iter()
            .find(|held| held.id == account)
            .ok_or(Trouble::NotConnected)
    }

    fn wrote(&self, op: &str, account: &str, what: &str) {
        lock(&self.writes).push((op.to_owned(), account.to_owned(), what.to_owned()));
    }
}

impl Backend for Double {
    fn accounts(&self) -> Vec<String> {
        self.accounts
            .iter()
            .map(|account| account.id.clone())
            .collect()
    }

    fn issues(
        &self,
        account: &str,
        query: Option<&str>,
        team: Option<&str>,
    ) -> Result<Vec<Issue>, Trouble> {
        Ok(self
            .of(account)?
            .issues
            .iter()
            .filter(|issue| team.is_none_or(|team| issue.team_id == team))
            .filter(|issue| query.is_none_or(|query| issue.title.contains(query)))
            .cloned()
            .collect())
    }

    fn issue(&self, account: &str, issue: &str) -> Result<Option<Issue>, Trouble> {
        Ok(self
            .of(account)?
            .issues
            .iter()
            .find(|held| held.id == issue || held.identifier == issue)
            .cloned())
    }

    fn metadata(&self, account: &str) -> Result<Metadata, Trouble> {
        Ok(self.of(account)?.metadata.clone())
    }

    fn comment(&self, account: &str, issue: &str, _body: &str) -> Result<String, Trouble> {
        self.wrote("comment", account, issue);
        Ok(format!("comment-on-{issue}"))
    }

    fn create(&self, account: &str, new: &NewIssue) -> Result<Issue, Trouble> {
        self.wrote("create", account, &new.team_id);
        Ok(Issue {
            id: "new".to_owned(),
            identifier: "NEW-1".to_owned(),
            title: new.title.clone(),
            team_id: new.team_id.clone(),
            account_id: account.to_owned(),
            ..Issue::default()
        })
    }

    fn update(&self, account: &str, issue: &str, change: &Change) -> Result<Issue, Trouble> {
        self.wrote("update", account, issue);
        let mut updated = self.issue(account, issue)?.ok_or(Trouble::NotFound)?;
        if let Some(state) = &change.state_id {
            updated.state_id.clone_from(state);
        }
        Ok(updated)
    }
}
