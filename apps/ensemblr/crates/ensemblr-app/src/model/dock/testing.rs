//! Docks for tests and snapshots: terminals with fixed ids, the scripts a
//! web project's `.ensemblr/settings.toml` declares.

use ensemblr_client::{Dock, TerminalInfo};
use ensemblr_core::WorkspaceId;
use ensemblr_core::settings::{RunIcon, RunScript, Scripts};
use ensemblr_core::terminal::{TerminalFont, TerminalId, TerminalKind, TerminalState};

use super::DockFacts;

/// Terminal `n`, by a fixed id.
pub(crate) fn terminal_id(n: u128) -> TerminalId {
    TerminalId::from_uuid(uuid::Uuid::from_u128(
        0x0192_f2a0_7c1e_7d3a_9b4e_0000_0000_0000 + n,
    ))
}

/// Terminal `n`, running `kind`.
pub(crate) fn terminal(n: u128, kind: TerminalKind) -> TerminalInfo {
    TerminalInfo {
        id: terminal_id(n),
        kind,
        state: TerminalState::Running,
        title: None,
        prompt: None,
        port: None,
        command: None,
        restored: false,
        worktree: None,
    }
}

/// `info`, ended with `code`.
pub(crate) fn exited(info: TerminalInfo, code: i32) -> TerminalInfo {
    TerminalInfo {
        state: TerminalState::Exited {
            code: Some(code),
            signal: None,
        },
        ..info
    }
}

/// A run script.
pub(crate) fn script(name: &str, icon: RunIcon, default: bool) -> RunScript {
    RunScript {
        name: name.to_owned(),
        command: format!("npm run {name}"),
        icon,
        default,
        available_in: None,
    }
}

/// A web project's scripts: a setup, a dev server (the default), Storybook
/// and the tests, one of them cloud only.
pub(crate) fn scripts() -> Scripts {
    Scripts {
        setup: Some("npm ci && npx prisma generate && npx prisma migrate deploy".to_owned()),
        archive: None,
        run: vec![
            script("dev-server", RunIcon::Globe, true),
            script("storybook", RunIcon::BookOpen, false),
            RunScript {
                available_in: Some(vec!["cloud".to_owned()]),
                ..script("e2e", RunIcon::TestTube, false)
            },
        ],
        run_mode: None,
        auto_run_after_setup: Some(true),
    }
}

/// The dock of `workspace` holding `terminals`, with [`scripts`].
pub(crate) fn facts(workspace: WorkspaceId, terminals: Vec<TerminalInfo>) -> DockFacts {
    DockFacts {
        workspace,
        dock: Dock {
            terminals,
            font: TerminalFont::default(),
        },
        scripts: scripts(),
        worktrees: Vec::new(),
        setup_asking: None,
    }
}
