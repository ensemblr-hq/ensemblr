use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::settings::{RunIcon, Scripts};
use ensemblr_core::terminal::{SpawnFailure, TerminalKind, TerminalState};
use ensemblr_core::timeline::TurnFailure;

use super::testing::{exited, facts, script, terminal, terminal_id};
use super::{
    DockTab, Label, RunActions, RunButton, SetupAction, Shown, TabIcon, bar_shows_run_button, mark,
    pane_offers_set_up, run_actions, run_button, setup_action, shown, step, tabs,
};
use crate::model::workspaces::testing::workspace_id;

fn run(n: u128, name: &str) -> ensemblr_client::TerminalInfo {
    terminal(
        n,
        TerminalKind::Run {
            script: name.to_owned(),
        },
    )
}

#[test]
fn only_losing_the_last_shell_of_the_same_workspace_closes_the_dock() {
    use super::{last_shell_closed, shells};
    let (one, two) = (workspace_id(1), workspace_id(2));
    let shell = |n| terminal(n, TerminalKind::Shell { ordinal: 1 });
    let with_shell = shells(&facts(one, vec![shell(3)]));
    let run_only = shells(&facts(one, vec![run(4, "dev")]));
    assert_eq!(with_shell, (one, 1));
    assert_eq!(run_only, (one, 0));
    assert!(last_shell_closed(Some(with_shell), Some(run_only)));
    // One Shell of two closing leaves the dock open.
    assert!(!last_shell_closed(Some((one, 2)), Some((one, 1))));
    // Switching to a Workspace with no Shell, or the first detail arriving.
    assert!(!last_shell_closed(Some(with_shell), Some((two, 0))));
    assert!(!last_shell_closed(None, Some(run_only)));
    // A Workspace that never had one.
    assert!(!last_shell_closed(Some(run_only), Some(run_only)));
}

#[test]
fn of_two_setup_scripts_the_tab_shows_the_one_that_waits_for_a_password() {
    let mut root = terminal(1, TerminalKind::Setup);
    let mut child = terminal(2, TerminalKind::Setup);
    let both = facts(workspace_id(1), vec![root.clone(), child.clone()]);
    assert_eq!(super::setup_terminal(&both), Some(&child));

    root.prompt = Some("Password:".to_owned());
    let asks = facts(workspace_id(1), vec![root.clone(), child.clone()]).asking_after(None);
    assert_eq!(super::setup_terminal(&asks), Some(&root));

    child.prompt = Some("Password:".to_owned());
    let both_ask = facts(workspace_id(1), vec![root, child.clone()]).asking_after(Some(child.id));
    assert_eq!(super::setup_terminal(&both_ask), Some(&child));
}

#[test]
fn a_second_prompt_waits_while_the_first_is_being_answered() {
    let mut setup = terminal(1, TerminalKind::Setup);
    let mut dev = run(2, "dev");
    dev.prompt = Some("Password:".to_owned());
    assert_eq!(super::waiting([&setup, &dev].into_iter(), None), Some(&dev));

    setup.prompt = Some("Password:".to_owned());
    let kept = super::waiting([&setup, &dev].into_iter(), Some(dev.id));
    assert_eq!(kept, Some(&dev));

    dev.prompt = None;
    let next = super::waiting([&setup, &dev].into_iter(), Some(dev.id));
    assert_eq!(next, Some(&setup));
}

#[test]
fn a_fresh_dock_has_setup_run_and_a_terminal_yet_to_start() {
    let dock = facts(workspace_id(1), Vec::new());
    let shown: Vec<Shown> = tabs(&dock).iter().map(|tab| tab.shown).collect();
    assert_eq!(shown, [Shown::Setup, Shown::Run, Shown::NewShell]);
    assert_eq!(tabs(&dock)[1].icon, TabIcon::Run);
    assert_eq!(super::shown(&dock, None), Shown::NewShell);
}

#[test]
fn shells_follow_setup_and_run_named_for_what_runs_in_front_and_close() {
    let mut editing = terminal(4, TerminalKind::Shell { ordinal: 2 });
    editing.command = Some("vim".to_owned());
    editing.title = Some("vim pricing.tsx".to_owned());
    let dock = facts(
        workspace_id(1),
        vec![
            terminal(1, TerminalKind::Setup),
            run(2, "dev-server"),
            terminal(3, TerminalKind::Shell { ordinal: 1 }),
            editing,
        ],
    );
    let all = tabs(&dock);
    let labels: Vec<&Label> = all.iter().map(|tab| &tab.label).collect();
    assert_eq!(
        labels,
        [
            &Label::Setup,
            &Label::Run,
            &Label::Shell(1),
            &Label::Command("vim".to_owned()),
        ]
    );
    assert_eq!(all[3].tip.as_deref(), Some("vim pricing.tsx"));
    let closes: Vec<bool> = all.iter().map(|tab| tab.closes).collect();
    assert_eq!(closes, [false, false, true, true]);
    let icons: Vec<TabIcon> = all.iter().map(|tab| tab.icon).collect();
    assert_eq!(
        icons,
        [TabIcon::Setup, TabIcon::Run, TabIcon::Shell, TabIcon::Shell,]
    );
    assert_eq!(all[0].mark, Mark::Working);
    assert_eq!(all[1].mark, Mark::Working);
    assert_eq!(all[2].mark, Mark::Idle);
    assert_eq!(all[3].mark, Mark::Idle);
}

#[test]
fn the_shells_numbers_close_up_when_one_closes() {
    // The first Shell closed: the second and third are numbered 1 and 2.
    let dock = facts(
        workspace_id(1),
        vec![
            terminal(4, TerminalKind::Shell { ordinal: 2 }),
            terminal(5, TerminalKind::Shell { ordinal: 3 }),
        ],
    );
    let labels: Vec<Label> = tabs(&dock).into_iter().map(|tab| tab.label).collect();
    assert_eq!(labels[2..], [Label::Shell(1), Label::Shell(2)]);
}

#[test]
fn a_mark_says_how_a_terminal_stands() {
    let setup = terminal(1, TerminalKind::Setup);
    assert_eq!(mark(None), Mark::Idle);
    assert_eq!(mark(Some(&exited(setup.clone(), 0))), Mark::Finished);
    assert_eq!(
        mark(Some(&exited(setup.clone(), 2))),
        Mark::Failed {
            failure: TurnFailure::Crash { exit: Some(2) }
        }
    );
    let failed = ensemblr_client::TerminalInfo {
        state: TerminalState::Failed {
            failure: SpawnFailure::ShellMissing,
        },
        ..setup.clone()
    };
    assert!(matches!(mark(Some(&failed)), Mark::Failed { .. }));
    let waiting = ensemblr_client::TerminalInfo {
        prompt: Some("[sudo] password for you:".to_owned()),
        ..setup
    };
    assert_eq!(
        mark(Some(&waiting)),
        Mark::NeedsYou {
            why: NeedsYou::Password
        }
    );
}

#[test]
fn the_bars_run_button_runs_the_default_stops_the_one_running_or_sets_up() {
    let none = super::DockFacts {
        scripts: Scripts::default(),
        ..facts(workspace_id(1), Vec::new())
    };
    assert_eq!(run_button(&none), RunButton::SetUp);
    assert_eq!(
        run_button(&facts(workspace_id(1), Vec::new())),
        RunButton::Run {
            script: script("dev-server", RunIcon::Globe, true),
            offered: true,
        }
    );
    let running = facts(workspace_id(1), vec![run(2, "storybook")]);
    assert_eq!(
        run_button(&running),
        RunButton::Stop {
            script: "storybook".to_owned()
        }
    );
    // Only a cloud script, and no default: shown, but off on this Machine.
    let mut cloud = facts(workspace_id(1), Vec::new());
    cloud.scripts.run.retain(|script| script.name == "e2e");
    assert!(matches!(
        run_button(&cloud),
        RunButton::Run { offered: false, ref script } if script.name == "e2e"
    ));
}

#[test]
fn the_kept_tab_shows_unless_its_terminal_is_gone() {
    let dock = facts(
        workspace_id(1),
        vec![terminal(3, TerminalKind::Shell { ordinal: 1 })],
    );
    let kept = |terminal| {
        Some(DockTab::Terminal {
            terminal: terminal_id(terminal),
        })
    };
    assert_eq!(shown(&dock, kept(3)), Shown::Terminal(terminal_id(3)));
    // Gone: the first Shell.
    assert_eq!(shown(&dock, kept(9)), Shown::Terminal(terminal_id(3)));
    assert_eq!(shown(&dock, Some(DockTab::Run)), Shown::Run);
    // A setup at work shows first when nothing was kept.
    let busy = facts(
        workspace_id(1),
        vec![
            terminal(1, TerminalKind::Setup),
            terminal(3, TerminalKind::Shell { ordinal: 1 }),
        ],
    );
    assert_eq!(shown(&busy, None), Shown::Setup);
}

#[test]
fn next_and_previous_go_round_the_bar() {
    let dock = facts(
        workspace_id(1),
        vec![terminal(3, TerminalKind::Shell { ordinal: 1 })],
    );
    let shell = Shown::Terminal(terminal_id(3));
    assert_eq!(step(&dock, Shown::Setup, true), Shown::Run);
    assert_eq!(step(&dock, Shown::Run, true), shell);
    assert_eq!(step(&dock, shell, true), Shown::Setup);
    assert_eq!(step(&dock, Shown::Setup, false), shell);
}

#[test]
fn the_setup_pane_offers_what_its_state_allows() {
    let none = super::DockFacts {
        scripts: Scripts::default(),
        ..facts(workspace_id(1), Vec::new())
    };
    assert_eq!(setup_action(&none), SetupAction::SetUp);
    assert_eq!(
        setup_action(&facts(workspace_id(1), Vec::new())),
        SetupAction::Run
    );
    let running = facts(workspace_id(1), vec![terminal(1, TerminalKind::Setup)]);
    assert_eq!(setup_action(&running), SetupAction::Stop);
    let done = facts(
        workspace_id(1),
        vec![exited(terminal(1, TerminalKind::Setup), 0)],
    );
    assert_eq!(setup_action(&done), SetupAction::Run);
}

#[test]
fn the_run_pane_runs_the_default_and_stops_the_one_running() {
    let none = super::DockFacts {
        scripts: Scripts::default(),
        ..facts(workspace_id(1), Vec::new())
    };
    assert_eq!(run_actions(&none), RunActions::SetUp);
    assert_eq!(
        run_actions(&facts(workspace_id(1), Vec::new())),
        RunActions::Run {
            script: script("dev-server", RunIcon::Globe, true)
        }
    );
    let mut listening = run(2, "storybook");
    listening.port = Some(6006);
    let running = facts(
        workspace_id(1),
        vec![exited(run(1, "dev-server"), 1), listening],
    );
    assert_eq!(
        run_actions(&running),
        RunActions::Running {
            script: "storybook".to_owned(),
            port: Some(6006)
        }
    );
    let ended = facts(workspace_id(1), vec![exited(run(2, "storybook"), 0)]);
    assert_eq!(tabs(&ended)[1].mark, Mark::Finished);
}

#[test]
fn the_dock_offers_set_up_scripts_once_under_the_empty_message() {
    // No scripts at all: an open empty pane offers it, and the bar doesn't.
    let mut bare = facts(workspace_id(1), Vec::new());
    bare.scripts = Scripts::default();
    assert_eq!(run_button(&bare), RunButton::SetUp);
    for shown in [Shown::Setup, Shown::Run] {
        assert!(pane_offers_set_up(&bare, shown));
        assert!(!bar_shows_run_button(&bare, shown, true));
    }
    // A terminal or a closed dock: the bar's is the only one.
    assert!(bar_shows_run_button(&bare, Shown::NewShell, true));
    assert!(bar_shows_run_button(&bare, Shown::Run, false));
    // Run scripts but no setup script: the bar runs, the Setup pane offers it.
    let mut no_setup = facts(workspace_id(1), Vec::new());
    no_setup.scripts.setup = None;
    assert!(pane_offers_set_up(&no_setup, Shown::Setup));
    assert!(bar_shows_run_button(&no_setup, Shown::Setup, true));
}

#[test]
fn open_port_opens_the_machine_the_workspace_is_on() {
    use super::listening_address;
    use crate::model::open_remote::Remote;

    let ssh = |host: &str| {
        Remote::Ssh(ensemblr_client::SshTarget {
            host: host.to_owned(),
            user: Some("me".to_owned()),
            port: Some(2222),
            identity: None,
        })
    };
    assert_eq!(
        listening_address(&Remote::Own, 3000),
        "http://localhost:3000"
    );
    assert_eq!(
        listening_address(&ssh("10.0.0.7"), 3000),
        "http://10.0.0.7:3000"
    );
    assert_eq!(
        listening_address(&ssh("studio.lan"), 5173),
        "http://studio.lan:5173"
    );
    assert_eq!(
        listening_address(&ssh("fd00::7"), 3000),
        "http://[fd00::7]:3000"
    );
    // A Machine the app has no host for: as before.
    assert_eq!(
        listening_address(&Remote::NoSsh, 3000),
        "http://localhost:3000"
    );
}

#[test]
fn a_shell_in_a_child_worktree_carries_the_childs_name() {
    use ensemblr_core::WorktreeId;
    let child = WorktreeId::from_uuid(uuid::Uuid::from_u128(9));
    let mut inside = terminal(3, TerminalKind::Shell { ordinal: 1 });
    inside.worktree = Some(child);
    let root = terminal(4, TerminalKind::Shell { ordinal: 2 });
    let mut dock = facts(workspace_id(1), vec![inside, root]);
    dock.worktrees = vec![(child, "auth".to_owned())];
    let named: Vec<_> = tabs(&dock).into_iter().map(|tab| tab.worktree).collect();
    assert_eq!(named, [None, None, Some("auth".to_owned()), None]);
}
