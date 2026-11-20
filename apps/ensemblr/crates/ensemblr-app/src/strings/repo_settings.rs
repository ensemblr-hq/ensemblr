//! The Repository panes' words (phase 15, Builder A; ADR 0115): one
//! function or constant per thing named. `backticked` parts are paths,
//! branches and commands, which the panes set in the code font.

use std::path::Path;

use ensemblr_client::settings::RepoKey;
use ensemblr_core::layers::Provenance;
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::settings::RunMode;
use serde_json::Value;

/// No Project is picked yet.
pub(crate) const NO_PROJECT: &str = "Choose a Project in the list on the left to see its settings.";

/// The settings are on their way.
pub(crate) const LOADING: &str = "Reading the Project's settings…";

/// Where the values come from, over a pane: the file read, the checkout's
/// or the one on a Workspace's `branch`, and the other layers.
pub(crate) fn reading(branch: Option<&str>) -> String {
    let file = branch.map_or_else(
        || "in the Project's checkout".to_owned(),
        |branch| format!("on `{branch}`"),
    );
    format!(
        "Values come from `.ensemblr/settings.toml` {file}, your own settings for this Project \
         and config.json."
    )
}

/// The project has no `.ensemblr/settings.toml`.
pub(crate) const NO_FILE: &str = "The Project commits no `.ensemblr/settings.toml`, so the values come from your own settings for this Project and config.json.";

/// The file doesn't parse, so its values are ignored and nothing writes to
/// it.
pub(crate) fn unparseable(line: u32, column: u32) -> String {
    format!(
        "`.ensemblr/settings.toml` doesn't parse (line {line}, column {column}), so its values \
         are ignored and nothing writes to it until it's fixed."
    )
}

/// A layer's name, as a row says where its value comes from.
pub(crate) const fn source(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::WorktreeInclude => ".worktreeinclude",
        Provenance::Committed => "settings.toml",
        Provenance::Personal => "your own value",
        Provenance::UserRule => "a config.json rule",
        Provenance::UserDefault => "config.json",
        Provenance::BuiltIn => "the default",
    }
}

/// What a layered row leads with, right over the user's own field: the
/// `value` in effect, as [`shown`] writes it, and the place it comes from.
pub(crate) fn in_effect(value: &str, provenance: Provenance) -> String {
    let from = match provenance {
        Provenance::BuiltIn => "default",
        Provenance::Personal => "your override",
        other => source(other),
    };
    format!("In effect: {value} · {from}")
}

/// The small label over the user's own field on a layered row.
pub(crate) const YOUR_OVERRIDE: &str = "Your override";

/// The disclosure that lists every layer of a key.
pub(crate) fn layers_toggle(count: usize, open: bool) -> String {
    if open {
        "Hide where it comes from".to_owned()
    } else {
        format!("Set in {count} places")
    }
}

/// One layer in that list, `winning` when its value is the one in effect.
pub(crate) fn layer_line(provenance: Provenance, value: &str, winning: bool) -> String {
    let source = match provenance {
        Provenance::Personal => "Yours",
        Provenance::Committed => "settings.toml",
        other => source(other),
    };
    if winning {
        format!("{source}: {value}, in effect")
    } else {
        format!("{source}: {value}")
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
        (_, Value::Bool(true)) => "On".to_owned(),
        (_, Value::Bool(false)) => "Off".to_owned(),
        (_, Value::Array(items)) if items.is_empty() => "nothing".to_owned(),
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
    match count {
        1 => "1 variable".to_owned(),
        count => format!("{count} variables"),
    }
}

fn run_mode_word(mode: &str) -> &'static str {
    match mode {
        "nonconcurrent" => run_mode(RunMode::Nonconcurrent).0,
        _ => run_mode(RunMode::Concurrent).0,
    }
}

fn mode_word(mode: &str) -> &'static str {
    PermissionMode::ALL
        .into_iter()
        .find(|known| serde_json::to_value(known).is_ok_and(|word| word == mode))
        .map_or("", |known| permission_mode(known).0)
}

// The Git pane.

/// Its sections.
pub(crate) const BRANCHES: &str = "Branches";
/// Archive and merge.
pub(crate) const ARCHIVE_AND_MERGE: &str = "Archive and merge";
/// Push and issues.
pub(crate) const UPSTREAM: &str = "Push and issues";
/// New workspaces' files.
pub(crate) const NEW_WORKSPACES: &str = "New Workspaces";

/// A Git key's label and the line under it.
pub(crate) const fn git_key(key: RepoKey) -> (&'static str, &'static str) {
    match key {
        RepoKey::BranchFrom => ("Branch from", "New Workspaces fork from this branch."),
        RepoKey::BranchPrefix => (
            "Branch prefix",
            "Starts the name of every branch a Workspace cuts.",
        ),
        RepoKey::RemoteOrigin => ("Remote", "The remote Workspaces fetch from and push to."),
        RepoKey::DeleteLocalBranchOnArchive => (
            "Delete the branch on archive",
            "Archiving a Workspace deletes the local branch it cut. The remote branch stays.",
        ),
        RepoKey::ArchiveAfterMerge => (
            "Archive after merge",
            "A Workspace whose pull request merges is archived.",
        ),
        RepoKey::UpdateBaseAfterMerge => (
            "Update the base after merge",
            "A merge fast-forwards the local base branch. One with commits of its own is left alone.",
        ),
        RepoKey::SetUpstreamOnPush => (
            "Set the upstream on push",
            "A plain git push from a new Workspace sets its branch's upstream.",
        ),
        RepoKey::ShowUpstreamIssues => (
            "Upstream issues",
            "In a fork, issues come from the repository it was forked from.",
        ),
        RepoKey::FilesToCopy => (
            "Files to copy",
            "Ignored files a new Workspace gets from the checkout. Separate patterns with commas.",
        ),
        _ => ("", ""),
    }
}

/// What a text field holds while it is empty: what it falls back to.
pub(crate) fn falls_back_to(value: Option<&str>) -> String {
    match value {
        Some(value) if !value.is_empty() => value.to_owned(),
        _ => "Not set".to_owned(),
    }
}

/// Branch from's first choice, which leaves it to the layers below: what
/// they set, else the Project's default branch.
pub(crate) fn branch_from_default(fallback: Option<&str>) -> (String, &'static str) {
    match fallback {
        Some(branch) if !branch.is_empty() => (
            format!("Default ({branch})"),
            "Takes the branch from settings.toml or config.json.",
        ),
        _ => (
            "Project's default branch".to_owned(),
            "The branch the remote names as its default.",
        ),
    }
}

/// The three choices of a switch a layer below may decide: the fallback,
/// on, off.
pub(crate) fn follow(fallback: Option<bool>) -> (String, &'static str) {
    let label = match fallback {
        Some(true) => "Default (on)".to_owned(),
        Some(false) => "Default (off)".to_owned(),
        None => "Default".to_owned(),
    };
    (
        label,
        "Takes the value from settings.toml, config.json or the default.",
    )
}

/// A switch's own choice.
pub(crate) const fn switch(on: bool) -> (&'static str, &'static str) {
    if on {
        ("On", "For this Project, whatever config.json says.")
    } else {
        ("Off", "For this Project, whatever config.json says.")
    }
}

/// The same, writing the committed file.
pub(crate) const fn committed_switch(on: bool) -> (&'static str, &'static str) {
    if on {
        ("On", "Written to the Workspace's settings.toml.")
    } else {
        ("Off", "Written to the Workspace's settings.toml.")
    }
}

// The Scripts pane.

/// The row that names the Workspace written to.
pub(crate) const WRITES_TO: (&str, &str) = (
    "Writes to",
    "The Workspace whose settings.toml takes your changes. They reach the Project when its branch merges.",
);

/// A Workspace picker with none chosen.
pub(crate) const CHOOSE_WORKSPACE: &str = "Choose a Workspace";
/// The default run script picker with none set.
pub(crate) const NO_DEFAULT_SCRIPT: &str = "None";

/// A Workspace in that picker.
pub(crate) fn on_branch(branch: &str) -> String {
    format!("On branch {branch}")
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
pub(crate) const NO_WORKSPACE_TITLE: &str = "No Workspace to write to";

/// Why.
pub(crate) const NO_WORKSPACE: &str = "Scripts are saved in a Workspace's `.ensemblr/settings.toml` \
     and reach the Project when that branch merges. Ensemblr never writes the Project's own \
     checkout.";

/// Make one, and stay here to write to it.
pub(crate) const NEW_WORKSPACE: &str = "Create a Workspace for scripts";

/// The same button while the Workspace is being made.
pub(crate) const CREATING_WORKSPACE: &str = "Creating…";

/// The lifecycle section.
pub(crate) const LIFECYCLE: &str = "Lifecycle";

/// The setup script's row.
pub(crate) const SETUP: (&str, &str) = (
    "Setup",
    "Runs when a Workspace opens, unless nothing it depends on changed.",
);

/// The archive script's row.
pub(crate) const ARCHIVE: (&str, &str) = ("Archive", "Runs before a Workspace is archived.");

/// A command field's empty text.
pub(crate) const NO_COMMAND: &str = "No command";

/// `run_mode`'s row.
pub(crate) const RUN_MODE: (&str, &str) = (
    "Run scripts in",
    "Whether a Run script may run in several Workspaces at once.",
);

/// A run mode's name and the line under it.
pub(crate) const fn run_mode(mode: RunMode) -> (&'static str, &'static str) {
    match mode {
        RunMode::Concurrent => (
            "Several Workspaces at once",
            "Starting a script leaves it running elsewhere.",
        ),
        RunMode::Nonconcurrent => (
            "One Workspace at a time",
            "Starting a script stops it in the Workspace it runs in.",
        ),
    }
}

/// `auto_run_after_setup`'s row.
pub(crate) const AUTO_RUN: (&str, &str) = (
    "Run after setup",
    "Starts the default Run script once setup finishes.",
);

/// The run scripts' section and the line under it.
pub(crate) const RUN_SCRIPTS: &str = "Run scripts";

/// The line under it.
pub(crate) const RUN_SCRIPTS_LINE: &str = "Commands the Dock's Run tab starts.";

/// No run script yet.
pub(crate) const NO_RUN_SCRIPTS: &str = "No Run scripts yet.";

/// A run script's line: its icon, and whether it is the default.
pub(crate) fn run_script_line(default: bool, available_in: Option<&[String]>) -> Option<String> {
    // The icon picker beside it shows the glyph, so the line leaves it out.
    let places = available_in.map(|places| format!("Available in {}.", places.join(", ")));
    match (default, places) {
        (true, Some(places)) => Some(format!("The default script. {places}")),
        (true, None) => Some("The default script.".to_owned()),
        (false, places) => places,
    }
}

/// The default script's row.
pub(crate) const DEFAULT_SCRIPT: (&str, &str) = (
    "Default script",
    "The one the Dock starts first, and Run after setup starts.",
);

/// The icon picker's tooltip: what it is and which icon it shows.
pub(crate) fn icon_tip(name: &str) -> String {
    format!("Icon: {}", icon(name))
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
    format!("Remove {name}")
}

/// The question before removing a run script.
pub(crate) fn remove_question(name: &str) -> String {
    format!("Remove {name}?")
}

pub(crate) const REMOVE: &str = "Remove";
pub(crate) const NEEDS_NAME: &str = "Give the script a name.";
pub(crate) const NEEDS_COMMAND: &str = "Give the script a command to run.";
pub(crate) const NAME_TAKEN: &str = "A Run script already has that name.";
/// A request made while the computer that holds the Project isn't connected.
pub(crate) const NOT_CONNECTED: &str =
    "The computer that holds this Project isn't connected, so nothing was read or saved.";
/// A scripts edit made from a read the file no longer matches.
pub(crate) const SCRIPTS_CHANGED: &str =
    "The file changed since it was read, so nothing was saved. Make the change again.";
pub(crate) const REMOVE_SCRIPT_LINE: &str =
    "It goes from this Project's settings.toml. Add it again to bring it back.";

/// The new script's fields.
pub(crate) const NEW_NAME: &str = "Name";
/// Its command.
pub(crate) const NEW_COMMAND: &str = "Command";
/// Add it.
pub(crate) const ADD: &str = "Add";
/// The new script's row.
pub(crate) const ADD_SCRIPT: (&str, &str) = (
    "Add a Run script",
    "A name, such as dev, and the command it runs.",
);

// The Settings file pane.

/// The status section.
pub(crate) const STRANDED_SECTION: &str = "Edits in the checkout";

/// The checkout's file has edits on no branch.
pub(crate) const STRANDED: &str = "The checkout's `.ensemblr/settings.toml` has edits that aren't \
     on any branch. Publish them to a Workspace, and they reach the Project when its branch merges.";

/// Nothing stranded.
pub(crate) const NOT_STRANDED: &str =
    "The checkout's `.ensemblr/settings.toml` matches its last commit: nothing to publish.";

/// The workspace picker's row here.
pub(crate) const PUBLISH_TO: (&str, &str) = (
    "Publish to",
    "The Workspace whose settings.toml takes the checkout's edits.",
);

/// Preview the merge.
pub(crate) const PREVIEW: &str = "Preview merge";

/// Publish onto `workspace`.
pub(crate) fn publish(workspace: &str) -> String {
    format!("Publish to {workspace}")
}

/// What the preview's diff is.
pub(crate) fn preview_heading(workspace: &str) -> String {
    format!("These lines change in {workspace}'s settings.toml:")
}

/// The merge changes nothing.
pub(crate) fn nothing_to_merge(workspace: &str) -> String {
    format!("Nothing to merge: {workspace} already has these settings.")
}

/// The merge conflicts.
pub(crate) fn conflicted(count: u32, workspace: &str) -> String {
    let conflicts = if count == 1 {
        "1 conflict".to_owned()
    } else {
        format!("{count} conflicts")
    };
    format!("The merge has {conflicts}, so neither file changed. Edit {workspace}'s file by hand.")
}

/// Published, with where the old file is.
pub(crate) fn published(workspace: &str, snapshot: &Path) -> String {
    format!(
        "Published to {workspace}. Its file from before is at `{}`.",
        snapshot.display()
    )
}

/// The restore row.
pub(crate) const RESTORE: (&str, &str) = (
    "Restore the checkout's copy",
    "Puts the checkout's file back to its last commit, once the edits are safe on a branch.",
);

/// Its button.
pub(crate) const RESTORE_BUTTON: &str = "Restore";

/// The question before it.
pub(crate) const RESTORE_QUESTION: &str = "Put the checkout's `.ensemblr/settings.toml` back to \
     its last commit? A copy of the edited file is kept first.";

/// Confirm.
pub(crate) const RESTORE_CONFIRM: &str = "Restore";

/// Cancel.
pub(crate) const CANCEL: &str = "Cancel";

/// Restored, with where the edited copy is.
pub(crate) fn restored(snapshot: &Path) -> String {
    format!(
        "Restored. The checkout's edited copy is at `{}`.",
        snapshot.display()
    )
}

// The Actions pane.

/// The line over the prompts.
pub(crate) const ACTIONS_LINE: &str = "Your own text steers each action for you only. Your team \
     gets the shared text from settings.toml.";

/// The prompts' section.
pub(crate) const PROMPTS: &str = "Action prompts";

/// A prompt's label and the line under it.
pub(crate) const fn prompt(key: PromptKey) -> (&'static str, &'static str) {
    match key {
        PromptKey::CodeReview => ("Code review", "Steers the Review button."),
        PromptKey::CreatePr => ("Create pull request", "Steers Create pull request."),
        PromptKey::FixErrors => ("Fix errors", "Steers Fix errors."),
        PromptKey::ResolveConflicts => ("Resolve conflicts", "Steers Resolve conflicts."),
        PromptKey::BranchRename => ("Branch names", "Steers the names agents give branches."),
        PromptKey::General => (
            "Every new chat",
            "Goes before the first message of every new chat in this Project.",
        ),
    }
}

/// The committed text's label.
pub(crate) const SHARED: &str = "Shared in settings.toml";

/// The chip of a prompt whose committed text applies.
pub(crate) const FROM_SETTINGS_TOML: &str = "From settings.toml";

/// Where the shared text comes from instead, when it isn't committed.
pub(crate) fn shared_from(provenance: Provenance) -> String {
    format!("From {}", source(provenance))
}

/// No shared text.
pub(crate) const NO_SHARED: &str = "No shared text.";

/// The user's own text's label.
pub(crate) const YOURS_LABEL: &str = "Your text";

/// The user's own text's empty field.
pub(crate) const YOURS_PLACEHOLDER: &str = "Your own text for this action";

/// The user's own text wins.
pub(crate) const YOURS_WINS: &str = "Your text replaces the shared text for you only.";

// The Security pane.

/// The section.
pub(crate) const PERMISSION_MODE: &str = "Permission mode";

/// The line under it.
pub(crate) const PERMISSION_LINE: &str = "How far this Project's agents act without asking, on \
     this computer. A Workspace's own mode wins over it.";

/// Following the lower layers, which give `mode` now.
pub(crate) fn follow_mode(mode: Option<PermissionMode>) -> (String, &'static str) {
    let label = mode.map_or_else(
        || "Follow config.json".to_owned(),
        |mode| format!("Follow config.json: {}", permission_mode(mode).0),
    );
    (label, "The mode config.json gives this Project.")
}

/// A Permission mode's name and the line under it.
pub(crate) const fn permission_mode(mode: PermissionMode) -> (&'static str, &'static str) {
    match mode {
        PermissionMode::WorkspaceTrusted => (
            "Workspace trusted",
            "Work inside the Workspace runs freely; leaving it asks first.",
        ),
        PermissionMode::ApprovalRequired => ("Approval required", "Every write asks first."),
        PermissionMode::ReadOnly => ("Read only", "Agents change nothing."),
    }
}

// The Environment pane.

/// The variables in effect.
pub(crate) const IN_EFFECT: &str = "In effect";

/// The line under them.
pub(crate) const IN_EFFECT_LINE: &str =
    "What this Project's agents, Run scripts and terminals get, and where each comes from.";

/// None.
pub(crate) const NO_VARIABLES: &str = "No variables for this Project.";

/// A variable's source, and whether a higher layer hides the user's.
pub(crate) fn variable_source(provenance: Provenance, shadowed: bool) -> String {
    let from = match provenance {
        Provenance::Personal => "Yours".to_owned(),
        other => format!("From {}", source(other)),
    };
    if shadowed {
        format!("{from}, over yours")
    } else {
        from
    }
}

/// The user's own variables.
pub(crate) const YOURS: &str = "Yours";

/// The line under them.
pub(crate) const YOURS_LINE: &str = "One NAME=value a line, for this Project on this computer. settings.toml wins over them name by name; they win over config.json.";

/// Their empty field.
pub(crate) const VARIABLES_PLACEHOLDER: &str = "RUST_LOG=debug";

/// A line that isn't `NAME=value`.
pub(crate) fn bad_variable(line: usize) -> String {
    format!(
        "Line {line} isn't NAME=value with a name of letters, digits and _, so nothing was saved."
    )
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
