//! Review and apply the one-time Release cutover.

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use clap::Args;
use ensemblr_client::{Client, CutoverResponse};
use ensemblr_core::cutover::{
    CutoverConfig, CutoverConfigSkipReason, CutoverNotMigrated, CutoverPlan, CutoverSkipReason,
    CutoverVerdict, NotMigratedKind,
};

use crate::render::visible;
use crate::{CliError, out};

/// Scan the legacy Release installation and optionally adopt it.
#[derive(Debug, Args)]
pub(crate) struct CutoverCommand {
    /// Print the plan without changing anything.
    #[arg(long)]
    dry_run: bool,
    /// Use this Ensemblr 0.2 root instead of the suggested one.
    #[arg(long, value_name = "PATH")]
    root: Option<PathBuf>,
}

/// Reviews the source selected by `command` through `client` and applies it after confirmation.
pub(crate) async fn run(client: &Client, command: CutoverCommand) -> Result<(), CliError> {
    let root = match command.root {
        Some(root) => root,
        None => match client.review_cutover(None).await? {
            CutoverResponse::ChooseRoot { suggested_root } => suggested_root,
            _ => return Err(CliError::UnexpectedCutoverAnswer),
        },
    };
    let plan = match client.review_cutover(Some(root.clone())).await? {
        CutoverResponse::Plan { plan } => plan,
        CutoverResponse::ChooseRoot { suggested_root } => return Err(choose_root(&suggested_root)),
        _ => return Err(CliError::UnexpectedCutoverAnswer),
    };
    out(&report(&plan))?;
    if command.dry_run {
        return Ok(());
    }
    eprint!(
        "Apply this plan from {}? Type yes to confirm the root and apply: ",
        visible(&root.display().to_string()),
    );
    io::stderr().flush().map_err(CliError::Input)?;
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(CliError::Input)?;
    if answer.trim() != "yes" {
        return out("Cutover canceled.\n");
    }
    match client.apply_cutover_review(root, plan.fingerprint).await? {
        CutoverResponse::Applied {
            adopted_projects,
            adopted_workspaces,
            adopted_sessions,
            ..
        } => out(&format!(
            "Adopted {adopted_projects} Projects, {adopted_workspaces} Workspaces and {adopted_sessions} Sessions.\n"
        )),
        CutoverResponse::ChooseRoot { suggested_root } => Err(choose_root(&suggested_root)),
        _ => Err(CliError::UnexpectedCutoverAnswer),
    }
}

/// Reports that `missing` could not be reviewed and asks for an existing root.
fn choose_root(missing: &Path) -> CliError {
    CliError::Failed(format!(
        "No Ensemblr 0.2 root exists at {}. Specify an existing root with --root PATH.",
        missing.display(),
    ))
}

/// Formats the cutover `plan` as a terminal-safe report.
fn report(plan: &CutoverPlan) -> String {
    let mut report = format!("Cutover plan {}\n", plan.fingerprint);
    report_config(&mut report, &plan.facts.config);
    let _ = writeln!(
        report,
        "Places: source_root={}; source_config={}; destination_root={}; destination_config={}; destination_data={}",
        visible(plan.facts.places.source_root.as_str()),
        visible(plan.facts.places.source_config.as_str()),
        visible(plan.facts.places.destination_root.as_str()),
        visible(plan.facts.places.destination_config.as_str()),
        visible(plan.facts.places.destination_data.as_str()),
    );
    let _ = writeln!(report, "Config digest: {}", plan.facts.config_digest);
    counts(
        &mut report,
        "Projects",
        plan.facts.projects.iter().map(|item| &item.verdict),
    );
    report.push_str("Project ledger:\n");
    for project in &plan.facts.projects {
        let _ = writeln!(
            report,
            "  {}: {}; source={}; destination={}; remote={}; branch={}; head={}; common_dir={}",
            visible(&project.name),
            verdict(&project.verdict),
            visible(project.source.as_str()),
            visible(project.destination.as_str()),
            visible(project.remote.as_deref().unwrap_or("<none>")),
            visible(project.branch.as_deref().unwrap_or("<detached>")),
            visible(project.head.as_deref().unwrap_or("<unborn>")),
            visible(project.common_dir.as_str()),
        );
    }
    report.push_str("Workspace ledger:\n");
    for workspace in &plan.facts.workspaces {
        let _ = writeln!(
            report,
            "  {}/{}: {}; source={}; destination={}; branch={}; head={}; common_dir={}",
            visible(&workspace.project),
            visible(&workspace.name),
            verdict(&workspace.verdict),
            visible(workspace.source.as_str()),
            visible(workspace.destination.as_str()),
            visible(&workspace.branch),
            visible(&workspace.head),
            visible(workspace.common_dir.as_str()),
        );
    }
    report.push_str("Session ledger:\n");
    for session in &plan.facts.sessions {
        let _ = writeln!(
            report,
            "  {}/{}: {}; harness={}; harness_session={}",
            visible(&session.project),
            visible(&session.workspace),
            verdict(&session.verdict),
            session.harness.word(),
            visible(&session.harness_session),
        );
    }
    counts(
        &mut report,
        "Workspaces",
        plan.facts.workspaces.iter().map(|item| &item.verdict),
    );
    counts(
        &mut report,
        "Sessions",
        plan.facts.sessions.iter().map(|item| &item.verdict),
    );
    if !plan.facts.skips.is_empty() {
        report.push_str("Skipped:\n");
        for skip in &plan.facts.skips {
            let item = skip.item.as_deref().unwrap_or("<unsafe path>");
            let _ = writeln!(report, "  {}: {}", visible(item), reason(&skip.reason));
        }
    }
    report.push_str("Not migrated:\n");
    for item in &plan.facts.not_migrated {
        report.push_str(&not_migrated(item));
    }
    report
}

/// Appends the imported values, kept pointers and skip reasons to the report.
fn report_config(report: &mut String, config: &CutoverConfig) {
    if config.shared {
        report.push_str("Your existing settings already apply through the shared config file.\n");
    }
    for entry in &config.imported {
        let _ = writeln!(
            report,
            "Config import: {} = {}",
            visible(&entry.pointer),
            visible(&entry.value.to_string()),
        );
    }
    for pointer in &config.kept {
        let _ = writeln!(report, "Config keep: {}", visible(pointer));
    }
    for entry in &config.skipped {
        let reason = match entry.reason {
            CutoverConfigSkipReason::Managed => "managed setting",
            CutoverConfigSkipReason::Invalid => "invalid value",
            CutoverConfigSkipReason::Conflict => "conflicts with the destination",
        };
        let _ = writeln!(
            report,
            "Config skip: {} ({reason})",
            visible(&entry.pointer)
        );
    }
}

fn verdict(verdict: &CutoverVerdict) -> String {
    match verdict {
        CutoverVerdict::Adopt => "adopt".to_owned(),
        CutoverVerdict::AlreadyPresent => "already present".to_owned(),
        CutoverVerdict::Skip { reason: why } => format!("skip: {}", reason(why)),
    }
}

fn counts<'a>(
    report: &mut String,
    label: &str,
    verdicts: impl Iterator<Item = &'a CutoverVerdict>,
) {
    let (mut adopt, mut present, mut skip) = (0_u64, 0_u64, 0_u64);
    for verdict in verdicts {
        match verdict {
            CutoverVerdict::Adopt => adopt = adopt.saturating_add(1),
            CutoverVerdict::AlreadyPresent => present = present.saturating_add(1),
            CutoverVerdict::Skip { .. } => skip = skip.saturating_add(1),
        }
    }
    let _ = writeln!(
        report,
        "{label}: {adopt} adopt, {present} already present, {skip} skip"
    );
}

fn reason(reason: &CutoverSkipReason) -> &'static str {
    match reason {
        CutoverSkipReason::UnsafePath { .. } => "unsafe path",
        CutoverSkipReason::Missing => "missing",
        CutoverSkipReason::NotDirectory => "not a directory",
        CutoverSkipReason::NotRepository => "not a Git repository",
        CutoverSkipReason::BrokenWorktree => "broken worktree",
        CutoverSkipReason::BranchCollision => "branch collision",
        CutoverSkipReason::SessionCollision => "Session collision",
        CutoverSkipReason::MalformedConfig => "malformed config",
    }
}

fn not_migrated(item: &CutoverNotMigrated) -> String {
    let name = match item.kind {
        NotMigratedKind::Board => "Board state",
        NotMigratedKind::Pins => "pins",
        NotMigratedKind::ChatTabs => "chat tabs",
        NotMigratedKind::UiPreferences => "UI preferences",
    };
    item.count.map_or_else(
        || format!("  {name}: not counted\n"),
        |count| format!("  {name}: {count}\n"),
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::HarnessId;
    use ensemblr_core::cutover::{
        ConfigDigest, CutoverConfig, CutoverConfigImport, CutoverConfigSkip,
        CutoverConfigSkipReason, CutoverFacts, CutoverNotMigrated, CutoverPath, CutoverPlaces,
        CutoverPlan, CutoverProject, CutoverSession, CutoverSkipReason, CutoverVerdict,
        CutoverWorkspace, NotMigratedKind,
    };

    #[test]
    fn report_names_the_reviewed_fingerprint_and_every_unsupported_category() {
        let path = |value: &str| CutoverPath::from_path(Path::new(value)).unwrap();
        let plan = CutoverPlan::from_facts(CutoverFacts {
            places: CutoverPlaces {
                source_root: path("/source"),
                source_config: path("/source-config"),
                destination_root: path("/destination"),
                destination_config: path("/destination-config"),
                destination_data: path("/destination-data"),
            },
            root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
            config_digest: ConfigDigest::of(b"{}"),
            config: CutoverConfig {
                imported: vec![CutoverConfigImport {
                    pointer: "/defaultBranch".to_owned(),
                    value: serde_json::json!("main"),
                }],
                kept: vec!["/defaultHarness".to_owned()],
                skipped: vec![CutoverConfigSkip {
                    pointer: "/lockedSetting".to_owned(),
                    reason: CutoverConfigSkipReason::Conflict,
                }],
                ..CutoverConfig::default()
            },
            projects: vec![CutoverProject {
                name: "alpha".to_owned(),
                source: path("/source/repos/alpha"),
                destination: path("/source/repos/alpha"),
                remote: Some("owner/alpha".to_owned()),
                branch: Some("main".to_owned()),
                head: Some("0123456789abcdef".to_owned()),
                common_dir: path("/source/repos/alpha/.git"),
                verdict: CutoverVerdict::Adopt,
            }],
            workspaces: vec![CutoverWorkspace {
                project: "alpha".to_owned(),
                name: "mozart".to_owned(),
                source: path("/source/workspaces/alpha/mozart"),
                destination: path("/source/workspaces/alpha/mozart"),
                branch: "feature".to_owned(),
                head: "fedcba9876543210".to_owned(),
                common_dir: path("/source/repos/alpha/.git"),
                verdict: CutoverVerdict::Skip {
                    reason: CutoverSkipReason::BranchCollision,
                },
            }],
            sessions: vec![CutoverSession {
                project: "alpha".to_owned(),
                workspace: "mozart".to_owned(),
                harness: HarnessId::ClaudeCode,
                harness_session: "session-123".to_owned(),
                verdict: CutoverVerdict::Skip {
                    reason: CutoverSkipReason::SessionCollision,
                },
            }],
            skips: Vec::new(),
            not_migrated: [
                NotMigratedKind::Board,
                NotMigratedKind::Pins,
                NotMigratedKind::ChatTabs,
                NotMigratedKind::UiPreferences,
            ]
            .into_iter()
            .map(|kind| CutoverNotMigrated { kind, count: None })
            .collect(),
        })
        .unwrap();

        let report = super::report(&plan);

        assert!(report.contains(&plan.fingerprint.to_string()));
        for category in ["Board state", "pins", "chat tabs", "UI preferences"] {
            assert!(report.contains(category));
        }
        let digest = plan.facts.config_digest.to_string();
        for fact in [
            "Config import: /defaultBranch = \"main\"",
            "Config keep: /defaultHarness",
            "Config skip: /lockedSetting (conflicts with the destination)",
            "/source-config",
            "/destination-config",
            "/destination-data",
            digest.as_str(),
            "/source/repos/alpha",
            "owner/alpha",
            "main",
            "0123456789abcdef",
            "/source/workspaces/alpha/mozart",
            "feature",
            "fedcba9876543210",
            "branch collision",
            "claude-code",
            "session-123",
            "Session collision",
        ] {
            assert!(report.contains(fact), "missing ledger fact {fact}");
        }
    }
}
