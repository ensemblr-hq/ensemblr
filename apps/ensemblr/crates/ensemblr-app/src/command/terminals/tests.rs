use super::{
    TerminalCommand, TerminalCtx, TerminalReason, availability, passing_chords, skips_terminal,
};
use crate::command::tests::contexts;
use crate::command::{Availability, CommandId, Ctx, DisabledReason, Keys, all, find};

/// `chord` as Linux binds it: its modifiers sorted, `secondary` as Ctrl,
/// and its key.
fn linux(chord: &str) -> (Vec<&str>, &str) {
    let mut parts: Vec<&str> = chord.split('-').collect();
    let key = parts.pop().unwrap_or_default();
    let mut held: Vec<&str> = parts
        .into_iter()
        .map(|modifier| {
            if modifier == "secondary" {
                "ctrl"
            } else {
                modifier
            }
        })
        .collect();
    held.sort_unstable();
    (held, key)
}

/// A chord that readline, tmux and full-screen programs read: Ctrl and a
/// letter, nothing else.
fn bare_ctrl_letter(chord: &str) -> bool {
    let (held, key) = linux(chord);
    held == ["ctrl"] && key.len() == 1 && key.bytes().all(|byte| byte.is_ascii_alphabetic())
}

/// The table's chords as Linux binds them, global or in a key context.
fn linux_chords() -> impl Iterator<Item = (CommandId, &'static str)> {
    all().filter_map(|command| {
        let chord = match command.keys {
            Keys::None => return None,
            Keys::Global(chord) | Keys::Context(_, chord) | Keys::Platform { linux: chord, .. } => {
                chord
            }
        };
        Some((command.id, chord))
    })
}

/// The plan's §5.3 as an assertion. A focused terminal sends every key to
/// its program but the app's chords and those whose command skips the
/// terminal; so a command that skips it must never have a Linux chord
/// readline or tmux reads, and a global Ctrl-and-a-letter, Ctrl+B or Ctrl+N
/// say, reaches the program while the terminal has the keyboard.
#[test]
fn no_global_linux_chord_is_a_bare_ctrl_letter_unless_it_skips_the_terminal() {
    for (id, chord) in linux_chords() {
        if skips_terminal(id) {
            assert!(
                !bare_ctrl_letter(chord),
                "{id:?} would take {chord} from the terminal's program"
            );
        }
    }
    // And the ones that do pass are parsed for the interceptor.
    let skipping = all().filter(|command| skips_terminal(command.id)).count();
    assert_eq!(passing_chords().len(), skipping);
}

#[test]
fn the_run_chord_leaves_reverse_search_to_the_shell() {
    let keys = find(CommandId::Terminal(TerminalCommand::RunOrStopDefaultScript))
        .map(|command| command.keys);
    let chord = keys.and_then(Keys::global).unwrap_or_default();
    if cfg!(target_os = "macos") {
        assert_eq!(chord, "cmd-r");
    } else {
        assert_eq!(chord, "ctrl-shift-r");
        assert!(!bare_ctrl_letter(chord));
    }
}

/// A Workspace's dock on screen, open, a Shell shown, a script of each
/// kind that runs, Terminal agents on.
fn busy_dock() -> Ctx {
    let (_, selected) = contexts().swap_remove(3);
    Ctx {
        terminals: TerminalCtx {
            open: true,
            tabs: 3,
            closes: true,
            terminal: true,
            typing: true,
            setup: true,
            setup_runs: false,
            default_script: true,
            run_runs: true,
            scripts: vec![("dev-server".to_owned(), true)],
            agents: true,
        },
        ..selected
    }
}

#[test]
fn every_terminal_command_is_live_in_some_dock_or_says_why() {
    let busy = busy_dock();
    let quiet = Ctx {
        terminals: TerminalCtx {
            open: false,
            ..TerminalCtx::default()
        },
        ..busy.clone()
    };
    for command in TerminalCommand::ALL {
        let live = availability(command, &busy).is_live();
        // Attach selection to chat waits for phase 8's attachments.
        assert_eq!(
            live,
            command != TerminalCommand::AttachSelectionToChat,
            "{command:?}"
        );
        if !matches!(command, TerminalCommand::NewTerminal) {
            assert!(
                matches!(availability(command, &quiet), Availability::Disabled(_)),
                "{command:?} with nothing to act on"
            );
        }
    }
}

#[test]
fn terminal_commands_wait_for_a_workspaces_dock() {
    for (name, ctx) in contexts() {
        let docked = name == "workspace selected";
        for command in TerminalCommand::ALL {
            let availability = availability(command, &ctx);
            if docked {
                // Only a new Shell needs nothing more than the dock.
                let live = command == TerminalCommand::NewTerminal;
                assert_eq!(availability.is_live(), live, "{command:?} in {name}");
                continue;
            }
            let expected = if ctx.window_open {
                DisabledReason::Terminal(TerminalReason::NoDock)
            } else {
                DisabledReason::NoWindow
            };
            assert_eq!(
                availability,
                Availability::Disabled(expected),
                "{command:?} in {name}"
            );
        }
    }
}

#[test]
fn a_setup_that_runs_isnt_started_again_and_one_never_set_says_so() {
    let mut busy = busy_dock();
    busy.terminals.setup_runs = true;
    let setup = |ctx: &Ctx| availability(TerminalCommand::RunSetupScript, ctx);
    assert_eq!(
        setup(&busy),
        Availability::Disabled(DisabledReason::Terminal(TerminalReason::SetupRuns))
    );
    busy.terminals.setup = false;
    assert_eq!(
        setup(&busy),
        Availability::Disabled(DisabledReason::Terminal(TerminalReason::NoSetupScript))
    );
}
