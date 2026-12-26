//! The Repository panes' words (phase 15, Builder A; ADR 0115): one
//! function or constant per thing named. `backticked` parts are paths,
//! branches and commands, which the panes set in the code font.

use std::path::Path;

use ensemblr_client::settings::RepoKey;
use ensemblr_core::layers::Provenance;
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::settings::RunMode;
use ensemblr_lang::Msg;
use serde_json::Value;

use crate::strings::{msg, tr, tr_with};

/// No Project is picked yet.
pub(crate) const NO_PROJECT: Msg = msg("repo-settings-no-project");

/// The settings are on their way.
pub(crate) const LOADING: Msg = msg("repo-settings-loading");

/// Where the values come from, over a pane: the file read, the checkout's
/// or the one on a Workspace's `branch`, and the other layers.
pub(crate) fn reading(branch: Option<&str>) -> String {
    match branch {
        Some(branch) => tr_with("repo-settings-reading-branch", &[("branch", branch.into())]),
        None => tr("repo-settings-reading-checkout").to_owned(),
    }
}

/// The project has no `.ensemblr/settings.toml`.
pub(crate) const NO_FILE: Msg = msg("repo-settings-no-file");

/// The file doesn't parse, so its values are ignored and nothing writes to
/// it.
pub(crate) fn unparseable(line: u32, column: u32) -> String {
    tr_with(
        "repo-settings-unparseable",
        &[("line", line.into()), ("column", column.into())],
    )
}

/// A layer's name, as a row says where its value comes from.
pub(crate) fn source(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::WorktreeInclude => tr("repo-settings-source-worktreeinclude"),
        Provenance::Committed => tr("repo-settings-source-committed"),
        Provenance::Personal => tr("repo-settings-source-personal"),
        Provenance::UserRule => tr("repo-settings-source-user-rule"),
        Provenance::UserDefault => tr("repo-settings-source-user-default"),
        Provenance::BuiltIn => tr("repo-settings-source-built-in"),
    }
}

/// What a layered row leads with, right over the user's own field: the
/// `value` in effect, as [`shown`] writes it, and the place it comes from.
pub(crate) fn in_effect(value: &str, provenance: Provenance) -> String {
    let from = match provenance {
        Provenance::BuiltIn => tr("repo-settings-in-effect-default"),
        Provenance::Personal => tr("repo-settings-in-effect-override"),
        other => source(other),
    };
    tr_with(
        "repo-settings-in-effect",
        &[("value", value.into()), ("from", from.into())],
    )
}

/// The small label over the user's own field on a layered row.
pub(crate) const YOUR_OVERRIDE: Msg = msg("repo-settings-your-override");
/// The disclosure that lists every layer of a key.
pub(crate) fn layers_toggle(count: usize, open: bool) -> String {
    if open {
        tr("repo-settings-layers-hide").to_owned()
    } else {
        tr_with("repo-settings-layers-show", &[("count", count.into())])
    }
}

/// One layer in that list, `winning` when its value is the one in effect.
pub(crate) fn layer_line(provenance: Provenance, value: &str, winning: bool) -> String {
    let source = match provenance {
        Provenance::Personal => tr("repo-settings-layer-yours"),
        Provenance::Committed => tr("repo-settings-source-committed"),
        other => source(other),
    };
    let args = [("source", source.into()), ("value", value.into())];
    if winning {
        tr_with("repo-settings-layer-line-winning", &args)
    } else {
        tr_with("repo-settings-layer-line", &args)
    }
}

/// `value` of `key` as a line of text says it: text and lists in the code
/// font, words as words.
pub(crate) fn shown(key: RepoKey, value: &Value) -> String {
    match value {
        Value::String(_) if matches!(key, RepoKey::RunMode | RepoKey::PermissionMode) => {
            self::value(key, value)
        }
        Value::String(_) | Value::Array(_) => format!("`{}`", self::value(key, value)),
        _ => self::value(key, value),
    }
}

/// `value` of `key` as a row says it.
pub(crate) fn value(key: RepoKey, value: &Value) -> String {
    match (key, value) {
        (RepoKey::RunMode, Value::String(mode)) => run_mode_word(mode).to_owned(),
        (RepoKey::PermissionMode, Value::String(mode)) => mode_word(mode).to_owned(),
        (_, Value::String(text)) => text.clone(),
        (_, Value::Bool(true)) => tr("repo-settings-value-on").to_owned(),
        (_, Value::Bool(false)) => tr("repo-settings-value-off").to_owned(),
        (_, Value::Array(items)) if items.is_empty() => {
            tr("repo-settings-value-nothing").to_owned()
        }
        (_, Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map_or_else(|| item.to_string(), str::to_owned)
            })
            .collect::<Vec<_>>()
            .join(", "),
        (_, Value::Object(names)) => variables(names.len()),
        (_, other) => other.to_string(),
    }
}

/// How many variables.
pub(crate) fn variables(count: usize) -> String {
    tr_with("repo-settings-variables", &[("count", count.into())])
}

/// A run mode's word, from its settings.toml spelling.
fn run_mode_word(mode: &str) -> &'static str {
    match mode {
        "nonconcurrent" => run_mode(RunMode::Nonconcurrent).0,
        _ => run_mode(RunMode::Concurrent).0,
    }
}

/// A permission mode's word, from its settings.toml spelling.
fn mode_word(mode: &str) -> &'static str {
    PermissionMode::ALL
        .into_iter()
        .find(|known| serde_json::to_value(known).is_ok_and(|word| word == mode))
        .map_or("", |known| permission_mode(known).0)
}

// The Git pane.

/// Its sections.
pub(crate) const BRANCHES: Msg = msg("repo-settings-branches");
/// Archive and merge.
pub(crate) const ARCHIVE_AND_MERGE: Msg = msg("repo-settings-archive-and-merge");
/// Push and issues.
pub(crate) const UPSTREAM: Msg = msg("repo-settings-upstream");
/// New workspaces' files.
pub(crate) const NEW_WORKSPACES: Msg = msg("repo-settings-new-workspaces");

/// A Git key's label and the line under it.
pub(crate) fn git_key(key: RepoKey) -> (&'static str, &'static str) {
    match key {
        RepoKey::BranchFrom => (
            tr("repo-settings-git-branch-from"),
            tr("repo-settings-git-branch-from-hint"),
        ),
        RepoKey::BranchPrefix => (
            tr("repo-settings-git-branch-prefix"),
            tr("repo-settings-git-branch-prefix-hint"),
        ),
        RepoKey::RemoteOrigin => (
            tr("repo-settings-git-remote"),
            tr("repo-settings-git-remote-hint"),
        ),
        RepoKey::DeleteLocalBranchOnArchive => (
            tr("repo-settings-git-delete-branch"),
            tr("repo-settings-git-delete-branch-hint"),
        ),
        RepoKey::ArchiveAfterMerge => (
            tr("repo-settings-git-archive-after-merge"),
            tr("repo-settings-git-archive-after-merge-hint"),
        ),
        RepoKey::UpdateBaseAfterMerge => (
            tr("repo-settings-git-update-base"),
            tr("repo-settings-git-update-base-hint"),
        ),
        RepoKey::SetUpstreamOnPush => (
            tr("repo-settings-git-set-upstream"),
            tr("repo-settings-git-set-upstream-hint"),
        ),
        RepoKey::ShowUpstreamIssues => (
            tr("repo-settings-git-upstream-issues"),
            tr("repo-settings-git-upstream-issues-hint"),
        ),
        RepoKey::FilesToCopy => (
            tr("repo-settings-git-files-to-copy"),
            tr("repo-settings-git-files-to-copy-hint"),
        ),
        _ => ("", ""),
    }
}

/// What a text field holds while it is empty: what it falls back to.
pub(crate) fn falls_back_to(value: Option<&str>) -> String {
    match value {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => tr("repo-settings-not-set").to_owned(),
    }
}

/// Branch from's first choice, which leaves it to the layers below: what
/// they set, else the Project's default branch.
pub(crate) fn branch_from_default(fallback: Option<&str>) -> (String, &'static str) {
    match fallback {
        Some(branch) if !branch.is_empty() => (
            tr_with(
                "repo-settings-branch-from-default",
                &[("branch", branch.into())],
            ),
            tr("repo-settings-branch-from-default-hint"),
        ),
        _ => (
            tr("repo-settings-branch-from-project-default").to_owned(),
            tr("repo-settings-branch-from-project-default-hint"),
        ),
    }
}

/// The three choices of a switch a layer below may decide: the fallback,
/// on, off.
pub(crate) fn follow(fallback: Option<bool>) -> (String, &'static str) {
    let label = match fallback {
        Some(true) => tr("repo-settings-follow-on"),
        Some(false) => tr("repo-settings-follow-off"),
        None => tr("repo-settings-follow"),
    };
    (label.to_owned(), tr("repo-settings-follow-hint"))
}

/// A switch's own choice.
pub(crate) fn switch(on: bool) -> (&'static str, &'static str) {
    if on {
        (
            tr("repo-settings-switch-on"),
            tr("repo-settings-switch-hint"),
        )
    } else {
        (
            tr("repo-settings-switch-off"),
            tr("repo-settings-switch-hint"),
        )
    }
}

/// The same, writing the committed file.
pub(crate) fn committed_switch(on: bool) -> (&'static str, &'static str) {
    if on {
        (
            tr("repo-settings-switch-on"),
            tr("repo-settings-committed-switch-hint"),
        )
    } else {
        (
            tr("repo-settings-switch-off"),
            tr("repo-settings-committed-switch-hint"),
        )
    }
}

// The Scripts pane.

/// The row that names the Workspace written to.
pub(crate) const WRITES_TO: (Msg, Msg) = (
    msg("repo-settings-writes-to"),
    msg("repo-settings-writes-to-hint"),
);

/// A Workspace picker with none chosen.
pub(crate) const CHOOSE_WORKSPACE: Msg = msg("repo-settings-choose-workspace");
/// The default run script picker with none set.
pub(crate) const NO_DEFAULT_SCRIPT: Msg = msg("repo-settings-no-default-script");

/// A Workspace in that picker.
pub(crate) fn on_branch(branch: &str) -> String {
    tr_with("repo-settings-on-branch", &[("branch", branch.into())])
}

/// How many characters of a branch a picker's line keeps: one line of
/// its menu, after "On branch ".
const BRANCH_CHARS: usize = 30;

/// [`on_branch`] on one line: a long branch cut in its middle, its start
/// and its end kept.
pub(crate) fn on_branch_short(branch: &str) -> String {
    on_branch(&middle_cut(branch, BRANCH_CHARS))
}

/// `text` at most `most` characters, cut in its middle with an ellipsis.
pub(crate) fn middle_cut(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most || most < 3 {
        return text.to_owned();
    }
    let kept = most - 1;
    let head = kept / 2;
    let tail = kept - head;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

/// No live Workspace to write `[scripts]` onto.
pub(crate) const NO_WORKSPACE_TITLE: Msg = msg("repo-settings-no-workspace-title");

/// Why.
pub(crate) const NO_WORKSPACE: Msg = msg("repo-settings-no-workspace");

/// Make one, and stay here to write to it.
pub(crate) const NEW_WORKSPACE: Msg = msg("repo-settings-new-workspace");

/// The same button while the Workspace is being made.
pub(crate) const CREATING_WORKSPACE: Msg = msg("repo-settings-creating-workspace");

/// The lifecycle section.
pub(crate) const LIFECYCLE: Msg = msg("repo-settings-lifecycle");

/// The setup script's row.
pub(crate) const SETUP: (Msg, Msg) = (msg("repo-settings-setup"), msg("repo-settings-setup-hint"));

/// The archive script's row.
pub(crate) const ARCHIVE: (Msg, Msg) = (
    msg("repo-settings-archive"),
    msg("repo-settings-archive-hint"),
);

/// A command field's empty text.
pub(crate) const NO_COMMAND: Msg = msg("repo-settings-no-command");

/// `run_mode`'s row.
pub(crate) const RUN_MODE: (Msg, Msg) = (
    msg("repo-settings-run-mode"),
    msg("repo-settings-run-mode-hint"),
);

/// A run mode's name and the line under it.
pub(crate) fn run_mode(mode: RunMode) -> (&'static str, &'static str) {
    match mode {
        RunMode::Concurrent => (
            tr("repo-settings-run-mode-concurrent"),
            tr("repo-settings-run-mode-concurrent-hint"),
        ),
        RunMode::Nonconcurrent => (
            tr("repo-settings-run-mode-nonconcurrent"),
            tr("repo-settings-run-mode-nonconcurrent-hint"),
        ),
    }
}

/// `auto_run_after_setup`'s row.
pub(crate) const AUTO_RUN: (Msg, Msg) = (
    msg("repo-settings-auto-run"),
    msg("repo-settings-auto-run-hint"),
);

/// The run scripts' section and the line under it.
pub(crate) const RUN_SCRIPTS: Msg = msg("repo-settings-run-scripts");

/// The line under it.
pub(crate) const RUN_SCRIPTS_LINE: Msg = msg("repo-settings-run-scripts-line");

/// No run script yet.
pub(crate) const NO_RUN_SCRIPTS: Msg = msg("repo-settings-no-run-scripts");

/// A run script's line: whether it is the default, and where it is
/// available. The icon picker beside it shows the glyph, so the line
/// leaves it out.
pub(crate) fn run_script_line(default: bool, available_in: Option<&[String]>) -> Option<String> {
    let places = available_in.map(|places| places.join(", "));
    match (default, places) {
        (true, Some(places)) => Some(tr_with(
            "repo-settings-run-script-default-available",
            &[("places", places.into())],
        )),
        (true, None) => Some(tr("repo-settings-run-script-default").to_owned()),
        (false, Some(places)) => Some(tr_with(
            "repo-settings-run-script-available",
            &[("places", places.into())],
        )),
        (false, None) => None,
    }
}

/// The default script's row.
pub(crate) const DEFAULT_SCRIPT: (Msg, Msg) = (
    msg("repo-settings-default-script"),
    msg("repo-settings-default-script-hint"),
);

/// The icon picker's tooltip: what it is and which icon it shows.
pub(crate) fn icon_tip(name: &str) -> String {
    tr_with("repo-settings-icon-tip", &[("icon", icon(name).into())])
}

/// The icon picker's name for an icon: `shield-check` reads "Shield check".
pub(crate) fn icon(name: &str) -> String {
    let spaced = name.replace('-', " ");
    let mut letters = spaced.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// Remove a run script.
pub(crate) fn remove(name: &str) -> String {
    tr_with("repo-settings-remove", &[("name", name.into())])
}

/// The question before removing a run script.
pub(crate) fn remove_question(name: &str) -> String {
    tr_with("repo-settings-remove-question", &[("name", name.into())])
}

/// The remove button.
pub(crate) const REMOVE: Msg = msg("repo-settings-remove-button");
/// Shown when a new script has no name.
pub(crate) const NEEDS_NAME: Msg = msg("repo-settings-needs-name");
/// Shown when a new script has no command.
pub(crate) const NEEDS_COMMAND: Msg = msg("repo-settings-needs-command");
/// Shown when a new script's name is already used.
pub(crate) const NAME_TAKEN: Msg = msg("repo-settings-name-taken");
/// A request made while the computer that holds the Project isn't connected.
pub(crate) const NOT_CONNECTED: Msg = msg("repo-settings-not-connected");
/// An edit made from a read the settings file no longer matches.
pub(crate) const SCRIPTS_CHANGED: Msg = msg("repo-settings-scripts-changed");
/// The line under the question before removing a run script.
pub(crate) const REMOVE_SCRIPT_LINE: Msg = msg("repo-settings-remove-script-line");

/// The new script's fields.
pub(crate) const NEW_NAME: Msg = msg("repo-settings-new-name");
/// Its command.
pub(crate) const NEW_COMMAND: Msg = msg("repo-settings-new-command");
/// Add it.
pub(crate) const ADD: Msg = msg("repo-settings-add");
/// The new script's row.
pub(crate) const ADD_SCRIPT: (Msg, Msg) = (
    msg("repo-settings-add-script"),
    msg("repo-settings-add-script-hint"),
);

// The Settings file pane.

/// The status section.
pub(crate) const STRANDED_SECTION: Msg = msg("repo-settings-stranded-section");

/// The checkout's file has edits on no branch.
pub(crate) const STRANDED: Msg = msg("repo-settings-stranded");

/// Nothing stranded.
pub(crate) const NOT_STRANDED: Msg = msg("repo-settings-not-stranded");

/// The workspace picker's row here.
pub(crate) const PUBLISH_TO: (Msg, Msg) = (
    msg("repo-settings-publish-to"),
    msg("repo-settings-publish-to-hint"),
);

/// Preview the merge.
pub(crate) const PREVIEW: Msg = msg("repo-settings-preview");

/// Publish onto `workspace`.
pub(crate) fn publish(workspace: &str) -> String {
    tr_with("repo-settings-publish", &[("workspace", workspace.into())])
}

/// What the preview's diff is.
pub(crate) fn preview_heading(workspace: &str) -> String {
    tr_with(
        "repo-settings-preview-heading",
        &[("workspace", workspace.into())],
    )
}

/// The merge changes nothing.
pub(crate) fn nothing_to_merge(workspace: &str) -> String {
    tr_with(
        "repo-settings-nothing-to-merge",
        &[("workspace", workspace.into())],
    )
}

/// The merge conflicts.
pub(crate) fn conflicted(count: u32, workspace: &str) -> String {
    tr_with(
        "repo-settings-conflicted",
        &[("count", count.into()), ("workspace", workspace.into())],
    )
}

/// Published, with where the old file is.
pub(crate) fn published(workspace: &str, snapshot: &Path) -> String {
    tr_with(
        "repo-settings-published",
        &[
            ("workspace", workspace.into()),
            ("path", snapshot.display().to_string().into()),
        ],
    )
}

/// The restore row.
pub(crate) const RESTORE: (Msg, Msg) = (
    msg("repo-settings-restore"),
    msg("repo-settings-restore-hint"),
);

/// Its button.
pub(crate) const RESTORE_BUTTON: Msg = msg("repo-settings-restore-button");

/// The question before it.
pub(crate) const RESTORE_QUESTION: Msg = msg("repo-settings-restore-question");

/// Confirm.
pub(crate) const RESTORE_CONFIRM: Msg = msg("repo-settings-restore-confirm");

/// Cancel.
pub(crate) const CANCEL: Msg = msg("repo-settings-cancel");

/// Restored, with where the edited copy is.
pub(crate) fn restored(snapshot: &Path) -> String {
    tr_with(
        "repo-settings-restored",
        &[("path", snapshot.display().to_string().into())],
    )
}

// The Actions pane.

/// The line over the prompts.
pub(crate) const ACTIONS_LINE: Msg = msg("repo-settings-actions-line");

/// The prompts' section.
pub(crate) const PROMPTS: Msg = msg("repo-settings-prompts");

/// A prompt's label and the line under it.
pub(crate) fn prompt(key: PromptKey) -> (&'static str, &'static str) {
    match key {
        PromptKey::CodeReview => (
            tr("repo-settings-prompt-code-review"),
            tr("repo-settings-prompt-code-review-hint"),
        ),
        PromptKey::CreatePr => (
            tr("repo-settings-prompt-create-pr"),
            tr("repo-settings-prompt-create-pr-hint"),
        ),
        PromptKey::FixErrors => (
            tr("repo-settings-prompt-fix-errors"),
            tr("repo-settings-prompt-fix-errors-hint"),
        ),
        PromptKey::ResolveConflicts => (
            tr("repo-settings-prompt-resolve-conflicts"),
            tr("repo-settings-prompt-resolve-conflicts-hint"),
        ),
        PromptKey::BranchRename => (
            tr("repo-settings-prompt-branch-rename"),
            tr("repo-settings-prompt-branch-rename-hint"),
        ),
        PromptKey::General => (
            tr("repo-settings-prompt-general"),
            tr("repo-settings-prompt-general-hint"),
        ),
    }
}

/// The committed text's label.
pub(crate) const SHARED: Msg = msg("repo-settings-shared");

/// The chip of a prompt whose committed text applies.
pub(crate) const FROM_SETTINGS_TOML: Msg = msg("repo-settings-from-settings-toml");

/// Where the shared text comes from instead, when it isn't committed.
pub(crate) fn shared_from(provenance: Provenance) -> String {
    tr_with(
        "repo-settings-shared-from",
        &[("source", source(provenance).into())],
    )
}

/// No shared text.
pub(crate) const NO_SHARED: Msg = msg("repo-settings-no-shared");

/// The user's own text's label.
pub(crate) const YOURS_LABEL: Msg = msg("repo-settings-yours-label");

/// The user's own text's empty field.
pub(crate) const YOURS_PLACEHOLDER: Msg = msg("repo-settings-yours-placeholder");

/// The user's own text wins.
pub(crate) const YOURS_WINS: Msg = msg("repo-settings-yours-wins");

// The Security pane.

/// The section.
pub(crate) const PERMISSION_MODE: Msg = msg("repo-settings-permission-mode");

/// The line under it.
pub(crate) const PERMISSION_LINE: Msg = msg("repo-settings-permission-line");

/// Following the lower layers, which give `mode` now.
pub(crate) fn follow_mode(mode: Option<PermissionMode>) -> (String, &'static str) {
    let label = mode.map_or_else(
        || tr("repo-settings-follow-config").to_owned(),
        |mode| {
            tr_with(
                "repo-settings-follow-config-mode",
                &[("mode", permission_mode(mode).0.into())],
            )
        },
    );
    (label, tr("repo-settings-follow-config-hint"))
}

/// A Permission mode's name and the line under it.
pub(crate) fn permission_mode(mode: PermissionMode) -> (&'static str, &'static str) {
    match mode {
        PermissionMode::WorkspaceTrusted => (
            tr("repo-settings-mode-workspace-trusted"),
            tr("repo-settings-mode-workspace-trusted-hint"),
        ),
        PermissionMode::ApprovalRequired => (
            tr("repo-settings-mode-approval-required"),
            tr("repo-settings-mode-approval-required-hint"),
        ),
        PermissionMode::ReadOnly => (
            tr("repo-settings-mode-read-only"),
            tr("repo-settings-mode-read-only-hint"),
        ),
    }
}

// The Environment pane.

/// The variables in effect.
pub(crate) const IN_EFFECT: Msg = msg("repo-settings-variables-in-effect");

/// The line under them.
pub(crate) const IN_EFFECT_LINE: Msg = msg("repo-settings-variables-in-effect-line");

/// None.
pub(crate) const NO_VARIABLES: Msg = msg("repo-settings-no-variables");

/// A variable's source, and whether a higher layer hides the user's.
pub(crate) fn variable_source(provenance: Provenance, shadowed: bool) -> String {
    let from = match provenance {
        Provenance::Personal => tr("repo-settings-variable-yours").to_owned(),
        other => tr_with(
            "repo-settings-variable-from",
            &[("source", source(other).into())],
        ),
    };
    if shadowed {
        tr_with("repo-settings-variable-shadowed", &[("from", from.into())])
    } else {
        from
    }
}

/// The user's own variables.
pub(crate) const YOURS: Msg = msg("repo-settings-yours");

/// The line under them.
pub(crate) const YOURS_LINE: Msg = msg("repo-settings-yours-line");

/// Their empty field.
pub(crate) const VARIABLES_PLACEHOLDER: &str = "RUST_LOG=debug";

/// A line that isn't `NAME=value`.
pub(crate) fn bad_variable(line: usize) -> String {
    tr_with("repo-settings-bad-variable", &[("line", line.into())])
}

#[cfg(test)]
mod icon_tests {
    #[test]
    fn an_icon_reads_as_words() {
        assert_eq!(super::icon("shield-check"), "Shield check");
        assert_eq!(super::icon("play"), "Play");
        assert_eq!(super::icon(""), "");
    }

    #[test]
    fn a_run_scripts_line_says_only_what_the_picker_doesnt() {
        assert_eq!(super::run_script_line(false, None), None);
        assert_eq!(
            super::run_script_line(true, None).as_deref(),
            Some("The default script.")
        );
    }
}

#[cfg(test)]
mod middle_tests {
    use super::middle_cut;

    #[test]
    fn a_long_branch_keeps_its_start_and_end_on_one_line() {
        let cut = middle_cut("you/fix-the-dock-height-at-the-minimum-window", 30);
        assert_eq!(cut.chars().count(), 30);
        assert!(cut.starts_with("you/fix-the-do"), "{cut}");
        assert!(cut.ends_with("minimum-window"), "{cut}");
        assert_eq!(middle_cut("you/landing-card", 30), "you/landing-card");
    }
}

/// The forge section's title.
pub(crate) const FORGE: Msg = msg("repo-settings-forge");

/// The forge row's label and the line under it.
pub(crate) fn forge_row() -> (&'static str, &'static str) {
    (
        tr("repo-settings-git-forge"),
        tr("repo-settings-git-forge-hint"),
    )
}

/// A forge setting's name and the line under it, in the row's picker.
pub(crate) fn forge_choice(
    setting: ensemblr_core::forge::ForgeSetting,
) -> (&'static str, &'static str) {
    use ensemblr_core::forge::ForgeSetting;
    match setting {
        ForgeSetting::Auto => (
            tr("repo-settings-git-forge-auto"),
            tr("repo-settings-git-forge-auto-line"),
        ),
        ForgeSetting::Github => (
            tr("repo-settings-git-forge-github"),
            tr("repo-settings-git-forge-github-line"),
        ),
        ForgeSetting::Gitlab => (
            tr("repo-settings-git-forge-gitlab"),
            tr("repo-settings-git-forge-gitlab-line"),
        ),
        ForgeSetting::None => (
            tr("repo-settings-git-forge-none"),
            tr("repo-settings-git-forge-none-line"),
        ),
    }
}
