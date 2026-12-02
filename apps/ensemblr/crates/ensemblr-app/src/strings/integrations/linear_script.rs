//! The words of Linear's Work on issue custom script (phase 26): the
//! Settings row, its confirmation, and why an issue Linear handed over
//! was refused.
use std::path::Path;

use crate::strings::{msg, tr, tr_with};
use ensemblr_client::integrations::{IntegrationsFailure, LinearScriptKind, LinearScriptState};
use ensemblr_lang::Msg;

/// The Linear page where **Custom script** is turned on.
pub(crate) const LINEAR_SETTINGS_URL: &str =
    "https://linear.app/settings/account/code-and-reviews/coding-tools";

/// The row's title.
pub(crate) const TITLE: Msg = msg("integrations-linear-script-title");
/// The row's note: Custom script is also a switch on Linear's side.
pub(crate) const TURN_ON: Msg = msg("integrations-linear-script-turn-on");
/// The link to Linear's coding tools settings.
pub(crate) const OPEN_LINEAR: Msg = msg("integrations-linear-script-open-linear");
/// While the file is being read.
pub(crate) const CHECKING: Msg = msg("integrations-linear-script-checking");
/// While the file is being written.
pub(crate) const WORKING: Msg = msg("integrations-linear-script-working");
/// The question before another command is replaced.
pub(crate) const REPLACE_TITLE: Msg = msg("integrations-linear-script-replace-title");
/// The toast after the command wrote the entry.
pub(crate) const DONE: Msg = msg("integrations-linear-script-done");

/// What the row says about the file's `state`, under its title: a path that
/// matters (another command, another Ensemblr, an unreadable file) is named
/// in the sentence.
pub(crate) fn line(state: &LinearScriptState) -> String {
    match &state.kind {
        LinearScriptKind::Missing => tr("integrations-linear-script-missing").to_owned(),
        LinearScriptKind::Ensemblr => tr("integrations-linear-script-ensemblr").to_owned(),
        LinearScriptKind::OtherEnsemblr { path } => tr_with(
            "integrations-linear-script-other-ensemblr",
            &[path_arg(path)],
        ),
        LinearScriptKind::Other { path } => {
            tr_with("integrations-linear-script-other", &[path_arg(path)])
        }
        LinearScriptKind::Unreadable => tr_with(
            "integrations-linear-script-unreadable",
            &[path_arg(&state.path)],
        ),
    }
}

/// What the confirmation says before another program's command is
/// replaced: the command's `path`, the backup and what stays.
pub(crate) fn replace_body(path: &Path) -> String {
    tr_with("integrations-linear-script-replace-body", &[path_arg(path)])
}

/// A message's `$path` argument: `path`, written out.
fn path_arg(path: &Path) -> (&'static str, ensemblr_lang::Arg) {
    ("path", path.display().to_string().into())
}

/// Writes the entry into a file with none.
pub(crate) const SET_UP: Msg = msg("integrations-linear-script-set-up");
/// Writes the entry again, over Ensemblr's own.
pub(crate) const SET_UP_AGAIN: Msg = msg("integrations-linear-script-set-up-again");
/// Points an Ensemblr at another path to this install.
pub(crate) const UPDATE: Msg = msg("integrations-linear-script-update");
/// Replaces another program's command; also the confirmation's button.
pub(crate) const REPLACE: Msg = msg("integrations-linear-script-replace");

/// The row's button for `kind`: `None` when the file can't be written.
pub(crate) fn button(kind: &LinearScriptKind) -> Option<&'static str> {
    match kind {
        LinearScriptKind::Missing => Some(SET_UP.get()),
        LinearScriptKind::Ensemblr => Some(SET_UP_AGAIN.get()),
        LinearScriptKind::OtherEnsemblr { .. } => Some(UPDATE.get()),
        LinearScriptKind::Other { .. } => Some(REPLACE.get()),
        LinearScriptKind::Unreadable => None,
    }
}

/// Why `failure` refused an issue or the file, in the words of a toast.
/// `projects` names the Projects a [`IntegrationsFailure::SeveralProjectsForIssue`]
/// lists, when the caller knows them.
pub(crate) fn refusal(failure: &IntegrationsFailure, projects: Option<&str>) -> String {
    use IntegrationsFailure as F;
    match failure {
        F::LinearIssueNotFound { identifier } => tr_with(
            "integrations-linear-script-refused-not-found",
            &[("identifier", identifier.as_str().into())],
        ),
        F::LinearIssueAmbiguous { identifier } => tr_with(
            "integrations-linear-script-refused-ambiguous",
            &[("identifier", identifier.as_str().into())],
        ),
        F::NoProjectForIssue { identifier } => tr_with(
            "integrations-linear-script-refused-no-project",
            &[("identifier", identifier.as_str().into())],
        ),
        F::SeveralProjectsForIssue { identifier, .. } => match projects {
            Some(projects) => tr_with(
                "integrations-linear-script-refused-several-projects",
                &[
                    ("identifier", identifier.as_str().into()),
                    ("projects", projects.into()),
                ],
            ),
            None => tr_with(
                "integrations-linear-script-refused-several-projects-unnamed",
                &[("identifier", identifier.as_str().into())],
            ),
        },
        F::LinearScriptOtherCommand { path } => tr_with(
            "integrations-linear-script-refused-other-command",
            &[path_arg(path)],
        ),
        F::LinearScriptUnreadable { path } => tr_with(
            "integrations-linear-script-refused-unreadable",
            &[("path", path.display().to_string().into())],
        ),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_client::integrations::IntegrationsFailure as F;

    use super::refusal;
    use crate::strings::tr;

    #[test]
    fn each_refusal_names_the_issue_or_the_file() {
        let identifier = "ENG-7".to_owned();
        let said = [
            refusal(
                &F::LinearIssueNotFound {
                    identifier: identifier.clone(),
                },
                None,
            ),
            refusal(
                &F::LinearIssueAmbiguous {
                    identifier: identifier.clone(),
                },
                None,
            ),
            refusal(
                &F::NoProjectForIssue {
                    identifier: identifier.clone(),
                },
                None,
            ),
            refusal(
                &F::SeveralProjectsForIssue {
                    identifier,
                    projects: Vec::new(),
                },
                Some("Alpha, Beta"),
            ),
        ];
        for text in said {
            assert!(text.contains("ENG-7"), "{text}");
        }
        let unreadable = refusal(
            &F::LinearScriptUnreadable {
                path: PathBuf::from("/home/me/.linear/coding-tools.json"),
            },
            None,
        );
        assert!(unreadable.contains("coding-tools.json"), "{unreadable}");
    }

    #[test]
    fn another_programs_command_has_its_own_refusal_naming_it() {
        let said = refusal(
            &F::LinearScriptOtherCommand {
                path: PathBuf::from("/bin/other"),
            },
            None,
        );
        assert!(said.contains("/bin/other"), "{said}");
        assert_ne!(said, tr("integrations-linear-script-missing"));
    }

    #[test]
    fn several_projects_name_them_when_known() {
        let failure = F::SeveralProjectsForIssue {
            identifier: "ENG-7".to_owned(),
            projects: Vec::new(),
        };
        assert!(refusal(&failure, Some("Alpha, Beta")).contains("Alpha, Beta"));
        assert!(!refusal(&failure, None).contains("Alpha"));
    }
}
