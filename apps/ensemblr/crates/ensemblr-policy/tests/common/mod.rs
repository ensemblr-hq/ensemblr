//! What the gate's integration tests share.

use std::path::Path;
use std::sync::LazyLock;

use ensemblr_core::HarnessId;
use ensemblr_core::connector::ConnectorRule;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::queue::QueueSettings;
use ensemblr_policy::{Moment, Role, Spelling};

/// The compute queue as a Machine has it unless its user says otherwise.
static QUEUE: LazyLock<QueueSettings> = LazyLock::new(QueueSettings::default);

/// A moment of a root Claude Code Session with the Connector rules `rules`
/// and no mode on.
pub(crate) fn moment(rules: &[ConnectorRule]) -> Moment<'_> {
    Moment {
        stopped: false,
        plan: false,
        afk: false,
        mode: PermissionMode::WorkspaceTrusted,
        role: Role::Root,
        harness: HarnessId::ClaudeCode,
        spelling: Spelling::Mcp,
        trusted: &[],
        queue: &QUEUE,
        linked: &[],
        worktree: Path::new("/home/u/proj"),
        root: None,
        memory_folder: None,
        connectors: rules,
        annotated: &[],
    }
}
