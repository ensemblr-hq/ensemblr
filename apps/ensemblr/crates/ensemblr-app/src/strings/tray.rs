//! The tray's words: its tooltip, the close-window notice, the quit
//! notice and dialog, the notification that a Workspace needs the user,
//! (phase 7, Builder C), from the catalogue's `tray.ftl`. The tray's items are the commands'
//! own labels (`strings::commands::label`).

use ensemblr_core::activity::NeedsYou;
use ensemblr_core::product::Product;
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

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
        waiting => Some(tr_with("tray-waiting", &[("count", waiting.into())])),
    }
}

/// The notice the first closed window posts: its summary and body.
pub(crate) fn still_running(sessions: u32) -> (String, String) {
    let body = match sessions {
        0 => tr("tray-still-running-none").to_owned(),
        sessions => tr_with("tray-still-running-agents", &[("count", sessions.into())]),
    };
    (
        tr_with("tray-still-running", &[("app", APP_NAME.into())]),
        body,
    )
}

/// The notice Quit posts while `sessions` Sessions run.
pub(crate) fn quit_with_agents(sessions: u32) -> (String, String) {
    (
        tr_with("tray-quit", &[("app", APP_NAME.into())]),
        tr_with("tray-quit-agents", &[("count", sessions.into())]),
    )
}

/// What a notification says under a Workspace's name when an agent waits
/// for the user.
pub(crate) fn needs_you(why: NeedsYou) -> &'static str {
    match why {
        NeedsYou::Approval => tr("tray-needs-you-approval"),
        NeedsYou::Question => tr("tray-needs-you-question"),
        NeedsYou::Password => tr("tray-needs-you-password"),
        NeedsYou::Plan => tr("tray-needs-you-plan"),
    }
}

/// The question before Stop all agents and quit, naming what it stops.
pub(crate) fn stop_all_title(sessions: u32) -> String {
    match sessions {
        0 => tr("tray-stop-all-title-none").to_owned(),
        sessions => tr_with("tray-stop-all-title", &[("count", sessions.into())]),
    }
}

/// What the question says under its title.
pub(crate) const STOP_ALL_BODY: Msg = msg("tray-stop-all-body");

/// The button that stops them.
pub(crate) const STOP_ALL_OK: Msg = msg("tray-stop-all-ok");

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
            [name(Channel::Release), name(Channel::Dev)],
            ["Ensemblr", "Ensemblr Next"]
        );
    }
}
