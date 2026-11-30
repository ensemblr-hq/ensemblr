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
}

/// What an apply answer contributes beyond its returned plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppliedCutover {
    pub(crate) plan: CutoverPlan,
    pub(crate) projects: u32,
    pub(crate) workspaces: u32,
    pub(crate) sessions: u32,
}

/// The cutover review and the generation that owns its in-flight answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CutoverModel {
    stage: CutoverStage,
    plan: Option<CutoverPlan>,
    confirmed_root: Option<PathBuf>,
    failure: Option<String>,
    request: u64,
    applied: Option<(u32, u32, u32)>,
}

impl CutoverModel {
    pub(crate) const fn stage(&self) -> CutoverStage {
        self.stage
    }

    pub(crate) const fn plan(&self) -> Option<&CutoverPlan> {
        self.plan.as_ref()
    }

    pub(crate) fn reviewed_fingerprint(&self) -> Option<CutoverFingerprint> {
        (self.stage == CutoverStage::Ready)
            .then(|| self.plan.as_ref().map(|plan| plan.fingerprint))
            .flatten()
    }

    pub(crate) fn actionable(&self) -> bool {
        self.reviewed_fingerprint().is_some()
    }

    /// Why a non-empty reviewed plan can't run here: not a release build, or not
    /// connected; `None` when it can, or when there is nothing to run.
    pub(crate) fn held_back(&self, product: Product, connected: bool) -> Option<HeldBack> {
        if !self.actionable() || self.empty() {
            None
        } else if !product.is_release_build() {
            Some(HeldBack::NotRelease)
        } else if !connected {
            Some(HeldBack::NotConnected)
        } else {
            None
        }
    }

    /// Whether the connected Release daemon can apply the plan shown by this overlay.
    ///
    /// The overlay currently shows Workspace facts only. A plan with imports
    /// needs a review that shows their values before the app can apply it.
    pub(crate) fn can_apply(&self, product: Product, connected: bool) -> bool {
        product.is_release_build()
            && connected
            && self.actionable()
            && !self.empty()
            && self
                .plan()
                .is_some_and(|plan| plan.facts.config.imported.is_empty())
    }

    pub(crate) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub(crate) const fn applied(&self) -> Option<(u32, u32, u32)> {
        self.applied
    }

    pub(crate) fn empty(&self) -> bool {
        self.plan.as_ref().is_some_and(|plan| {
            plan.facts.projects.is_empty()
                && plan.facts.workspaces.is_empty()
                && plan.facts.sessions.is_empty()
                && plan.facts.skips.is_empty()
        })
    }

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
        self.confirmed_root = Some(root);
        self.request = self.request.wrapping_add(1);
        self.stage = CutoverStage::Scanning;
        self.plan = None;
        self.failure = None;
        self.applied = None;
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
            Err(CutoverProblem::Message(message)) => {
                self.stage = CutoverStage::Failed;
                self.failure = Some(message);
            }
        }
        true
    }

    /// Returns the apply request generation, the selected root and the fingerprint on screen.
    pub(crate) fn begin_apply(&mut self) -> Option<(u64, PathBuf, CutoverFingerprint)> {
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
        match result {
            Ok(applied) => {
                let counts = (applied.projects, applied.workspaces, applied.sessions);
                self.plan = Some(applied.plan);
                self.applied = Some(counts);
                self.stage = if counts == (0, 0, 0) {
                    CutoverStage::Repeated
                } else {
                    CutoverStage::Applied
                };
            }
            Err(CutoverProblem::LegacyRunning) => {
                self.stage = CutoverStage::BlockedRunning;
            }
            Err(CutoverProblem::Message(message)) => {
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
        let _ = writeln!(report, "Ensemblr 0.2 cutover plan");
        let _ = writeln!(report, "Fingerprint: {}", plan.fingerprint);
        let _ = writeln!(report, "Source: {}", places.source_root.as_str());
        let _ = writeln!(report, "Destination: {}", places.destination_root.as_str());
        for project in &plan.facts.projects {
            let _ = writeln!(
                report,
                "Project: {} | {} | {} -> {}",
                project.name,
                words::verdict_english(&project.verdict, ran),
                project.source.as_str(),
                project.destination.as_str()
            );
        }
        for workspace in &plan.facts.workspaces {
            let _ = writeln!(
                report,
                "Workspace: {}/{} | {} | {} -> {}",
                workspace.project,
                workspace.name,
                words::verdict_english(&workspace.verdict, ran),
                workspace.source.as_str(),
                workspace.destination.as_str()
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
                "Not moved: {} | {}",
                words::not_migrated_english(item.kind),
                words::observed_count_english(item.count)
            );
        }
        Some(report)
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

    fn plan() -> CutoverPlan {
        CutoverPlan::from_facts(CutoverFacts {
            places: CutoverPlaces {
                source_root: path("/home/p/Ensemblr"),
                source_config: path("/home/p/.config/ensemblr"),
                destination_root: path("/home/p/Ensemblr-release"),
                destination_config: path("/home/p/.config/ensemblr-release"),
                destination_data: path("/home/p/.local/share/ensemblr"),
            },
            root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
            config_digest: ConfigDigest::of(b"{}"),
            config: ensemblr_core::cutover::CutoverConfig::default(),
            projects: vec![CutoverProject {
                name: "concierge".to_owned(),
                source: path("/home/p/Ensemblr/repos/concierge"),
                destination: path("/home/p/Ensemblr-release/repos/concierge"),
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
                destination: path("/home/p/Ensemblr-release/workspaces/concierge/new-york"),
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

    #[test]
    fn the_copied_report_stays_english_in_another_language() {
        let _language = ensemblr_lang::serial();
        let report_in = |language| {
            ensemblr_lang::set(language);
            let mut model = CutoverModel::default();
            let request = model.begin_scan(PathBuf::from("/home/p/Ensemblr"));
            model.finish_scan(request, Ok(plan()));
            model.report().unwrap()
        };
        let english = report_in(ensemblr_lang::Language::English);
        assert_eq!(report_in(ensemblr_lang::Language::German), english);
    }

    /// Until the overlay renders imported values, it cannot approve them.
    #[test]
    fn apply_waits_for_an_overlay_that_shows_imported_config() {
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
        assert!(!model.can_apply(release, true));
    }

    #[test]
    fn apply_is_gated_to_a_connected_release_with_a_reviewed_nonempty_plan() {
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
