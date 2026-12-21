//! Words for copying settings and sign-ins between Environments, and for
//! Open in over SSH (phase 19 §7.2 to §7.4, §9), from the catalogue's
//! `copy.ftl`.

use ensemblr_lang::Msg;

use crate::strings::{msg, tr_with};

/// The most settings `left_out` names before saying how many more.
const SHOWN: usize = 5;

/// "Copy settings to…"'s title.
pub(crate) const SETTINGS_TITLE: Msg = msg("copy-settings-title");

/// What it does.
pub(crate) fn settings_body(from: &str) -> String {
    tr_with("copy-settings-body", &[("from", from.into())])
}

/// The picker's label.
pub(crate) const COPY_TO: Msg = msg("copy-copy-to");
/// While the plan loads.
pub(crate) const PLANNING: Msg = msg("copy-planning");

/// What would be written.
pub(crate) fn will_write(count: usize, to: &str) -> String {
    tr_with(
        "copy-will-write",
        &[("count", count.into()), ("to", to.into())],
    )
}

/// What stays.
pub(crate) fn left_out(keys: &[&str]) -> String {
    let shown = keys
        .iter()
        .take(SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    let more = keys.len().saturating_sub(SHOWN);
    tr_with(
        "copy-left-out",
        &[("shown", shown.into()), ("more", more.into())],
    )
}

/// The button.
pub(crate) fn settings_ok(count: usize) -> String {
    tr_with("copy-settings-ok", &[("count", count.into())])
}

/// The button before the count is known.
pub(crate) const SETTINGS_OK_PLAIN: Msg = msg("copy-settings-ok-plain");
/// The working button.
pub(crate) const COPYING: Msg = msg("copy-copying");

/// The toast after a copy.
pub(crate) fn settings_copied(count: usize, to: &str) -> String {
    tr_with(
        "copy-settings-copied",
        &[("count", count.into()), ("to", to.into())],
    )
}

/// Cancel.
pub(crate) const CANCEL: Msg = msg("copy-cancel");
/// The plan couldn't be read.
pub(crate) const PLAN_FAILED: Msg = msg("copy-plan-failed");

/// "Copy sign-in to…"'s title.
pub(crate) const SIGN_IN_TITLE: Msg = msg("copy-sign-in-title");

/// What it does.
pub(crate) fn sign_in_body(from: &str) -> String {
    tr_with("copy-sign-in-body", &[("from", from.into())])
}

/// The what picker's label.
pub(crate) const WHAT: Msg = msg("copy-what");
/// GitHub's note.
pub(crate) const GITHUB_NOTE: Msg = msg("copy-github-note");
/// Its note.
pub(crate) const GITLAB_NOTE: Msg = msg("copy-gitlab-note");
/// Its second note: a browser sign-in's token expires on the target.
pub(crate) const GITLAB_OAUTH_NOTE: Msg = msg("copy-gitlab-oauth-note");
/// Its third note: the target's environment token wins.
pub(crate) const GITLAB_ENVIRONMENT_NOTE: Msg = msg("copy-gitlab-environment-note");
/// The host field's label.
pub(crate) const GITLAB_HOST: Msg = msg("copy-gitlab-host");
/// Under the host field while it holds no host.
pub(crate) const GITLAB_HOST_MISSING: Msg = msg("copy-gitlab-host-missing");

/// The GitLab sign-in's name in the toast, with its `host`.
pub(crate) fn gitlab_named(host: &str) -> String {
    tr_with("copy-gitlab-named", &[("host", host.into())])
}

/// Linear's row.
pub(crate) const LINEAR: &str = "Linear";
/// Its note.
pub(crate) const LINEAR_NOTE: Msg = msg("copy-linear-note");

/// Infisical's brand name, its mark's tooltip.
pub(crate) const INFISICAL: &str = "Infisical";

/// The name of an Infisical sign-in in sentences and the toast.
pub(crate) fn infisical(label: &str) -> String {
    tr_with("copy-infisical", &[("label", label.into())])
}

/// Its note.
pub(crate) const INFISICAL_NOTE: Msg = msg("copy-infisical-note");

/// The weaker file store's warning.
pub(crate) fn file_store(to: &str) -> String {
    tr_with("copy-file-store", &[("to", to.into())])
}

/// The button.
pub(crate) const SIGN_IN_OK: Msg = msg("copy-sign-in-ok");

/// The toast after a copy.
pub(crate) fn sign_in_copied(what: &str, to: &str) -> String {
    tr_with(
        "copy-sign-in-copied",
        &[("what", what.into()), ("to", to.into())],
    )
}

/// The toast after Linear's own sign-in.
pub(crate) fn linear_connected(to: &str) -> String {
    tr_with("copy-linear-connected", &[("to", to.into())])
}

/// Waiting for the browser.
pub(crate) const WAITING_BROWSER: Msg = msg("copy-waiting-browser");
/// Nothing to copy.
pub(crate) const NO_SIGN_INS: Msg = msg("copy-no-sign-ins");

/// The Open in menu's note for a Workspace on another computer.
pub(crate) const REMOTE_NOTE: Msg = msg("copy-remote-note");
