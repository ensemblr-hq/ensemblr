//! Plain data for reviewing and applying one Release cutover.

use std::fmt::Write as _;
use std::path::PathBuf;

use ensemblr_core::cutover::{CutoverFingerprint, CutoverPlan, CutoverVerdict};
use ensemblr_core::product::Product;

use crate::strings::cutover as words;

/// The stable state the screen renders.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum CutoverStage {
    /// The screen has not scanned yet.
    #[default]
    Idle,
    /// The suggested root awaits explicit confirmation.
    ChooseRoot,
    /// A dry run is in flight.
    Scanning,
    /// The reviewed plan may be applied.
    Ready,
    /// Apply is in flight.
    Applying,
    /// Ensemblr 0.2 is still running.
    BlockedRunning,
    /// Scan or apply failed locally.
    Failed,
    /// This request adopted at least one item.
    Applied,
    /// Apply safely found everything already present.
    Repeated,
}

/// Counts derived from the plan, never copied in from the view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CutoverCounts {
    pub(crate) projects: usize,
    pub(crate) workspaces: usize,
    pub(crate) sessions: usize,
    pub(crate) adopt: usize,
    pub(crate) already_present: usize,
    pub(crate) skipped: usize,
    pub(crate) not_migrated_known: u64,
    pub(crate) not_migrated_uncounted: usize,
}

/// A state-layer problem expressed without I/O types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CutoverProblem {
    LegacyRunning,
    Message(String),
    Interrupted(String),
}

/// What an apply answer contributes beyond its returned plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppliedCutover {
    pub(crate) plan: CutoverPlan,
    pub(crate) projects: u32,
    pub(crate) workspaces: u32,
    pub(crate) sessions: u32,
}

/// The separate confirmation for suppressing future review offers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum DeclineStage {
    #[default]
    Closed,
    Confirming,
    Saving,
}

/// The cutover review and the generation that owns its in-flight answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CutoverModel {
    stage: CutoverStage,
    plan: Option<CutoverPlan>,
    confirmed_root: Option<PathBuf>,
    root_fixed: bool,
    root: Option<PathBuf>,
    decline: DeclineStage,
    offer_token: Option<(String, PathBuf)>,
    failure: Option<String>,
    decline_failure: Option<String>,
    request: u64,
    applied: Option<(u32, u32, u32)>,
    interrupted: bool,
}

impl CutoverModel {
    /// The current stage for the review surface.
    pub(crate) const fn stage(&self) -> CutoverStage {
        self.stage
    }

    /// The plan last shown, if any.
    pub(crate) const fn plan(&self) -> Option<&CutoverPlan> {
        self.plan.as_ref()
    }

    /// The fingerprint that is eligible for explicit approval.
    pub(crate) fn reviewed_fingerprint(&self) -> Option<CutoverFingerprint> {
        (self.stage == CutoverStage::Ready)
            .then(|| self.plan.as_ref().map(|plan| plan.fingerprint))
            .flatten()
    }

    /// Whether the user has a reviewed plan eligible for approval.
    pub(crate) fn actionable(&self) -> bool {
        self.reviewed_fingerprint().is_some()
    }

    /// Why the current primary action is unavailable for this build or connection.
    pub(crate) fn held_back(&self, product: Product, connected: bool) -> Option<HeldBack> {
        if self.actionable() && !self.confirming_decline() && !product.is_release_build() {
            Some(HeldBack::NotRelease)
        } else if !connected
            && !self.mutating()
            && (self.confirming_decline()
                || matches!(
                    self.stage,
                    CutoverStage::ChooseRoot
                        | CutoverStage::Ready
                        | CutoverStage::Failed
                        | CutoverStage::BlockedRunning
                ))
        {
            Some(HeldBack::NotConnected)
        } else {
            None
        }
    }

    /// Whether `product` and the local connection allow explicit approval of this plan.
    pub(crate) fn can_apply(&self, product: Product, connected: bool) -> bool {
        product.is_release_build() && connected && self.actionable() && !self.confirming_decline()
    }

    /// The displayed folder and whether the environment fixes it.
    pub(crate) fn root(&self) -> Option<(&std::path::Path, bool)> {
        self.root.as_deref().map(|root| (root, self.root_fixed))
    }

    /// Shows `root` for confirmation, with an optional recovery message.
    pub(crate) fn choose_root(&mut self, root: PathBuf, fixed: bool, failure: Option<String>) {
        self.reset();
        self.stage = CutoverStage::ChooseRoot;
        self.root = Some(root);
        self.root_fixed = fixed;
        self.failure = failure;
    }

    /// Invalidates in-flight answers and clears the review while keeping its offer.
    pub(crate) fn reset(&mut self) {
        *self = Self {
            request: self.request.wrapping_add(1),
            offer_token: self.offer_token.take(),
            ..Self::default()
        };
    }

    /// Whether `request` still belongs to the current review.
    pub(crate) const fn current(&self, request: u64) -> bool {
        request == self.request
    }

    /// The generation of this review.
    pub(crate) const fn request(&self) -> u64 {
        self.request
    }

    /// Associates the daemon's offer `token` with its offered `root`.
    pub(crate) fn set_offer(&mut self, token: String, root: PathBuf) {
        self.offer_token = Some((token, root));
    }

    /// The visible review's token, pending acknowledgement.
    pub(crate) fn offer(&self) -> Option<&str> {
        self.offer_token.as_ref().map(|(token, _)| token.as_str())
    }

    /// The token for the displayed folder the user dismissed, if it is still attached.
    pub(crate) fn dismissed_offer(&self, dismissed: Option<&std::path::Path>) -> Option<&str> {
        self.offer_token
            .as_ref()
            .and_then(|(token, root)| (dismissed == Some(root.as_path())).then_some(token.as_str()))
    }

    /// Clears the acknowledged or refused `token` if it still belongs to the review.
    pub(crate) fn clear_offer(&mut self, token: &str) {
        if self.offer() == Some(token) {
            self.offer_token = None;
        }
    }

    /// Whether the separate permanent decline question is open.
    pub(crate) const fn confirming_decline(&self) -> bool {
        !matches!(self.decline, DeclineStage::Closed)
    }

    /// Whether permanent decline is in flight.
    pub(crate) const fn declining(&self) -> bool {
        matches!(self.decline, DeclineStage::Saving)
    }

    /// Whether Apply or permanent decline must finish before the review can be replaced.
    pub(crate) const fn mutating(&self) -> bool {
        self.declining() || matches!(self.stage, CutoverStage::Applying)
    }

    /// Opens or cancels the decline question via `open`, outside a pending mutation.
    pub(crate) fn confirm_decline(&mut self, open: bool) {
        if !self.mutating() {
            self.decline_failure = None;
            self.decline = if open {
                DeclineStage::Confirming
            } else {
                DeclineStage::Closed
            };
        }
    }

    /// Starts one explicitly confirmed decline and returns its generation.
    pub(crate) fn begin_decline(&mut self) -> Option<u64> {
        if self.decline != DeclineStage::Confirming {
            return None;
        }
        self.request = self.request.wrapping_add(1);
        self.decline = DeclineStage::Saving;
        self.decline_failure = None;
        Some(self.request)
    }

    /// Finishes the decline owned by `request` and exposes any failure.
    pub(crate) fn finish_decline(&mut self, request: u64, failure: Option<String>) -> bool {
        if !self.current(request) || !self.declining() {
            return false;
        }
        self.decline = DeclineStage::Confirming;
        self.decline_failure = failure;
        true
    }

    /// The error from saving the separate decline decision, if any.
    pub(crate) fn decline_failure(&self) -> Option<&str> {
        self.decline_failure.as_deref()
    }

    /// Whether a scan can retry the folder the user confirmed.
    pub(crate) const fn has_confirmed_root(&self) -> bool {
        self.confirmed_root.is_some()
    }

    /// Keeps the warning that a failed Apply may already have written some changes.
    pub(crate) const fn mark_interrupted(&mut self) {
        self.interrupted = true;
    }

    /// Shows a failure retrieving the suggested root.
    pub(crate) fn root_failed(&mut self, failure: String) {
        self.stage = CutoverStage::Failed;
        self.failure = Some(failure);
    }

    /// Whether Apply may have completed some of the plan's operations.
    pub(crate) const fn interrupted(&self) -> bool {
        self.interrupted
    }

    /// The daemon's refusal or a recovery message.
    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Projects, Workspaces and Sessions adopted by the request.
    pub(crate) const fn applied(&self) -> Option<(u32, u32, u32)> {
        self.applied
    }

    /// Whether the plan has no records or settings to adopt or list.
    pub(crate) fn empty(&self) -> bool {
        self.plan.as_ref().is_some_and(|plan| {
            plan.facts.projects.is_empty()
                && plan.facts.workspaces.is_empty()
                && plan.facts.sessions.is_empty()
                && plan.facts.skips.is_empty()
                && plan.facts.config.imported.is_empty()
                && plan.facts.config.kept.is_empty()
                && plan.facts.config.skipped.is_empty()
        })
    }

    /// Totals for the Project, Workspace and Session ledger and its outcomes.
    pub(crate) fn counts(&self) -> CutoverCounts {
        let Some(plan) = &self.plan else {
            return CutoverCounts::default();
        };
        let verdicts = plan
            .facts
            .projects
            .iter()
            .map(|item| &item.verdict)
            .chain(plan.facts.workspaces.iter().map(|item| &item.verdict))
            .chain(plan.facts.sessions.iter().map(|item| &item.verdict));
        let mut counts = CutoverCounts {
            projects: plan.facts.projects.len(),
            workspaces: plan.facts.workspaces.len(),
            sessions: plan.facts.sessions.len(),
            skipped: plan.facts.skips.len(),
            not_migrated_known: plan
                .facts
                .not_migrated
                .iter()
                .filter_map(|item| item.count)
                .sum(),
            not_migrated_uncounted: plan
                .facts
                .not_migrated
                .iter()
                .filter(|item| item.count.is_none())
                .count(),
            ..CutoverCounts::default()
        };
        for verdict in verdicts {
            match verdict {
                CutoverVerdict::Adopt => counts.adopt += 1,
                CutoverVerdict::AlreadyPresent => counts.already_present += 1,
                CutoverVerdict::Skip { .. } => counts.skipped += 1,
            }
        }
        counts
    }

    /// Scans the explicitly selected `root` and returns the request generation.
    pub(crate) fn begin_scan(&mut self, root: PathBuf) -> u64 {
        self.root = Some(root.clone());
        self.confirmed_root = Some(root);
        self.request = self.request.wrapping_add(1);
        self.stage = CutoverStage::Scanning;
        self.plan = None;
        self.failure = None;
        self.applied = None;
        self.interrupted = false;
        self.request
    }

    /// Applies a dry-run answer only when it belongs to the latest request.
    pub(crate) fn finish_scan(
        &mut self,
        request: u64,
        result: Result<CutoverPlan, CutoverProblem>,
    ) -> bool {
        if request != self.request || self.stage != CutoverStage::Scanning {
            return false;
        }
        match result {
            Ok(plan) => {
                self.plan = Some(plan);
                self.failure = None;
                self.stage = CutoverStage::Ready;
            }
            Err(CutoverProblem::LegacyRunning) => {
                self.stage = CutoverStage::BlockedRunning;
            }
            Err(CutoverProblem::Message(message) | CutoverProblem::Interrupted(message)) => {
                self.stage = CutoverStage::Failed;
                self.failure = Some(message);
            }
        }
        true
    }

    /// Returns the apply request generation, the selected root and the fingerprint on screen.
    pub(crate) fn begin_apply(&mut self) -> Option<(u64, PathBuf, CutoverFingerprint)> {
        if self.confirming_decline() {
            return None;
        }
        let fingerprint = self.reviewed_fingerprint()?;
        let root = self.confirmed_root.clone()?;
        self.request = self.request.wrapping_add(1);
        self.stage = CutoverStage::Applying;
        self.failure = None;
        Some((self.request, root, fingerprint))
    }

    /// Applies an answer only when it belongs to the latest request.
    pub(crate) fn finish_apply(
        &mut self,
        request: u64,
        result: Result<AppliedCutover, CutoverProblem>,
    ) -> bool {
        if request != self.request || self.stage != CutoverStage::Applying {
            return false;
        }
        self.interrupted = matches!(&result, Err(CutoverProblem::Interrupted(_)));
        match result {
            Ok(applied) => {
                let counts = (applied.projects, applied.workspaces, applied.sessions);
                self.plan = Some(applied.plan);
                self.applied = Some(counts);
                self.stage = if counts == (0, 0, 0)
                    && self
                        .plan()
                        .is_some_and(|plan| plan.facts.config.imported.is_empty())
                {
                    CutoverStage::Repeated
                } else {
                    CutoverStage::Applied
                };
            }
            Err(CutoverProblem::LegacyRunning) => {
                self.stage = CutoverStage::BlockedRunning;
            }
            Err(CutoverProblem::Message(message) | CutoverProblem::Interrupted(message)) => {
                self.stage = CutoverStage::Failed;
                self.failure = Some(message);
            }
        }
        true
    }

    /// Whether cutover ran, so rows and counts speak of what happened.
    pub(crate) fn ran(&self) -> bool {
        matches!(self.stage, CutoverStage::Applied | CutoverStage::Repeated)
    }

    /// A plain-text record of every reviewed item.
    pub(crate) fn report(&self) -> Option<String> {
        let plan = self.plan.as_ref()?;
        let ran = self.ran();
        let mut report = String::new();
        let places = &plan.facts.places;
        let _ = writeln!(report, "Ensemblr 0.2 review plan");
        let _ = writeln!(report, "Fingerprint: {}", plan.fingerprint);
        let _ = writeln!(report, "Root folder: {}", places.source_root.as_str());
        report_adoptions(&mut report, plan, ran);
        for skipped in &plan.facts.skips {
            let _ = writeln!(
                report,
                "Left behind: {} | {}",
                skipped.item.as_deref().unwrap_or("Unreadable item"),
                words::skip_english(&skipped.reason)
            );
        }
        for item in &plan.facts.not_migrated {
            let _ = writeln!(
                report,
                "Not carried over: {} | {}",
                words::not_migrated_english(item.kind),
                words::observed_count_english(item.count)
            );
        }
        report_config(&mut report, &plan.facts.config);
        Some(report)
    }
}

/// Adds the adoption decisions from `plan` to the English report.
fn report_adoptions(report: &mut String, plan: &CutoverPlan, ran: bool) {
    for project in &plan.facts.projects {
        let _ = writeln!(
            report,
            "Project: {} | {} | {}",
            project.name,
            words::verdict_english(&project.verdict, ran),
            project.source.as_str()
        );
    }
    for workspace in &plan.facts.workspaces {
        let _ = writeln!(
            report,
            "Workspace: {}/{} | {} | {}",
            workspace.project,
            workspace.name,
            words::verdict_english(&workspace.verdict, ran),
            workspace.source.as_str()
        );
    }
    for session in &plan.facts.sessions {
        let _ = writeln!(
            report,
            "Session: {}/{} | {} | {} | {}",
            session.project,
            session.workspace,
            words::harness_english(session.harness),
            session.harness_session,
            words::verdict_english(&session.verdict, ran)
        );
    }
}

/// Adds the reviewed settings paths, values and skip reasons to the English report.
fn report_config(report: &mut String, config: &ensemblr_core::cutover::CutoverConfig) {
    if config.shared {
        let _ = writeln!(report, "Your existing settings already apply.");
    }
    for entry in &config.imported {
        let _ = writeln!(report, "Config import: {} = {}", entry.pointer, entry.value);
    }
    for pointer in &config.kept {
        let _ = writeln!(report, "Config keep: {pointer}");
    }
    for entry in &config.skipped {
        let why = words::config_skip_english(entry.reason);
        let _ = writeln!(report, "Config skip: {} ({why})", entry.pointer);
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use ensemblr_core::HarnessId;
    use ensemblr_core::cutover::{
        ConfigDigest, CutoverFacts, CutoverNotMigrated, CutoverPath, CutoverPlaces, CutoverPlan,
        CutoverProject, CutoverSession, CutoverSkip, CutoverSkipReason, CutoverVerdict,
        CutoverWorkspace, NotMigratedKind,
    };
    use ensemblr_core::product::{PackageManager, Product, UpdatePolicy};

    use super::{CutoverModel, CutoverStage};

    fn path(value: &str) -> CutoverPath {
        CutoverPath::from_path(Path::new(value)).unwrap()
    }

    /// Builds the canonical plan used by the cutover model tests.
    fn plan() -> CutoverPlan {
        CutoverPlan::from_facts(CutoverFacts {
            places: CutoverPlaces {
                source_root: path("/home/p/Ensemblr"),
                source_config: path("/home/p/.config/ensemblr"),
                destination_root: path("/home/p/Ensemblr"),
                destination_config: path("/home/p/.config/ensemblr"),
                destination_data: path("/home/p/.local/share/ensemblr"),
            },
            root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
            config_digest: ConfigDigest::of(b"{}"),
            config: ensemblr_core::cutover::CutoverConfig::default(),
            projects: vec![CutoverProject {
                name: "concierge".to_owned(),
                source: path("/home/p/Ensemblr/repos/concierge"),
                destination: path("/home/p/Ensemblr/repos/concierge"),
                remote: Some("ensemblr-hq/ensemblr".to_owned()),
                branch: Some("master".to_owned()),
                head: Some("01234567".to_owned()),
                common_dir: path("/home/p/Ensemblr/repos/concierge/.git"),
                verdict: CutoverVerdict::AlreadyPresent,
            }],
            workspaces: vec![CutoverWorkspace {
                project: "concierge".to_owned(),
                name: "new-york".to_owned(),
                source: path("/home/p/Ensemblr/workspaces/concierge/new-york"),
                destination: path("/home/p/Ensemblr/workspaces/concierge/new-york"),
                branch: "psoldunov/the-new-ensemblr".to_owned(),
                head: "89abcdef".to_owned(),
                common_dir: path("/home/p/Ensemblr/repos/concierge/.git"),
                verdict: CutoverVerdict::Adopt,
            }],
            sessions: vec![CutoverSession {
                project: "concierge".to_owned(),
                workspace: "new-york".to_owned(),
                harness: HarnessId::ClaudeCode,
                harness_session: "session-17".to_owned(),
                verdict: CutoverVerdict::Adopt,
            }],
            skips: vec![CutoverSkip {
                item: Some("workspaces/old/broken".to_owned()),
                reason: CutoverSkipReason::BrokenWorktree,
            }],
            not_migrated: [
                NotMigratedKind::Board,
                NotMigratedKind::Pins,
                NotMigratedKind::ChatTabs,
                NotMigratedKind::UiPreferences,
            ]
            .into_iter()
            .map(|kind| CutoverNotMigrated {
                kind,
                count: (kind != NotMigratedKind::UiPreferences).then_some(1),
            })
            .collect(),
        })
        .unwrap()
    }

    #[test]
    fn a_review_counts_every_outcome_from_the_plan() {
        let mut model = CutoverModel::default();
        let request = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
        assert!(model.finish_scan(request, Ok(plan())));

        assert_eq!(model.stage(), CutoverStage::Ready);
        assert_eq!(model.counts().projects, 1);
        assert_eq!(model.counts().workspaces, 1);
        assert_eq!(model.counts().sessions, 1);
        assert_eq!(model.counts().adopt, 2);
        assert_eq!(model.counts().already_present, 1);
        assert_eq!(model.counts().skipped, 1);
        assert_eq!(model.counts().not_migrated_known, 3);
        assert_eq!(model.counts().not_migrated_uncounted, 1);
    }

    #[test]
    fn stale_answers_cannot_replace_the_reviewed_plan() {
        let mut model = CutoverModel::default();
        let stale = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
        let current = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));

        assert!(!model.finish_scan(stale, Ok(plan())));
        assert!(model.plan().is_none());
        assert!(model.finish_scan(current, Ok(plan())));
        assert_eq!(model.reviewed_fingerprint(), Some(plan().fingerprint));
    }

    #[test]
    fn apply_binds_the_confirmed_root_and_fingerprint_even_for_a_safe_repeat() {
        let mut model = CutoverModel::default();
        let confirmed_root = PathBuf::from("/home/p/Custom Root");
        let scan = model.begin_scan(confirmed_root.clone());
        let reviewed = plan();
        model.finish_scan(scan, Ok(reviewed.clone()));
        let (request, root, fingerprint) = model.begin_apply().unwrap();
        assert_eq!(root, confirmed_root);
        assert_eq!(fingerprint, reviewed.fingerprint);
        model.finish_apply(
            request,
            Ok(super::AppliedCutover {
                plan: reviewed,
                projects: 0,
                workspaces: 0,
                sessions: 0,
            }),
        );

        assert_eq!(model.stage(), CutoverStage::Repeated);
        assert!(!model.actionable());
    }

    #[test]
    fn the_report_names_the_fingerprint_and_every_omitted_category() {
        let mut model = CutoverModel::default();
        let request = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
        let reviewed = plan();
        let fingerprint = reviewed.fingerprint.to_string();
        model.finish_scan(request, Ok(reviewed));
        let report = model.report().unwrap();

        assert!(report.contains(&fingerprint));
        assert!(report.contains("Board columns and ordering"));
        assert!(report.contains("Pinned Workspaces"));
        assert!(report.contains("Open Chat tabs and their order"));
        assert!(report.contains("Window and interface preferences"));
        assert!(report.contains("Not counted in Ensemblr 0.2"));
        assert!(report.contains("workspaces/old/broken"));
    }

    /// The copied report preserves the safe preview value for a settings entry.
    #[test]
    fn the_report_preserves_redacted_settings() {
        let mut facts = plan().facts;
        facts
            .config
            .imported
            .push(ensemblr_core::cutover::CutoverConfigImport {
                pointer: "/environment".to_owned(),
                value: serde_json::json!({"TOKEN": "[redacted]"}),
            });
        let mut model = CutoverModel::default();
        let request = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
        assert!(model.finish_scan(request, Ok(CutoverPlan::from_facts(facts).unwrap())));
        assert!(
            model
                .report()
                .unwrap()
                .contains(r#"Config import: /environment = {"TOKEN":"[redacted]"}"#)
        );
    }

    /// Imported config can be applied once the review displays it.
    #[test]
    fn apply_accepts_a_plan_with_imported_config() {
        let release = Product {
            channel: ensemblr_core::product::Channel::Release,
            update_policy: UpdatePolicy::ManagedExternally(PackageManager::Nix),
        };
        let mut facts = plan().facts;
        facts
            .config
            .imported
            .push(ensemblr_core::cutover::CutoverConfigImport {
                pointer: "/repositoryDefaults/scripts/setup".to_owned(),
                value: serde_json::json!("setup"),
            });
        let mut model = CutoverModel::default();
        let request = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
        assert!(model.finish_scan(request, Ok(CutoverPlan::from_facts(facts).unwrap())));
        assert!(model.can_apply(release, true));
    }

    #[test]
    fn apply_is_gated_to_a_connected_release_with_a_reviewed_plan() {
        let mut model = CutoverModel::default();
        let release = Product {
            channel: ensemblr_core::product::Channel::Release,
            update_policy: UpdatePolicy::ManagedExternally(PackageManager::Nix),
        };
        assert!(!model.can_apply(release, true));
        let request = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
        assert!(model.finish_scan(request, Ok(plan())));
        assert!(model.can_apply(release, true));
        assert!(!model.can_apply(release, false));
        assert!(!model.can_apply(Product::development(), true));
    }
}

/// Why a reviewed plan waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeldBack {
    /// This build isn't a Release.
    NotRelease,
    /// The daemon isn't connected.
    NotConnected,
}
