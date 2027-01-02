//! The dock as plain data (phase 9, Builder C): its tabs from a
//! Workspace's `Dock` (Setup, Run with the running or default script's
//! icon, then each Shell), each tab's icon and mark (running,
//! finished, failed, needs you, idle) and label, and the actions each
//! state offers: Set up scripts, Run setup script, Run, Open :PORT and
//! Stop (Ensemblr 0.2's UX conventions).

use std::net::Ipv6Addr;

use ensemblr_client::{Dock, TerminalInfo};
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::settings::{RunScript, Scripts};
use ensemblr_core::terminal::{TerminalId, TerminalKind, TerminalState, offered_locally};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{WorkspaceId, WorktreeId};
use serde::{Deserialize, Serialize};

use crate::model::open_remote::Remote;

/// The dock tab a Workspace had open, kept in the layout file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "tab", rename_all = "snake_case")]
pub(crate) enum DockTab {
    /// The setup script's output.
    Setup,
    /// The run scripts'.
    Run,
    /// A Shell.
    Terminal {
        /// Which.
        terminal: TerminalId,
    },
}

/// What the dock of the Workspace on screen shows, from its detail: the
/// terminals and their font, and the scripts its settings declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DockFacts {
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
    /// Its terminals and their font.
    pub(crate) dock: Dock,
    /// Its `[scripts]`.
    pub(crate) scripts: Scripts,
    /// Its Child worktrees' names, which a Shell's tab shows when the
    /// Shell runs in one.
    pub(crate) worktrees: Vec<(WorktreeId, String)>,
    /// The setup terminal that asks for a password, which the Setup tab shows
    /// until it is answered ([`DockFacts::asking_after`]).
    pub(crate) setup_asking: Option<TerminalId>,
}

/// The tab shown: one of [`DockTab`]'s, or the default Terminal tab
/// before its Shell has started, which starts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// Setup.
    Setup,
    /// Run.
    Run,
    /// A Shell.
    Terminal(TerminalId),
    /// The default Terminal tab, its Shell not started yet (phase 9 Q3).
    NewShell,
}

impl Shown {
    /// The tab the layout file keeps for it; none for a Shell yet to
    /// start.
    pub(crate) const fn kept(self) -> Option<DockTab> {
        match self {
            Self::Setup => Some(DockTab::Setup),
            Self::Run => Some(DockTab::Run),
            Self::Terminal(terminal) => Some(DockTab::Terminal { terminal }),
            Self::NewShell => None,
        }
    }
}

/// What a tab is called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Label {
    /// "Setup".
    Setup,
    /// "Run".
    Run,
    /// "Terminal", or "Terminal 2" and on: its place among the Shells,
    /// so the numbers close up when one closes.
    Shell(u16),
    /// The program a Shell runs in its foreground (`bun`, `vim`).
    Command(String),
}

/// One tab of the dock's bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tab {
    /// What it shows.
    pub(crate) shown: Shown,
    /// What it is called.
    pub(crate) label: Label,
    /// Its mark.
    pub(crate) mark: Mark,
    /// Its icon.
    pub(crate) icon: TabIcon,
    /// It has a close button: a Shell's.
    pub(crate) closes: bool,
    /// Its tooltip: the title a Shell's program set, when it set one.
    pub(crate) tip: Option<String>,
    /// The Child worktree's name a Shell runs in; `None` for the root.
    pub(crate) worktree: Option<String>,
}

/// What a tab's icon shows at rest: what the tab is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TabIcon {
    /// Setup's wrench.
    Setup,
    /// Run's triangle.
    Run,
    /// A Shell's terminal.
    Shell,
}

impl DockFacts {
    /// These facts, with the Setup tab on the script that asks for a password:
    /// `asked`, the one that did before, while it still does.
    pub(crate) fn asking_after(self, asked: Option<TerminalId>) -> Self {
        let setup_asking = waiting(setups(&self.dock), asked).map(|info| info.id);
        Self {
            setup_asking,
            ..self
        }
    }
}

/// The setup terminals of `dock`, the root's and each Child worktree's, oldest
/// first.
fn setups(dock: &Dock) -> impl DoubleEndedIterator<Item = &TerminalInfo> + Clone {
    dock.terminals
        .iter()
        .filter(|info| info.kind == TerminalKind::Setup)
}

/// The setup terminal the Setup tab shows: the one that asks for a password,
/// else the latest.
pub(crate) fn setup_terminal(facts: &DockFacts) -> Option<&TerminalInfo> {
    setups(&facts.dock)
        .find(|info| Some(info.id) == facts.setup_asking)
        .or_else(|| setups(&facts.dock).next_back())
}

/// The one of `terminals` that waits at a password prompt: `waited`, the one
/// that did before, while it still does, as the user may be typing its
/// password; else the first.
pub(crate) fn waiting<'a>(
    terminals: impl Iterator<Item = &'a TerminalInfo> + Clone,
    waited: Option<TerminalId>,
) -> Option<&'a TerminalInfo> {
    let mut prompts = terminals.filter(|info| info.prompt.is_some());
    prompts
        .clone()
        .find(|info| Some(info.id) == waited)
        .or_else(|| prompts.next())
}

/// The run terminal the Run tab shows: the one running, else the latest.
pub(crate) fn run_terminal(dock: &Dock) -> Option<&TerminalInfo> {
    let runs = || {
        dock.terminals
            .iter()
            .rev()
            .filter(|info| matches!(info.kind, TerminalKind::Run { .. }))
    };
    runs()
        .find(|info| info.state == TerminalState::Running)
        .or_else(|| runs().next())
}

/// The name of the script `info` runs, if it runs one.
pub(crate) fn script_of(info: &TerminalInfo) -> Option<&str> {
    match &info.kind {
        TerminalKind::Run { script } => Some(script),
        _ => None,
    }
}

/// The run script the Run tab is about: the one running or last run, else
/// the default.
pub(crate) fn current_script(facts: &DockFacts) -> Option<&RunScript> {
    let named = run_terminal(&facts.dock)
        .and_then(script_of)
        .and_then(|name| facts.scripts.run.iter().find(|script| script.name == name));
    named.or_else(|| facts.scripts.default_script())
}

/// The default script, when this Machine offers it.
pub(crate) fn default_offered(scripts: &Scripts) -> Option<&RunScript> {
    scripts
        .default_script()
        .filter(|script| offered_locally(script))
}

/// How many Shells `facts`' Workspace has, with the Workspace.
pub(crate) fn shells(facts: &DockFacts) -> (WorkspaceId, usize) {
    let count = facts
        .dock
        .terminals
        .iter()
        .filter(|info| info.kind.takes_input())
        .count();
    (facts.workspace, count)
}

/// Whether the dock went from `before` to `after` by losing the last Shell
/// of the same Workspace: closed from its tab, by a command or by `exit`.
/// The dock closes then, as it has nothing left to type into.
pub(crate) fn last_shell_closed(
    before: Option<(WorkspaceId, usize)>,
    after: Option<(WorkspaceId, usize)>,
) -> bool {
    matches!(
        (before, after),
        (Some((was, had)), Some((now, 0))) if was == now && had > 0
    )
}

/// Whether `info`'s process runs.
pub(crate) fn runs(info: &TerminalInfo) -> bool {
    info.state == TerminalState::Running
}

/// A terminal's mark: setup or a run script running works, waiting at a
/// prompt needs you, ended well is finished, ended badly failed; a Shell
/// that runs is idle, as it always does; never run is
/// idle. A dev server's spinner turns for hours, as the user asked, while the
/// dock is open: it shares the marks' synced 30 frames a second and redraws
/// the dock but not the terminal in it, a cached view (ADR 0108). A closed
/// dock's bar holds it still.
pub(crate) fn mark(info: Option<&TerminalInfo>) -> Mark {
    let Some(info) = info else {
        return Mark::Idle;
    };
    if info.prompt.is_some() {
        return Mark::NeedsYou {
            why: NeedsYou::Password,
        };
    }
    match info.state {
        TerminalState::Running
            if matches!(info.kind, TerminalKind::Setup | TerminalKind::Run { .. }) =>
        {
            Mark::Working
        }
        TerminalState::Running => Mark::Idle,
        TerminalState::Exited {
            code: Some(0),
            signal: None,
        } => Mark::Finished,
        TerminalState::Exited { code, .. } => Mark::Failed {
            failure: TurnFailure::Crash { exit: code },
        },
        TerminalState::Failed { .. } => Mark::Failed {
            failure: TurnFailure::Crash { exit: None },
        },
    }
}

/// The tabs of a dock whose detail hasn't come yet: Setup, Run and
/// Terminal, idle.
pub(crate) fn idle_tabs() -> Vec<Tab> {
    let tab = |shown, label, icon| Tab {
        shown,
        label,
        mark: Mark::Idle,
        icon,
        closes: false,
        tip: None,
        worktree: None,
    };
    vec![
        tab(Shown::Setup, Label::Setup, TabIcon::Setup),
        tab(Shown::Run, Label::Run, TabIcon::Run),
        tab(Shown::NewShell, Label::Shell(1), TabIcon::Shell),
    ]
}

/// Returns the dock's tabs for `facts`: Setup, Run, then each Shell as they
/// started, named for the program in its foreground or numbered by its place;
/// with no Shell, the default Terminal tab, which starts one when shown.
pub(crate) fn tabs(facts: &DockFacts) -> Vec<Tab> {
    let dock = &facts.dock;
    let mut tabs = vec![
        Tab {
            shown: Shown::Setup,
            label: Label::Setup,
            mark: mark(setup_terminal(facts)),
            icon: TabIcon::Setup,
            closes: false,
            tip: None,
            worktree: None,
        },
        Tab {
            shown: Shown::Run,
            label: Label::Run,
            mark: mark(run_terminal(dock)),
            icon: TabIcon::Run,
            closes: false,
            tip: None,
            worktree: None,
        },
    ];
    let shells = dock
        .terminals
        .iter()
        .filter(|info| matches!(info.kind, TerminalKind::Shell { .. }));
    tabs.extend(shells.zip(1..).map(|(info, number)| {
        Tab {
            shown: Shown::Terminal(info.id),
            label: info
                .command
                .clone()
                .map_or(Label::Shell(number), Label::Command),
            mark: mark(Some(info)),
            icon: TabIcon::Shell,
            closes: true,
            tip: info.title.clone().filter(|title| !title.trim().is_empty()),
            worktree: info.worktree.and_then(|id| {
                facts
                    .worktrees
                    .iter()
                    .find(|(child, _)| *child == id)
                    .map(|(_, name)| name.clone())
            }),
        }
    }));
    if !dock.terminals.iter().any(|info| info.kind.takes_input()) {
        tabs.push(Tab {
            shown: Shown::NewShell,
            label: Label::Shell(1),
            mark: Mark::Idle,
            icon: TabIcon::Shell,
            closes: false,
            tip: None,
            worktree: None,
        });
    }
    tabs
}

/// The tab the dock shows, from the one the layout kept: a Shell that is
/// gone falls back as if none was kept. With none, a setup that runs or
/// waits shows, else the first Shell, else the default Terminal tab.
pub(crate) fn shown(facts: &DockFacts, kept: Option<DockTab>) -> Shown {
    let exists = |terminal: TerminalId| facts.dock.terminals.iter().any(|info| info.id == terminal);
    match kept {
        Some(DockTab::Setup) => return Shown::Setup,
        Some(DockTab::Run) => return Shown::Run,
        Some(DockTab::Terminal { terminal }) if exists(terminal) => {
            return Shown::Terminal(terminal);
        }
        Some(DockTab::Terminal { .. }) | None => {}
    }
    let setup_busy = setup_terminal(facts).is_some_and(|info| runs(info) || info.prompt.is_some());
    if setup_busy {
        return Shown::Setup;
    }
    facts
        .dock
        .terminals
        .iter()
        .find(|info| info.kind.takes_input())
        .map_or(Shown::NewShell, |info| Shown::Terminal(info.id))
}

/// Returns the tab of `facts`'s bar one place from `from`, forward or back,
/// round the ends; a `from` the bar no longer has counts as Setup.
pub(crate) fn step(facts: &DockFacts, from: Shown, forward: bool) -> Shown {
    let order: Vec<Shown> = tabs(facts).iter().map(|tab| tab.shown).collect();
    let at = Some(from).filter(|from| order.contains(from));
    crate::model::step(&order, at.or(Some(Shown::Setup)), forward).unwrap_or(from)
}

/// The terminal a tab's pane shows, if it has one yet.
pub(crate) fn terminal_of(facts: &DockFacts, shown: Shown) -> Option<&TerminalInfo> {
    match shown {
        Shown::Setup => setup_terminal(facts),
        Shown::Run => run_terminal(&facts.dock),
        Shown::Terminal(terminal) => facts.dock.terminals.iter().find(|info| info.id == terminal),
        Shown::NewShell => None,
    }
}

/// What the Setup pane's header offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetupAction {
    /// No setup script: set one up (phase 15's Settings).
    SetUp,
    /// It hasn't run, or it ended: run it.
    Run,
    /// It runs: stop it.
    Stop,
}

/// The Setup pane's action.
pub(crate) fn setup_action(facts: &DockFacts) -> SetupAction {
    match setup_terminal(facts) {
        Some(info) if runs(info) => SetupAction::Stop,
        _ if facts.scripts.setup.is_none() => SetupAction::SetUp,
        _ => SetupAction::Run,
    }
}

/// What the Run pane's header offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunActions {
    /// No run scripts: set some up.
    SetUp,
    /// The script isn't running: run it, unless this Machine isn't
    /// offered it.
    Run {
        /// The script.
        script: RunScript,
    },
    /// It runs: open its port when it listens, restart or stop it.
    Running {
        /// The script.
        script: String,
        /// The port it listens on.
        port: Option<u16>,
    },
}

/// The Run pane's actions.
pub(crate) fn run_actions(facts: &DockFacts) -> RunActions {
    if let Some(info) = run_terminal(&facts.dock).filter(|info| runs(info)) {
        return RunActions::Running {
            script: script_of(info).unwrap_or_default().to_owned(),
            port: info.port,
        };
    }
    current_script(facts).map_or(RunActions::SetUp, |script| RunActions::Run {
        script: script.clone(),
    })
}

/// The port the run script listens on while it runs: the bar's Open
/// :PORT.
pub(crate) fn listening(facts: &DockFacts) -> Option<u16> {
    match run_actions(facts) {
        RunActions::Running { port, .. } => port,
        RunActions::SetUp | RunActions::Run { .. } => None,
    }
}

/// Returns the HTTP URL for `port` on the Machine described by `remote`.
/// Brackets IPv6 hosts and uses localhost for this Machine or an unknown host.
pub(crate) fn listening_address(remote: &Remote, port: u16) -> String {
    let host = match remote {
        Remote::Ssh(ssh) if ssh.host.parse::<Ipv6Addr>().is_ok() => format!("[{}]", ssh.host),
        Remote::Ssh(ssh) => ssh.host.clone(),
        Remote::Own | Remote::NoSsh => "localhost".to_owned(),
    };
    format!("http://{host}:{port}")
}

/// Whether `shown` is an empty Setup or Run pane, which says so and offers
/// Set up scripts under its message. `facts` has only the repository's own
/// scripts, so a Setup that ran from Settings' defaults still shows.
pub(crate) fn pane_offers_set_up(facts: &DockFacts, shown: Shown) -> bool {
    match shown {
        Shown::Setup => facts.scripts.setup.is_none() && setup_terminal(facts).is_none(),
        Shown::Run => matches!(run_actions(facts), RunActions::SetUp),
        Shown::Terminal(_) | Shown::NewShell => false,
    }
}

/// Whether the bar shows its run button: not as Set up scripts while an
/// open pane offers that already, so the dock shows the control once, in
/// one place.
pub(crate) fn bar_shows_run_button(facts: &DockFacts, shown: Shown, open: bool) -> bool {
    !(open && run_button(facts) == RunButton::SetUp && pane_offers_set_up(facts, shown))
}

/// What the bar's run button does: Run or Stop the default script
/// (`RunOrStopDefaultScript`), or set scripts up when there are none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RunButton {
    /// No run scripts: set some up.
    SetUp,
    /// Run the default script, else the first; `offered` is false when
    /// this Machine isn't offered the default, and the button is off.
    Run {
        /// The script.
        script: RunScript,
        /// This Machine may run it.
        offered: bool,
    },
    /// A script runs: stop it.
    Stop {
        /// Its name.
        script: String,
    },
}

/// The bar's run button.
pub(crate) fn run_button(facts: &DockFacts) -> RunButton {
    if let Some(info) = run_terminal(&facts.dock).filter(|info| runs(info)) {
        return RunButton::Stop {
            script: script_of(info).unwrap_or_default().to_owned(),
        };
    }
    let scripts = &facts.scripts;
    let script = scripts.default_script().or_else(|| scripts.run.first());
    script.map_or(RunButton::SetUp, |script| RunButton::Run {
        script: script.clone(),
        offered: default_offered(scripts).is_some(),
    })
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
