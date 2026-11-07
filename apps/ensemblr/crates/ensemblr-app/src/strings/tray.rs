//! The tray's words: its tooltip, the close-window notice, the quit
//! notice and dialog, the notification that a Workspace needs the user,
//! and About (phase 7, Builder C). The tray's items are the commands'
//! own labels (`strings::commands::label`).

use ensemblr_core::activity::NeedsYou;
use ensemblr_core::product::Product;

/// The app's name: the tray's title, and what notifications are from.
pub(crate) const APP_NAME: &str = app_name(Product::built());

/// The name the compiled channel presents to the desktop. These are also
/// its Application Support directory names, by Product identity.
const fn app_name(product: Product) -> &'static str {
    product.channel.spec().mac_support_dir
}

/// What the tooltip adds while `waiting` Workspaces wait for the user.
pub(crate) fn waiting(waiting: u32) -> Option<String> {
    match waiting {
        0 => None,
        1 => Some("A Workspace needs you".to_owned()),
        waiting => Some(format!("{waiting} Workspaces need you")),
    }
}

/// `count` agents keep working, as a sentence.
fn agents_keep_working(count: u32) -> String {
    match count {
        1 => "1 agent keeps working.".to_owned(),
        count => format!("{count} agents keep working."),
    }
}

/// The notice the first closed window posts: its summary and body.
pub(crate) fn still_running(sessions: u32) -> (String, String) {
    let body = match sessions {
        0 => "It stays in the tray; open it from there.".to_owned(),
        sessions => format!(
            "{} Open it again from the tray.",
            agents_keep_working(sessions)
        ),
    };
    (format!("{APP_NAME} is still running"), body)
}

/// The notice Quit posts while `sessions` Sessions run.
pub(crate) fn quit_with_agents(sessions: u32) -> (String, String) {
    (
        format!("{APP_NAME} quit"),
        format!(
            "{} The daemon keeps them running.",
            agents_keep_working(sessions)
        ),
    )
}

/// What a notification says under a Workspace's name when an agent waits
/// for the user.
pub(crate) const fn needs_you(why: NeedsYou) -> &'static str {
    match why {
        NeedsYou::Approval => "An agent needs your approval",
        NeedsYou::Question => "An agent has a question for you",
        NeedsYou::Password => "A script is waiting for a password",
        NeedsYou::Plan => "An agent's plan is ready for your review",
    }
}

/// The question before Stop all agents and quit, naming what it stops.
pub(crate) fn stop_all_title(sessions: u32) -> String {
    match sessions {
        0 => "Stop the daemon and quit?".to_owned(),
        1 => "Stop 1 Session and quit?".to_owned(),
        sessions => format!("Stop {sessions} Sessions and quit?"),
    }
}

/// What the question says under its title.
pub(crate) const STOP_ALL_BODY: &str = "Every agent stops mid-turn, and so does the daemon.";

/// The button that stops them.
pub(crate) const STOP_ALL_OK: &str = "Stop and quit";

/// What About says: the app's name and version.
pub(crate) fn about() -> (&'static str, String) {
    (APP_NAME, format!("Version {}", env!("CARGO_PKG_VERSION")))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::product::{Channel, Product, UpdatePolicy};

    use super::*;

    #[test]
    fn the_counts_are_said_in_words_that_agree_with_them() {
        assert_eq!(waiting(0), None);
        assert_eq!(waiting(1).as_deref(), Some("A Workspace needs you"));
        assert_eq!(waiting(3).as_deref(), Some("3 Workspaces need you"));
        assert_eq!(stop_all_title(1), "Stop 1 Session and quit?");
        assert_eq!(stop_all_title(7), "Stop 7 Sessions and quit?");
        assert_eq!(
            still_running(1).1,
            "1 agent keeps working. Open it again from the tray."
        );
        assert_eq!(
            quit_with_agents(4).1,
            "4 agents keep working. The daemon keeps them running."
        );
    }

    #[test]
    fn each_channel_presents_its_own_name() {
        let name = |channel| {
            app_name(Product {
                channel,
                update_policy: UpdatePolicy::Developer,
            })
        };
        assert_eq!(
            [
                name(Channel::Release),
                name(Channel::Canary),
                name(Channel::Dev),
            ],
            ["Ensemblr", "Ensemblr Canary", "Ensemblr Next"]
        );
    }
}
