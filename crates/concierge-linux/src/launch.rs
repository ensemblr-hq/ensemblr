//! The command line, parsed by hand: it has a few flags, and a second launch
//! has to exit fast.

use crate::control::Action;
use crate::install::Request;

/// The flag the login autostart passes: start with no window open.
const HIDDEN: &str = "--hidden";

/// The flag a compositor key binding runs: open or close the Quick panel.
const QUICK_PANEL: &str = "--quick-panel";

/// The flag that installs the AppImage: the daemon's unit and the login
/// autostart entry.
const INSTALL: &str = "--install";

/// The flag that removes what `--install` wrote.
const UNINSTALL: &str = "--uninstall";

/// What `--help` prints.
const USAGE: &str = "\
Usage: concierge-linux [--hidden] [--quick-panel] [--install | --uninstall] [--version]

Starts Concierge, or brings the one already running forward.

  --hidden       Start with no window open, as at login.
  --quick-panel  Open the Quick panel, or close it if it is open. Bind this
                 to a key on desktops without the GlobalShortcuts portal.
  --install      From the AppImage: start the daemon at login and the app
                 with the session, then exit. A start does this by itself
                 unless Concierge is installed another way.
  --uninstall    Stop the daemon and remove what --install wrote, then exit.
  --help         Print this and exit.
  --version      Print the version and exit.";

/// What `--version` prints.
const VERSION: &str = concat!("concierge-linux ", env!("CARGO_PKG_VERSION"));

/// Text a launch prints instead of starting Concierge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Print {
    /// `--help`.
    Usage,
    /// `--version`.
    Version,
}

impl Print {
    /// What gets printed.
    pub(crate) const fn text(self) -> &'static str {
        match self {
            Self::Usage => USAGE,
            Self::Version => VERSION,
        }
    }
}

/// What this launch was asked to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Launch {
    /// `--hidden`: open no window at start.
    pub(crate) hidden: bool,
    /// `--quick-panel`: open the Quick panel.
    pub(crate) quick_panel: bool,
    /// `--help` or `--version`: print and exit. `--help` wins when both
    /// are given.
    pub(crate) print: Option<Print>,
    /// `--install` or `--uninstall`: change the installation and exit. The
    /// last one given wins; `--help` and `--version` win over both.
    pub(crate) request: Option<Request>,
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
                INSTALL => launch.request = Some(Request::Install),
                UNINSTALL => launch.request = Some(Request::Uninstall),
                "--help" | "-h" => launch.print = Some(Print::Usage),
                "--version" | "-V" => {
                    launch.print.get_or_insert(Print::Version);
                }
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
    use super::{Launch, Print};
    use crate::control::Action;
    use crate::install::Request;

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
        assert_eq!(launch.print, None);
        assert_eq!(launch.unknown, ["%U", "--frobnicate"]);
    }

    #[test]
    fn help_is_asked_for_with_either_spelling() {
        assert_eq!(parse(&["--help"]).print, Some(Print::Usage));
        assert_eq!(parse(&["-h"]).print, Some(Print::Usage));
    }

    #[test]
    fn version_is_asked_for_with_either_spelling() {
        assert_eq!(parse(&["--version"]).print, Some(Print::Version));
        assert_eq!(parse(&["-V"]).print, Some(Print::Version));
    }

    #[test]
    fn help_wins_over_version_in_either_order() {
        assert_eq!(parse(&["--version", "--help"]).print, Some(Print::Usage));
        assert_eq!(parse(&["--help", "--version"]).print, Some(Print::Usage));
    }

    #[test]
    fn install_and_uninstall_are_asked_for_and_the_last_one_wins() {
        assert_eq!(parse(&[]).request, None);
        assert_eq!(parse(&["--install"]).request, Some(Request::Install));
        assert_eq!(parse(&["--uninstall"]).request, Some(Request::Uninstall));
        assert_eq!(
            parse(&["--uninstall", "--install"]).request,
            Some(Request::Install)
        );
    }
}
