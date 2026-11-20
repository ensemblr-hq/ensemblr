//! The command line, parsed by hand: it has a few flags, and a second launch
//! has to exit fast.
//!
//! Besides its flags it takes what another app shares (ADR 0039): the files
//! and links a desktop passes for `%U`, a `concierge://share` link, and
//! `--share` with its options. `concierge share` passes the Share as JSON on
//! stdin instead (`--json`), in the shape [`json_share`] reads.

use std::ffi::OsString;
use std::path::Path;

use concierge_core::{Share, TaskId};
use serde_json::Value;

use crate::command::{ShareRequest, ShareTarget};
use crate::control::{Action, Forward};
#[cfg(target_os = "linux")]
use crate::install::Request;

/// The flag the login autostart passes: start with no window open.
const HIDDEN: &str = "--hidden";

/// The flag a compositor key binding runs: open or close the Quick panel.
const QUICK_PANEL: &str = "--quick-panel";

/// The flag that installs the AppImage: the daemon's unit and the login
/// autostart entry.
#[cfg(target_os = "linux")]
const INSTALL: &str = "--install";

/// The flag that removes what `--install` wrote.
#[cfg(target_os = "linux")]
const UNINSTALL: &str = "--uninstall";

/// What `--help` prints. Only the Linux AppImage installs itself, so only
/// Linux has `--install` and `--uninstall`.
#[cfg(target_os = "linux")]
const USAGE: &str = "\
Usage: concierge-app [--hidden] [--quick-panel] [--install | --uninstall] [--version]
       concierge-app [--share] [--task ID | --new] [--text TEXT] [--url URL]
                       [--title TITLE] [FILE | URL ...]
       concierge-app --share-selection

Starts Concierge, or brings the one already running forward.

  --hidden           Start with no window open, as at login.
  --quick-panel      Open the Quick panel, or close it if it is open. Bind
                     this to a key on desktops without the GlobalShortcuts
                     portal.
  --share            Put the files, links and text given in a Task's
                     Composer. The Share picker asks which Task. Nothing is
                     sent until you press Send. Files and links given
                     without --share, as a desktop passes them, and a
                     concierge://share link do the same.
  --task ID          Share into this Task's Composer without asking.
  --new              Share into a new Chat's Composer without asking.
  --text TEXT        Text to share.
  --url URL          A link to share.
  --title TITLE      What the shared link or text is called.
  --share-selection  Open the Share picker with the text selected on screen,
                     or the clipboard's when nothing is. Bind this to a key
                     on desktops without the GlobalShortcuts portal.
  --install          From the AppImage: start the daemon at login and the
                     app with the session, then exit. A start does this by
                     itself unless Concierge is installed another way.
  --uninstall        Stop the daemon and remove what --install wrote, then
                     exit.
  --help             Print this and exit.
  --version          Print the version and exit.";

/// What `--help` prints.
#[cfg(target_os = "macos")]
const USAGE: &str = "\
Usage: concierge-app [--hidden] [--quick-panel] [--version]
       concierge-app [--share] [--task ID | --new] [--text TEXT] [--url URL]
                       [--title TITLE] [FILE | URL ...]
       concierge-app --share-selection

Starts Concierge, or brings the one already running forward.

  --hidden           Start with no window open, as at login.
  --quick-panel      Open the Quick panel, or close it if it is open.
  --share            Put the files, links and text given in a Task's
                     Composer. The Share picker asks which Task. Nothing is
                     sent until you press Send. Files and links given
                     without --share and a concierge://share link do the
                     same.
  --task ID          Share into this Task's Composer without asking.
  --new              Share into a new Chat's Composer without asking.
  --text TEXT        Text to share.
  --url URL          A link to share.
  --title TITLE      What the shared link or text is called.
  --share-selection  Open the Share picker with the clipboard's text.
  --help             Print this and exit.
  --version          Print the version and exit.";

/// What `--version` prints.
const VERSION: &str = concat!("concierge-app ", env!("CARGO_PKG_VERSION"));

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
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags of the command line"
)]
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
    #[cfg(target_os = "linux")]
    pub(crate) request: Option<Request>,
    /// Something to put in a Composer: `--share` or its options, a file, a
    /// link, or `--json`.
    pub(crate) share: Option<ShareRequest>,
    /// `--share-selection`: open the Share picker with the selected text.
    pub(crate) share_selection: bool,
    /// `--json`: the Share also comes on stdin, from `concierge share`,
    /// which waits for a line on stdout saying what became of it.
    pub(crate) json: bool,
    /// What couldn't be shared, and why. A launch with any of these
    /// doesn't go ahead.
    pub(crate) problems: Vec<String>,
    /// Arguments nobody asked for, logged and otherwise ignored, so a
    /// desktop file passing a field code such as `%U` that wasn't filled in
    /// doesn't stop the app from starting.
    pub(crate) unknown: Vec<String>,
}

/// The share options seen while parsing.
#[derive(Debug, Default)]
struct Sharing {
    asked: bool,
    share: Share,
    task: Option<TaskId>,
    new: bool,
}

impl Launch {
    /// Parses the arguments after the program name. Relative paths are
    /// taken from `cwd`, the directory the launch ran in, before they reach
    /// an app that runs somewhere else. An argument that isn't UTF-8, such
    /// as a file name from an old volume a file manager passes as it is,
    /// is a problem, not a panic.
    pub(crate) fn parse(arguments: impl IntoIterator<Item = OsString>, cwd: &Path) -> Self {
        let mut launch = Self::default();
        let mut sharing = Sharing::default();
        let mut unreadable = Vec::new();
        let mut arguments = arguments
            .into_iter()
            .filter_map(|argument| {
                argument
                    .into_string()
                    .map_err(|argument| {
                        unreadable.push(format!(
                            "{:?} isn't a name Concierge can share",
                            argument.to_string_lossy()
                        ));
                    })
                    .ok()
            })
            .collect::<Vec<_>>()
            .into_iter();
        while let Some(argument) = arguments.next() {
            if !launch.take_flag(&argument)
                && !launch.take_share_flag(&argument, &mut arguments, &mut sharing)
            {
                launch.take_item(argument, cwd, &mut sharing);
            }
        }
        if sharing.asked {
            launch.share = Some(launch.share_request(sharing));
        }
        launch.problems.extend(unreadable);
        launch
    }

    /// Takes in a flag that shares nothing. False for any other argument.
    fn take_flag(&mut self, argument: &str) -> bool {
        match argument {
            HIDDEN => self.hidden = true,
            QUICK_PANEL => self.quick_panel = true,
            #[cfg(target_os = "linux")]
            INSTALL => self.request = Some(Request::Install),
            #[cfg(target_os = "linux")]
            UNINSTALL => self.request = Some(Request::Uninstall),
            "--help" | "-h" => self.print = Some(Print::Usage),
            "--version" | "-V" => {
                self.print.get_or_insert(Print::Version);
            }
            "--share-selection" => self.share_selection = true,
            _ => return false,
        }
        true
    }

    /// Takes in `--share` or one of its options, with the value it takes
    /// from `rest`. False for any other argument.
    fn take_share_flag(
        &mut self,
        argument: &str,
        rest: &mut impl Iterator<Item = String>,
        sharing: &mut Sharing,
    ) -> bool {
        match argument {
            "--share" => {}
            "--json" => self.json = true,
            "--new" => sharing.new = true,
            "--task" | "--text" | "--url" | "--title" => match rest.next() {
                Some(value) => self.take_option(argument, &value, sharing),
                None => self.problems.push(format!("{argument} needs a value")),
            },
            _ => return false,
        }
        sharing.asked = true;
        true
    }

    /// Takes in an argument that isn't a flag this launch knows: a file or
    /// a link to share, or something to leave aside.
    fn take_item(&mut self, argument: String, cwd: &Path, sharing: &mut Sharing) {
        if argument.starts_with('-') || is_field_code(&argument) {
            self.unknown.push(argument);
            return;
        }
        match Share::from_argument(&argument, cwd) {
            Ok(shared) => {
                sharing.asked = true;
                sharing.share = std::mem::take(&mut sharing.share).merged(shared);
            }
            Err(error) => self.problems.push(error.to_string()),
        }
    }

    /// Takes in `--task`, `--text`, `--url` or `--title` with its value.
    fn take_option(&mut self, flag: &str, value: &str, sharing: &mut Sharing) {
        let share = std::mem::take(&mut sharing.share);
        sharing.share = match flag {
            "--text" => share.with_text(value),
            "--url" => {
                let left_out = share.left_out().links;
                let shared = share.with_link(value);
                if shared.left_out().links > left_out {
                    self.problems.push(format!("{value:?} isn't a link"));
                }
                shared
            }
            "--title" => share.with_title(value),
            _ => {
                match value.parse() {
                    Ok(task) => sharing.task = Some(task),
                    Err(_) => self.problems.push(format!("{value:?} isn't a Task id")),
                }
                share
            }
        };
    }

    /// The Share and its target, from what parsing saw.
    fn share_request(&mut self, sharing: Sharing) -> ShareRequest {
        let target = match (sharing.task, sharing.new) {
            (Some(_), true) => {
                self.problems
                    .push("--task and --new each say where to share; give one".to_owned());
                ShareTarget::Picker
            }
            (Some(task), false) => ShareTarget::Task(task),
            (None, true) => ShareTarget::NewChat,
            (None, false) => ShareTarget::Picker,
        };
        ShareRequest {
            share: sharing.share,
            target,
        }
    }

    /// This launch with `request`, read from stdin, added to what its
    /// arguments share. The target stdin names wins.
    pub(crate) fn with_stdin_share(self, request: ShareRequest) -> Self {
        let (share, target) = match self.share {
            Some(given) => (
                given.share.merged(request.share),
                match request.target {
                    ShareTarget::Picker => given.target,
                    named => named,
                },
            ),
            None => (request.share, request.target),
        };
        Self {
            share: Some(ShareRequest { share, target }),
            ..self
        }
    }

    /// Why this launch can't go ahead: a problem with what it shares, or
    /// nothing to share at all.
    pub(crate) fn refusal(&self) -> Option<String> {
        if let Some(problem) = self.problems.first() {
            return Some(problem.clone());
        }
        self.share
            .as_ref()
            .filter(|request| request.share.is_empty())
            .map(|_| "there's nothing to share: name a file or a link, or give --text".to_owned())
    }

    /// What to ask a Concierge already running to do, or nothing when the
    /// launch is the login autostart and the app is up anyway.
    pub(crate) fn forward(&self) -> Option<Forward> {
        if let Some(request) = &self.share {
            Some(Forward::Share(request.clone()))
        } else if self.share_selection {
            Some(Forward::Activate(Action::ShareSelection))
        } else if self.quick_panel {
            Some(Forward::Activate(Action::QuickPanel))
        } else if self.hidden {
            None
        } else {
            Some(Forward::Activate(Action::Main))
        }
    }

    /// Whether to open the Main window at start when this process becomes
    /// the running Concierge. A Share opens it once the user has picked.
    pub(crate) const fn opens_main_window(&self) -> bool {
        !self.hidden && !self.quick_panel && !self.share_selection && self.share.is_none()
    }
}

/// The Share `concierge share` wrote on stdin: an object whose keys are all
/// optional. `files` and `links` are arrays of strings, `text` and `title`
/// strings, `task` a Task id and `new` a boolean. Everything in it is
/// checked as any Share is.
///
/// # Errors
///
/// When it isn't such an object, or names a Task that isn't an id.
pub(crate) fn json_share(value: &Value) -> Result<ShareRequest, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "the Share on stdin isn't a JSON object".to_owned())?;
    let text = |key: &str| object.get(key).and_then(Value::as_str).unwrap_or_default();
    let list = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_str).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let mut share = list("files")
        .into_iter()
        .fold(Share::new(), Share::with_file);
    share = list("links").into_iter().fold(share, Share::with_link);
    share = share.with_text(text("text")).with_title(text("title"));
    let target = match (object.get("task"), object.get("new")) {
        (Some(task), _) => ShareTarget::Task(
            task.as_str()
                .and_then(|task| task.parse().ok())
                .ok_or_else(|| format!("{task} isn't a Task id"))?,
        ),
        (None, Some(Value::Bool(true))) => ShareTarget::NewChat,
        (None, _) => ShareTarget::Picker,
    };
    Ok(ShareRequest { share, target })
}

/// Whether `argument` is a desktop entry's field code, such as `%U`, left
/// in by a launcher that didn't fill it in.
fn is_field_code(argument: &str) -> bool {
    argument
        .strip_prefix('%')
        .is_some_and(|code| code.len() == 1 && code.chars().all(|c| c.is_ascii_alphabetic()))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::Share;
    use serde_json::json;

    use std::ffi::OsString;

    use super::{Launch, Print, json_share};
    use crate::command::{ShareRequest, ShareTarget};
    use crate::control::{Action, Forward};
    #[cfg(target_os = "linux")]
    use crate::install::Request;

    const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

    fn parse(arguments: &[&str]) -> Launch {
        Launch::parse(arguments.iter().map(OsString::from), Path::new("/home/me"))
    }

    fn shared(launch: &Launch) -> &ShareRequest {
        launch.share.as_ref().expect("the launch shares something")
    }

    #[test]
    fn a_file_name_that_isnt_utf8_is_a_problem_not_a_panic() {
        use std::os::unix::ffi::OsStringExt as _;

        let launch = Launch::parse(
            [
                OsString::from("--share"),
                OsString::from_vec(b"/home/me/caf\xe9.txt".to_vec()),
            ],
            Path::new("/home/me"),
        );

        assert_eq!(launch.problems.len(), 1);
        assert!(launch.refusal().is_some());
    }

    #[test]
    fn a_plain_launch_opens_the_main_window_or_brings_it_forward() {
        let launch = parse(&[]);

        assert!(launch.opens_main_window());
        assert_eq!(launch.forward(), Some(Forward::Activate(Action::Main)));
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
            assert_eq!(
                launch.forward(),
                Some(Forward::Activate(Action::QuickPanel))
            );
        }
    }

    #[test]
    fn unknown_flags_and_unfilled_field_codes_are_kept_aside_and_change_nothing() {
        let launch = parse(&["%U", "--hidden", "--frobnicate", "%f"]);

        assert!(launch.hidden);
        assert_eq!(launch.print, None);
        assert_eq!(launch.share, None);
        assert_eq!(launch.unknown, ["%U", "--frobnicate", "%f"]);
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

    #[cfg(target_os = "linux")]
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

    #[test]
    fn files_a_desktop_passes_open_the_share_picker_with_them() {
        let launch = parse(&["file:///tmp/a%20b.png", "notes.md"]);

        assert!(!launch.opens_main_window());
        assert_eq!(launch.refusal(), None);
        let request = shared(&launch);
        assert_eq!(request.target, ShareTarget::Picker);
        assert_eq!(
            request.share.files(),
            [
                PathBuf::from("/tmp/a b.png"),
                PathBuf::from("/home/me/notes.md")
            ]
        );
        assert_eq!(launch.forward(), Some(Forward::Share(request.clone())));
    }

    #[test]
    fn the_share_flag_takes_text_a_link_a_title_and_a_target() {
        let launch = parse(&[
            "--share",
            "--text",
            "hello",
            "--url",
            "https://example.com",
            "--title",
            "Example",
            "--task",
            TASK,
        ]);

        let request = shared(&launch);
        assert_eq!(request.target, ShareTarget::Task(TASK.parse().unwrap()));
        assert_eq!(request.share.text(), "hello");
        assert_eq!(request.share.links(), ["https://example.com"]);
        assert_eq!(request.share.title(), Some("Example"));
        assert_eq!(
            parse(&["--new", "x.txt"]).share.unwrap().target,
            ShareTarget::NewChat
        );
    }

    #[test]
    fn a_share_link_from_a_web_page_opens_the_picker_and_names_no_task() {
        let link = format!("concierge://share?text=hi&task={TASK}");
        let launch = parse(&[link.as_str()]);

        let request = shared(&launch);
        assert_eq!(request.target, ShareTarget::Picker);
        assert_eq!(request.share.text(), "hi");
    }

    #[test]
    fn what_cant_be_shared_stops_the_launch_and_says_why() {
        assert!(
            parse(&["concierge://settings"])
                .refusal()
                .unwrap()
                .contains("concierge://share")
        );
        assert!(
            parse(&["--task", "nope"])
                .refusal()
                .unwrap()
                .contains("Task id")
        );
        assert!(
            parse(&["--text"])
                .refusal()
                .unwrap()
                .contains("needs a value")
        );
        assert!(
            parse(&["--url", "not a link"])
                .refusal()
                .unwrap()
                .contains("isn't a link")
        );
        assert!(
            parse(&["--task", TASK, "--new", "a.txt"])
                .refusal()
                .unwrap()
                .contains("give one")
        );
        assert!(
            parse(&["--share"])
                .refusal()
                .unwrap()
                .contains("nothing to share")
        );
    }

    #[test]
    fn the_selection_flag_opens_the_picker_to_read_the_selection() {
        let launch = parse(&["--share-selection"]);

        assert!(!launch.opens_main_window());
        assert_eq!(
            launch.forward(),
            Some(Forward::Activate(Action::ShareSelection))
        );
    }

    #[test]
    fn the_command_lines_json_share_is_checked_like_any_other() {
        let request = json_share(&json!({
            "files": ["/tmp/a", "relative", 7],
            "links": ["https://x.example", "javascript:x"],
            "text": "hi\u{7}",
            "title": "T",
            "new": true
        }))
        .unwrap();

        assert_eq!(request.target, ShareTarget::NewChat);
        assert_eq!(request.share.files(), [PathBuf::from("/tmp/a")]);
        assert_eq!(request.share.links(), ["https://x.example"]);
        assert_eq!(request.share.text(), "hi");
        assert_eq!(request.share.left_out().files, 1);
        assert_eq!(
            json_share(&json!({ "task": TASK })).unwrap().target,
            ShareTarget::Task(TASK.parse().unwrap())
        );
        assert!(json_share(&json!({ "task": "x" })).is_err());
        assert!(json_share(&json!(["x"])).is_err());
    }

    #[test]
    fn the_share_on_stdin_adds_to_the_arguments_and_its_target_wins() {
        let launch = parse(&["--json", "/tmp/a"]).with_stdin_share(ShareRequest {
            share: Share::new().with_text("piped"),
            target: ShareTarget::NewChat,
        });

        let request = shared(&launch);
        assert!(launch.json);
        assert_eq!(request.target, ShareTarget::NewChat);
        assert_eq!(request.share.files(), [PathBuf::from("/tmp/a")]);
        assert_eq!(request.share.text(), "piped");
    }
}
