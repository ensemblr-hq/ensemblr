//! What Diagnostics says of each thing that works or doesn't, as one
//! pattern: a capitalised word with a tone for its dot, and the reason, if
//! any, for the line under it.

use concierge_client::{ClaudeStatus, GrantAvailability, Support};

use super::{LayerShell, connection_text};
use crate::hotkey::OFF_SWITCH;
use crate::model::status::{Connection, Hotkey};

/// The colour of a status's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// It works.
    Good,
    /// It doesn't, and something is missing for it.
    Warning,
    /// A fact, or not known yet.
    Muted,
}

/// One status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) tone: Tone,
    /// One capitalised word or two, such as "Available".
    pub(crate) word: String,
    /// Why, or what provides it, as a sentence.
    pub(crate) reason: Option<String>,
}

impl Status {
    fn new(tone: Tone, word: &str, reason: Option<String>) -> Self {
        Self {
            tone,
            word: word.to_owned(),
            reason: reason.map(|reason| sentence(&reason)),
        }
    }
}

/// Whether the daemon answers.
pub(crate) fn daemon(connection: &Connection) -> Status {
    match connection {
        Connection::Ready => Status::new(Tone::Good, "Running", None),
        Connection::Connecting | Connection::Reconnecting => {
            Status::new(Tone::Muted, "Connecting", None)
        }
        other => Status::new(Tone::Warning, "Not reachable", Some(connection_text(other))),
    }
}

/// Whether `claude` is logged in.
pub(crate) fn signed_in(status: &ClaudeStatus) -> Status {
    match status {
        ClaudeStatus::Ready => Status::new(Tone::Good, "Yes", None),
        ClaudeStatus::LoggedOut => Status::new(
            Tone::Warning,
            "No",
            Some("Run claude in a terminal and log in".to_owned()),
        ),
        ClaudeStatus::Missing => Status::new(
            Tone::Warning,
            "Unknown",
            Some("claude isn't installed".to_owned()),
        ),
        ClaudeStatus::Unknown { message } => {
            Status::new(Tone::Muted, "Unknown", Some(message.clone()))
        }
    }
}

/// Whether something the daemon needs, such as the sandbox, works.
pub(crate) fn support(support: &Support) -> Status {
    match support {
        // What provides it, such as `bwrap 0.11.0`, stays as written.
        Support::Available { detail } => Status {
            reason: detail.clone(),
            ..Status::new(Tone::Good, "Available", None)
        },
        Support::Unavailable { reason } => {
            Status::new(Tone::Warning, "Unavailable", Some(reason.clone()))
        }
    }
}

/// Whether a Grant works on this machine.
pub(crate) fn grant(availability: &GrantAvailability) -> Status {
    match availability {
        GrantAvailability::Available => Status::new(Tone::Good, "Available", None),
        GrantAvailability::Unavailable { reason } => {
            Status::new(Tone::Warning, "Unavailable", Some(reason.clone()))
        }
    }
}

/// The `GlobalShortcuts` portal, as binding the global shortcuts found it.
pub(crate) fn portal(hotkey: &Hotkey) -> Status {
    match hotkey {
        Hotkey::Starting => Status::new(Tone::Muted, "Checking", None),
        Hotkey::Bound {
            configurable: true, ..
        } => Status::new(Tone::Good, "Available", None),
        Hotkey::Bound {
            configurable: false,
            ..
        } => Status::new(
            Tone::Good,
            "Available",
            Some("Its keys change in the desktop's settings".to_owned()),
        ),
        Hotkey::Unavailable { reason } => {
            Status::new(Tone::Warning, "Unavailable", Some(reason.clone()))
        }
        Hotkey::Off => Status::new(
            Tone::Muted,
            "Off",
            Some(format!("Turned off by {OFF_SWITCH}")),
        ),
    }
}

/// Whether the compositor floats the Quick panel over the desktop.
pub(crate) fn layer_shell(found: &LayerShell) -> Status {
    const NORMAL_WINDOW: &str = "the Quick panel is a normal window";
    match found {
        LayerShell::Checking => Status::new(Tone::Muted, "Checking", None),
        LayerShell::Available => Status::new(Tone::Good, "Available", None),
        LayerShell::Missing => Status::new(
            Tone::Warning,
            "Unavailable",
            Some(format!("This compositor has none, so {NORMAL_WINDOW}")),
        ),
        LayerShell::NotWayland => Status::new(
            Tone::Muted,
            "Unavailable",
            Some(format!("X11 has none, so {NORMAL_WINDOW}")),
        ),
        LayerShell::Unknown(why) => Status::new(Tone::Muted, "Unknown", Some(why.clone())),
    }
}

/// The display server GPUI runs on, as it names it: a fact, not a finding.
pub(crate) fn display(name: &str) -> Status {
    if name.is_empty() {
        return Status::new(Tone::Muted, "Unknown", None);
    }
    Status::new(Tone::Muted, &capitalised(name), None)
}

/// `text` with a capital first letter and a full stop.
fn sentence(text: &str) -> String {
    let text = capitalised(text.trim());
    if text.is_empty() || text.ends_with(['.', '!', '?', ')']) {
        text
    } else {
        format!("{text}.")
    }
}

/// `text` with a capital first letter. A name a command goes by, such as
/// `claude`, stays as it is.
fn capitalised(text: &str) -> String {
    if text.starts_with("claude ") {
        return text.to_owned();
    }
    let mut chars = text.chars();
    chars
        .next()
        .map(char::to_uppercase)
        .into_iter()
        .flatten()
        .chain(chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use concierge_client::{ClaudeStatus, GrantAvailability, Support};

    use super::{
        LayerShell, Status, Tone, daemon, display, grant, layer_shell, signed_in, support,
    };
    use crate::model::status::Connection;

    fn status(tone: Tone, word: &str, reason: Option<&str>) -> Status {
        Status {
            tone,
            word: word.to_owned(),
            reason: reason.map(str::to_owned),
        }
    }

    #[test]
    fn what_works_is_good_and_says_no_more() {
        assert_eq!(
            daemon(&Connection::Ready),
            status(Tone::Good, "Running", None)
        );
        assert_eq!(
            signed_in(&ClaudeStatus::Ready),
            status(Tone::Good, "Yes", None)
        );
        assert_eq!(
            grant(&GrantAvailability::Available),
            status(Tone::Good, "Available", None)
        );
        assert_eq!(
            layer_shell(&LayerShell::Available),
            status(Tone::Good, "Available", None)
        );
    }

    #[test]
    fn what_doesnt_work_warns_with_its_reason_as_a_sentence() {
        assert_eq!(
            support(&Support::Unavailable {
                reason: "bubblewrap isn't installed".to_owned()
            }),
            status(
                Tone::Warning,
                "Unavailable",
                Some("Bubblewrap isn't installed.")
            )
        );
        assert_eq!(
            signed_in(&ClaudeStatus::Missing),
            status(Tone::Warning, "Unknown", Some("claude isn't installed."))
        );
        assert_eq!(
            daemon(&Connection::Failed {
                message: "the socket is gone".to_owned()
            }),
            status(Tone::Warning, "Not reachable", Some("The socket is gone."))
        );
    }

    #[test]
    fn what_provides_a_working_feature_is_named_as_written() {
        assert_eq!(
            support(&Support::Available {
                detail: Some("bwrap 0.11.0".to_owned())
            }),
            status(Tone::Good, "Available", Some("bwrap 0.11.0"))
        );
    }

    #[test]
    fn a_fact_is_muted_and_capitalised() {
        assert_eq!(display("wayland"), status(Tone::Muted, "Wayland", None));
        assert_eq!(display(""), status(Tone::Muted, "Unknown", None));
        assert_eq!(layer_shell(&LayerShell::NotWayland).tone, Tone::Muted);
    }
}
