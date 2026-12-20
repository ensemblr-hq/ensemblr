//! The Concierge's settings ops (rows 51–52, on phase 15's config
//! service), the retired memory row (50) and `checkPlanModeTool` (56): the verdict
//! phase 11's gate gives the same call on its permission path.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use ensemblr_control::args::workspace::{Args, CheckPlanModeTool, UpdateAppSettings};
use ensemblr_control::envelope::Code;
use ensemblr_control::{Envelope, Origin, OriginKind, Reply};
use ensemblr_core::HarnessId;
use ensemblr_core::config::patch::{ConfigChange, validate};
use ensemblr_core::config::spec::{AgentAccess, SettingId};
use ensemblr_harness::STOPPED;
use ensemblr_policy::{Call, Gate, Moment, Refusal, reason};
use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::SettingsFailure;
use serde_json::{Map, Value, json};

use crate::shared::Shared;

/// Routes the settings', the gate's and the retired ops: the
/// last of the router's areas, so it answers any op left.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Reply {
    match args {
        Args::RecallMemory(_) => Err(memory_retired()),
        Args::GetAppSettings(_) => Ok(app_settings(shared)),
        Args::UpdateAppSettings(args) => update_app_settings(shared, args).await,
        Args::CheckPlanModeTool(args) => Ok(check_plan_mode_tool(shared, origin, args)),
        // The other areas route the rest first.
        _ => Err(Envelope::new(
            Code::Internal,
            "Ensemblr routed this call nowhere. Retry once; if it fails again, tell the user.",
        )),
    }
}

/// The sections of `app` an agent reads and patches: not `concierge`,
/// since Ensemblr has no built-in Concierge any more (ADR 0112).
const SECTIONS: [&str; 6] = [
    "general",
    "models",
    "providers",
    "git",
    "appearance",
    "experimental",
];

/// Row 50, should a call get past the policy: retired for everyone.
pub(super) fn memory_retired() -> Envelope {
    Envelope::new(
        Code::DeniedScope,
        "Recalling memory is retired: what Ensemblr remembers about a Project is the \
         Concierge's Project Memory now. Work from the workspace and its files instead.",
    )
}

/// `get_app_settings`: the editable sections of `app`, as resolved now.
pub(super) fn app_settings(shared: &Shared) -> Value {
    sections(shared, &SECTIONS)
}

/// `sections` of `app` as resolved now, each key an agent may read.
fn sections(shared: &Shared, sections: &[&str]) -> Value {
    let mut out: BTreeMap<&str, Map<String, Value>> = BTreeMap::new();
    for setting in crate::user_config::resolved(shared) {
        let readable = setting
            .id
            .spec()
            .is_some_and(|spec| spec.agent != AgentAccess::None);
        let mut segments = setting.id.segments();
        let (Some("app"), Some(section), Some(leaf), None) = (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ) else {
            continue;
        };
        if readable && sections.contains(&section) {
            out.entry(section)
                .or_default()
                .insert(leaf.to_owned(), setting.value);
        }
    }
    json!(out)
}

/// `update_app_settings` (the Concierge's; the user confirmed it): a patch
/// of the editable sections, all or nothing → the sections it touched, as
/// saved.
pub(super) async fn update_app_settings(shared: &Arc<Shared>, args: &UpdateAppSettings) -> Reply {
    let validated = validated_update_app_settings(args)?;
    crate::user_config::patch_as_agent(shared, validated.changes)
        .await
        .map_err(|failure| settings_failed(&failure))?;
    Ok(sections(shared, &validated.touched))
}

/// A settings patch checked without reading or writing daemon state.
struct ValidatedAppSettings {
    changes: Vec<ConfigChange>,
    touched: Vec<&'static str>,
}

/// Checks every nested key, its agent access and each non-null value.
/// Both the Bridge's permit and the eventual write use this exact check.
///
/// # Errors
///
/// `invalid-args` for an unknown, non-agent-writable or invalid setting.
pub(crate) fn validate_update_app_settings(args: &UpdateAppSettings) -> Result<(), Envelope> {
    validated_update_app_settings(args).map(drop)
}

fn validated_update_app_settings(
    args: &UpdateAppSettings,
) -> Result<ValidatedAppSettings, Envelope> {
    let patched = [
        ("general", &args.general),
        ("models", &args.models),
        ("providers", &args.providers),
        ("git", &args.git),
        ("appearance", &args.appearance),
        ("experimental", &args.experimental),
    ];
    let mut changes = Vec::new();
    let mut touched = Vec::new();
    for (section, patch) in patched {
        let Some(patch) = patch else { continue };
        touched.push(section);
        for (leaf, value) in patch {
            let key = format!("app.{section}.{leaf}");
            let Some(id) = SettingId::from_key(&key) else {
                return Err(Envelope::new(
                    Code::InvalidArgs,
                    format!(
                        "`{key}` isn't a setting. Read the settings first and patch only keys \
                         they show."
                    ),
                ));
            };
            let writable = id
                .spec()
                .is_some_and(|spec| spec.agent == AgentAccess::ReadWrite);
            if !writable {
                return Err(settings_failed(&Failure::Settings(
                    SettingsFailure::SettingNotWritable { id },
                )));
            }
            let value = (!value.is_null()).then(|| value.clone());
            if let Some(value) = &value {
                validate(id, value).map_err(|problem| {
                    settings_failed(&Failure::Settings(SettingsFailure::InvalidSetting {
                        id,
                        problem: Box::new(problem),
                    }))
                })?;
            }
            changes.push(ConfigChange { id, value });
        }
    }
    Ok(ValidatedAppSettings { changes, touched })
}

fn settings_failed(failure: &Failure) -> Envelope {
    let (code, error) = match failure {
        Failure::Settings(SettingsFailure::SettingNotWritable { id }) => (
            Code::InvalidArgs,
            format!(
                "`{}` is the user's to change, not an agent's. Leave it out.",
                id.key()
            ),
        ),
        Failure::Settings(SettingsFailure::InvalidSetting { id, problem }) => (
            Code::InvalidArgs,
            format!("`{}` can't take that value: {problem}.", id.key()),
        ),
        Failure::Settings(SettingsFailure::SettingLocked { id }) => (
            Code::DeniedPermission,
            format!(
                "`{}` is locked by a managed setting, so nobody here can change it.",
                id.key()
            ),
        ),
        Failure::Settings(SettingsFailure::ConfigChangedOnDisk) => (
            Code::Conflict,
            "config.json kept changing while Ensemblr wrote it, so nothing was saved. Try \
             again."
                .to_owned(),
        ),
        Failure::SettingsUnparseable { .. } => (
            Code::Conflict,
            "config.json doesn't parse, so Ensemblr won't write to it. Ask the user to fix the \
             file."
                .to_owned(),
        ),
        failure => {
            tracing::warn!(%failure, "an agent's settings patch failed");
            (
                Code::Internal,
                "Ensemblr couldn't save the settings. Retry once; if it fails again, tell the user."
                    .to_owned(),
            )
        }
    };
    Envelope::new(code, error)
}

/// `checkPlanModeTool`: whether `tool` (with `command`, for a shell tool)
/// would pass the gate for the caller now: Plan Mode, the Permission
/// mode's classifier, AFK and the compute queue, in the gate's order. It
/// fails closed: a caller whose moment can't be read is refused. A user's
/// Stop is the Session actor's state, which this doesn't read, so while one
/// holds it can allow a call the gate refuses (ADR 0247).
pub(super) fn check_plan_mode_tool(
    shared: &Shared,
    origin: &Origin,
    args: &CheckPlanModeTool,
) -> Value {
    let input = args
        .command
        .as_ref()
        .map_or_else(|| json!({}), |command| json!({ "command": command }));
    let call = Call {
        tool: &args.tool,
        input: &input,
        sub_agent: false,
    };
    let worktree = origin
        .workspace
        .and_then(|workspace| crate::workspaces::live_worktree(shared, workspace).ok())
        .unwrap_or_default();
    let gate = match origin.kind {
        OriginKind::Session { session, .. } => shared.agent.modes.facts(session).map_or_else(
            || Gate::Refuse(Refusal::unreachable()),
            |facts| {
                let moment = Moment {
                    stopped: false,
                    plan: facts.modes.plan,
                    afk: facts.modes.afk,
                    mode: facts.mode,
                    role: origin.role(),
                    harness: facts.harness,
                    spelling: origin.spelling,
                    trusted: &facts.trusted,
                    queue: shared.agent.queue.ops_served().then_some(&facts.queue),
                    linked: &facts.linked,
                    worktree: &worktree,
                    root: None,
                    connectors: &facts.connectors,
                    annotated: &facts.annotated,
                };
                ensemblr_policy::gate(&moment, &call)
            },
        ),
        OriginKind::Terminal { .. }
        | OriginKind::Concierge { .. }
        | OriginKind::Bridge
        | OriginKind::Automation { .. } => unattended(shared, origin, &call, &worktree),
    };
    match gate {
        Gate::Pass => json!({ "allowed": true }),
        Gate::SubmitPlan { .. } => json!({
            "allowed": true,
            "reason": "It submits the plan, which ends the turn.",
        }),
        Gate::Refuse(refusal) => json!({
            "allowed": false,
            "reason": refusal.message,
        }),
        Gate::Stopped => json!({
            "allowed": false,
            "reason": STOPPED,
        }),
        Gate::AskFirst { server } => json!({
            "allowed": true,
            "reason": format!("The user set `{server}` to Ask first, so they approve each call."),
        }),
    }
}

/// The gate for a caller with no Session's modes: no Plan Mode, no AFK,
/// its Workspace's Permission mode, no trust list.
fn unattended(shared: &Shared, origin: &Origin, call: &Call<'_>, worktree: &Path) -> Gate {
    let mode = origin.workspace.and_then(|workspace| {
        let records = shared.state.records();
        records
            .workspaces
            .get(&workspace)
            .map(|entry| crate::sessions::mode_of(shared, &records, entry))
    });
    let Some(mode) = mode else {
        return Gate::Refuse(Refusal {
            code: ensemblr_core::permission::RefuseReason::Unreachable,
            message: reason::UNREACHABLE.to_owned(),
        });
    };
    let queue = shared.state.user_config().policy.compute_queue;
    let moment = Moment {
        stopped: false,
        plan: false,
        afk: false,
        mode,
        role: origin.role(),
        harness: HarnessId::ClaudeCode,
        spelling: origin.spelling,
        trusted: &[],
        queue: shared.agent.queue.ops_served().then_some(&queue),
        linked: &[],
        worktree,
        root: None,
        connectors: &[],
        annotated: &[],
    };
    ensemblr_policy::gate(&moment, call)
}

#[cfg(test)]
mod validation_tests {
    use ensemblr_control::Code;
    use ensemblr_control::args::workspace::UpdateAppSettings;
    use serde_json::{Map, Value, json};

    use super::validate_update_app_settings;

    fn empty() -> UpdateAppSettings {
        UpdateAppSettings {
            general: None,
            models: None,
            providers: None,
            git: None,
            appearance: None,
            concierge: None,
            experimental: None,
        }
    }

    fn object(value: &Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    fn assert_refused(args: &UpdateAppSettings, reason: &str) {
        let refused = validate_update_app_settings(args).unwrap_err();
        assert_eq!(refused.code, Code::InvalidArgs);
        assert!(refused.error.contains(reason), "{refused:?}");
    }

    #[test]
    fn validation_rejects_wrong_types_and_values() {
        for args in [
            UpdateAppSettings {
                general: Some(object(&json!({"desktopNotifications": "yes"}))),
                ..empty()
            },
            UpdateAppSettings {
                appearance: Some(object(&json!({"theme": "ultraviolet"}))),
                ..empty()
            },
        ] {
            let refused = validate_update_app_settings(&args).unwrap_err();
            assert_eq!(refused.code, Code::InvalidArgs);
        }
    }

    #[test]
    fn validation_rejects_unknown_and_user_owned_settings() {
        let cases = [
            (
                UpdateAppSettings {
                    git: Some(object(&json!({"glow": true}))),
                    ..empty()
                },
                "app.git.glow",
            ),
            (
                UpdateAppSettings {
                    providers: Some(object(&json!({"piReadOnlyTools": []}))),
                    ..empty()
                },
                "user's to change",
            ),
        ];
        for (args, reason) in cases {
            assert_refused(&args, reason);
        }
    }
}
