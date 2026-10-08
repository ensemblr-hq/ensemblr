//! The command line, parsed by hand: it has two flags, and a second launch
//! has to exit fast.

use crate::control::Action;

/// The flag the login autostart passes: start with no window open.
const HIDDEN: &str = "--hidden";

/// The flag a compositor key binding runs: open or close the Quick panel.
const QUICK_PANEL: &str = "--quick-panel";

/// What `--help` prints.
pub(crate) const USAGE: &str = "\
Usage: concierge-linux [--hidden] [--quick-panel]

Starts Concierge, or brings the one already running forward.

  --hidden       Start with no window open, as at login.
  --quick-panel  Open the Quick panel, or close it if it is open. Bind this
                 to a key on desktops without the GlobalShortcuts portal.
  --help         Print this and exit.";

/// What this launch was asked to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Launch {
    /// `--hidden`: open no window at start.
    pub(crate) hidden: bool,
    /// `--quick-panel`: open the Quick panel.
    pub(crate) quick_panel: bool,
    /// `--help`: print the usage and exit.
    pub(crate) help: bool,
    /// Arguments nobody asked for, logged and otherwise ignored, so a
    /// desktop file passing `%U` doesn't stop the app from starting.
    pub(crate) unknown: Vec<String>,
}

impl Launch {
    /// Parses the arguments after the program name.
    pub(crate) fn parse(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut launch = Self::default();
        for argument in arguments {
            match argument.as_str() {
                HIDDEN => launch.hidden = true,
                QUICK_PANEL => launch.quick_panel = true,
                "--help" | "-h" => launch.help = true,
                _ => launch.unknown.push(argument),
            }
        }
        launch
    }

    /// What to ask a Concierge already running to do, or nothing when the
    /// launch is the login autostart and the app is up anyway.
    pub(crate) const fn forward(&self) -> Option<Action> {
        if self.quick_panel {
            Some(Action::QuickPanel)
        } else if self.hidden {
            None
        } else {
            Some(Action::Main)
        }
    }

    /// Whether to open the Main window at start when this process becomes
    /// the running Concierge.
    pub(crate) const fn opens_main_window(&self) -> bool {
        !self.hidden && !self.quick_panel
    }
}

#[cfg(test)]
mod tests {
    use super::Launch;
    use crate::control::Action;

    fn parse(arguments: &[&str]) -> Launch {
        Launch::parse(arguments.iter().map(|argument| (*argument).to_owned()))
    }

    #[test]
    fn a_plain_launch_opens_the_main_window_or_brings_it_forward() {
        let launch = parse(&[]);

        assert!(launch.opens_main_window());
        assert_eq!(launch.forward(), Some(Action::Main));
    }

    #[test]
    fn the_login_autostart_opens_nothing_and_asks_a_running_app_for_nothing() {
        let launch = parse(&["--hidden"]);

        assert!(!launch.opens_main_window());
        assert_eq!(launch.forward(), None);
    }

    #[test]
    fn the_quick_panel_flag_opens_only_the_quick_panel() {
        for launch in [
            parse(&["--quick-panel"]),
            parse(&["--hidden", "--quick-panel"]),
        ] {
            assert!(launch.quick_panel);
            assert!(!launch.opens_main_window());
            assert_eq!(launch.forward(), Some(Action::QuickPanel));
        }
    }

    #[test]
    fn unknown_arguments_are_kept_aside_and_change_nothing() {
        let launch = parse(&["%U", "--hidden", "--frobnicate"]);

        assert!(launch.hidden);
        assert!(!launch.help);
        assert_eq!(launch.unknown, ["%U", "--frobnicate"]);
    }

    #[test]
    fn help_is_asked_for_with_either_spelling() {
        assert!(parse(&["--help"]).help);
        assert!(parse(&["-h"]).help);
    }
}
