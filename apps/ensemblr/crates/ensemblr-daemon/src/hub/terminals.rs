//! Each Workspace's dock in its detail (phase 9): the terminals' status
//! lines, kept like the files and the watch, and folded into its Activity,
//! where a script waiting at a password prompt is Needs you, and into its
//! summary's `running`, what its sidebar row says runs.

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{TerminalKind, TerminalState};
use ensemblr_protocol::{Dock, Running};

use super::Hub;

impl Hub {
    /// `workspace`'s dock as it is now. Its detail followers get it the
    /// next frame; its Activity folds in each terminal with a prompt as
    /// `NeedsYou::Password`, and its summary changes only when that does or
    /// when what runs in it does, never for a title or a scrolled row.
    pub(crate) fn put_dock(&self, workspace: WorkspaceId, dock: Dock) {
        self.change(|state| {
            let facts = state.workspaces.entry(workspace).or_default();
            if facts.dock == dock {
                return;
            }
            let summary = running(&facts.dock) != running(&dock);
            facts.dock = dock;
            if facts.lifecycle.is_some() {
                state.workspace_changed(workspace, summary);
            }
            state.refold(workspace);
        });
    }

    /// What runs in a Workspace's dock, for answers the lifecycle builds.
    pub(crate) fn running(&self, workspace: WorkspaceId) -> Vec<Running> {
        self.lock()
            .workspaces
            .get(&workspace)
            .map(|facts| running(&facts.dock))
            .unwrap_or_default()
    }
}

/// What runs in `dock`, in its order: each Run script that runs, and each
/// Shell running a program other than itself. Setup and ended terminals
/// count for nothing.
pub(super) fn running(dock: &Dock) -> Vec<Running> {
    dock.terminals
        .iter()
        .filter(|info| info.state == TerminalState::Running)
        .filter_map(|info| match &info.kind {
            TerminalKind::Setup => None,
            TerminalKind::Run { script } => Some(Running::RunScript {
                script: script.clone(),
                port: info.port,
            }),
            TerminalKind::Shell { ordinal } => info.command.clone().map(|command| Running::Shell {
                ordinal: *ordinal,
                command,
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState};
    use ensemblr_protocol::{Dock, Running, TerminalInfo};

    use super::running;

    fn info(kind: TerminalKind, state: TerminalState) -> TerminalInfo {
        TerminalInfo {
            id: TerminalId::from_uuid(uuid::Uuid::now_v7()),
            kind,
            state,
            title: Some("a title".to_owned()),
            prompt: None,
            port: None,
            restored: false,
            command: None,
            worktree: None,
        }
    }

    #[test]
    fn a_running_run_script_and_a_busy_shell_run_but_setup_and_idle_shells_dont() {
        let mut dev = info(
            TerminalKind::Run {
                script: "dev".to_owned(),
            },
            TerminalState::Running,
        );
        dev.port = Some(3000);
        let mut busy = info(TerminalKind::Shell { ordinal: 2 }, TerminalState::Running);
        busy.command = Some("bun".to_owned());
        let dock = Dock {
            terminals: vec![
                info(TerminalKind::Setup, TerminalState::Running),
                dev,
                info(TerminalKind::Shell { ordinal: 1 }, TerminalState::Running),
                busy,
            ],
            ..Dock::default()
        };
        assert_eq!(
            running(&dock),
            vec![
                Running::RunScript {
                    script: "dev".to_owned(),
                    port: Some(3000),
                },
                Running::Shell {
                    ordinal: 2,
                    command: "bun".to_owned(),
                },
            ],
        );
    }

    #[test]
    fn an_ended_run_script_runs_nothing() {
        let dock = Dock {
            terminals: vec![info(
                TerminalKind::Run {
                    script: "dev".to_owned(),
                },
                TerminalState::Exited {
                    code: Some(0),
                    signal: None,
                },
            )],
            ..Dock::default()
        };
        assert_eq!(running(&dock), Vec::new());
    }
}
