//! What a Project's pickups take, resolved for approved ones and for those being
//! turned on.

use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::{
    Action, Automation, links_fingerprint, repository_fingerprint,
};
use ensemblr_core::automation::state::Approval;
use ensemblr_core::integrations::{LinkTracker, PickedLinks};
use ensemblr_core::settings::RepoSettings;

use super::{
    Arc, BTreeMap, Connection, ProjectId, Ready, Shared, StoreError, approvals, lock, publish,
    runner, schedule, unresolved,
};
use crate::integrations::links;
use crate::integrations::trackers::{ready, source};

/// A pickup that is being turned on: until this goes, every refresh counts it,
/// so its domains are published before its approval is saved. What it leaves is
/// resolved again then, so a turn-on refused for any reason takes them back.
pub(crate) struct Candidate {
    shared: Arc<Shared>,
    of: (ProjectId, AutomationName),
}

impl Candidate {
    /// Counts `automation` of `project` in `shared` from now on.
    pub(crate) fn new(
        shared: &Arc<Shared>,
        project: ProjectId,
        automation: AutomationName,
    ) -> Self {
        let of = (project, automation);
        lock(&shared.automations.takes_candidates).push(of);
        Self {
            shared: Arc::clone(shared),
            of,
        }
    }
}

impl Drop for Candidate {
    /// Stops counting it and has its Project resolved again.
    fn drop(&mut self) {
        {
            let mut candidates = lock(&self.shared.automations.takes_candidates);
            if let Some(at) = candidates.iter().position(|of| *of == self.of) {
                candidates.swap_remove(at);
            }
        }
        schedule(&self.shared, self.of.0);
    }
}

/// What a reading of the trackers rests on besides them: the Issue links picked
/// here and the tracker accounts connected. A reading made on another one than
/// holds by now is discarded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Basis {
    links: [u8; 32],
    accounts: Vec<String>,
}

impl Basis {
    /// Reads that of `picked` and of the accounts `sql` has, so that a write can
    /// go by what holds as it commits. It takes no lock.
    ///
    /// # Errors
    ///
    /// When the accounts can't be read.
    pub(crate) fn read(sql: &Connection, picked: &[PickedLinks]) -> Result<Self, StoreError> {
        let mut query = sql.prepare(
            "SELECT id FROM linear_accounts UNION ALL SELECT id FROM kaneo_accounts ORDER BY 1",
        )?;
        let accounts = query.query_map([], |row| row.get(0))?;
        Ok(Self {
            links: links_fingerprint(picked),
            accounts: accounts.collect::<Result<_, _>>()?,
        })
    }
}

/// What decides a Project's domains besides its trackers. It is read before
/// they are asked and compared, under the change lock, before the write.
#[derive(PartialEq)]
struct Inputs {
    repository: Option<String>,
    declared: Option<Arc<BTreeMap<AutomationName, Automation>>>,
    settings: Option<Arc<RepoSettings>>,
    unread: Vec<LinkTracker>,
    enabled: BTreeMap<AutomationName, Approval>,
    picked: Vec<PickedLinks>,
    basis: Basis,
    candidates: Vec<AutomationName>,
}

impl Inputs {
    /// Reads those of `project` in `shared`.
    /// # Errors
    /// Returns a store error or refuses an unreadable repository key.
    fn of(shared: &Shared, project: ProjectId) -> Result<Self, StoreError> {
        let cached = shared.automations.cached(shared, project);
        let candidates = lock(&shared.automations.takes_candidates)
            .iter()
            .filter(|(of, _)| *of == project)
            .map(|(_, automation)| *automation)
            .collect();
        let enabled = approvals::enabled(&shared.state.store(), project)?;
        let picked = links::picked(shared, project);
        let basis = shared.state.store().read(|sql| Basis::read(sql, &picked))?;
        Ok(Self {
            repository: runner::repository(shared, project)
                .map_err(|_| StoreError::Refused("the repository key cannot be read"))?,
            declared: cached.declared,
            settings: cached.settings,
            unread: cached.unread_links,
            enabled,
            picked,
            basis,
            candidates,
        })
    }

    /// Whether a pickup that is on, or being turned on, takes issues. `forge` is
    /// the fingerprint of the repository its issues come from, once that was
    /// read, which an approval has to be for too.
    fn wanted(&self, forge: Option<[u8; 32]>) -> bool {
        let mut declared = self.declared.iter().flat_map(|declared| declared.iter());
        declared.any(|(name, automation)| {
            if !matches!(automation.action, Action::Pickup { .. }) {
                return false;
            }
            let mut fingerprint = automation.action.fingerprint(&self.picked);
            fingerprint.repository = forge;
            let approval = self.enabled.get(name);
            self.candidates.contains(name)
                || approval.is_some_and(|approval| approval.approves(fingerprint))
        })
    }

    /// Asks the trackers for the domains of `project`; none without a pickup that
    /// wants them.
    /// # Errors
    /// Refuses a Project that went.
    async fn domains(&self, shared: &Arc<Shared>, project: ProjectId) -> Result<Ready, StoreError> {
        if !self.wanted(None) {
            return Ok(Ready::default());
        }
        let root = links::root_of(shared, project)
            .map_err(|_| StoreError::Refused("the Project is no longer available"))?;
        let settings = self.settings.as_deref().cloned().unwrap_or_default();
        let links = links::Links::over(&self.picked, &settings, &self.unread);
        let reading = source::reading(shared, project, &root, &settings).await;
        if let Ok(read) = &reading {
            let name = read.as_ref().map(source::Reading::name);
            if !self.wanted(Some(repository_fingerprint(name.as_deref()))) {
                return Ok(Ready::default());
            }
        }
        Ok(ready::domains(shared, reading, &links).await)
    }
}

/// Resolves and publishes `project`'s pickup domains, even while starts are
/// held, from what holds when they are written.
/// Returns whether every tracker could be read; what one that couldn't had stays.
/// # Errors
/// Returns a store error or refuses a changed or unreadable repository key.
pub(crate) async fn refresh(shared: &Arc<Shared>, project: ProjectId) -> Result<bool, StoreError> {
    if shared.fleet.secret().is_none() {
        return Ok(true);
    }
    loop {
        let inputs = Inputs::of(shared, project)?;
        let found = inputs.domains(shared, project).await?;
        let repository = inputs.repository.clone();
        let current = || Ok(Inputs::of(shared, project)? == inputs);
        let published = publish(shared, project, repository, &found, current).await?;
        if published.is_some() {
            return Ok(!unresolved(&found.notices));
        }
    }
}
