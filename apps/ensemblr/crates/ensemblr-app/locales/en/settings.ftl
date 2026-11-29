## Phase 15's command labels, Settings pane names, theme names, and what a
## settings refusal or notice says.

# Menu and palette label: opens the Settings window.
settings-command-open-settings = Settings…
# Menu and palette label: closes the Settings window.
settings-command-close-settings = Close Settings
# Menu and palette label: opens Repository Settings.
settings-command-open-repo-settings = Repository Settings…
# Menu and palette label: opens the command palette.
settings-command-show-palette = Command Palette…
# Menu and palette label: runs the setup wizard.
settings-command-run-setup-wizard = Setup Wizard…
# Menu and palette label: checks the setup again.
settings-command-recheck-setup = Check Setup Again
# Menu and palette label: copies the diagnostics bundle to the clipboard.
settings-command-copy-diagnostics = Copy Diagnostics Bundle
# Menu and palette label: opens the file config.json; keep config.json as it is.
settings-command-open-config-file = Open config.json
# Menu and palette label: opens the Workspace in the user's primary editor.
settings-command-open-in-primary = Open in Editor
# Menu and palette label: opens the Open in menu.
settings-command-open-in-menu = Open in…
# Palette label for opening in a specific app.
settings-command-open-in-target = Open In
# Menu and palette label: copies the Workspace's path.
settings-command-copy-path = Copy Path
# Menu and palette label: opens a GitHub Project.
settings-command-open-github-project = Open GitHub Project…
# Menu and palette label: starts a Quick Start Project.
settings-command-quick-start = Quick Start…

# View's submenu of Settings panes.
settings-submenu-settings = Settings
# View's submenu of themes.
settings-submenu-appearance = Appearance

# A Settings pane's name, in the nav and after "Settings:" in the palette.
settings-pane-about = About
settings-pane-general = General
settings-pane-models = Models
settings-pane-harnesses = Harnesses
# The panes of environment variables. Not "Environments", so they don't read as the Environments pane of Machines.
settings-pane-variables = Variables
settings-pane-git = Git
settings-pane-appearance = Appearance
settings-pane-integrations = Integrations
# The pane of Machines (Environments).
settings-pane-environments = Environments
settings-pane-diagnostics = Diagnostics
settings-pane-shortcuts = Shortcuts
settings-pane-experimental = Experimental
settings-pane-secrets = Secrets
settings-pane-scripts = Scripts
settings-pane-settings-file = Settings file
settings-pane-actions = Actions
settings-pane-security = Security

# A theme's name. "Match System" follows the operating system's light or dark setting.
settings-theme-system = Match System
settings-theme-light = Light
settings-theme-dark = Dark

# A refusal, shown in a toast or under the row it is about.
settings-failure-locked = This setting is managed for you, so it can't be changed here.
settings-failure-invalid = That value doesn't work for this setting, so it kept its old one.
settings-failure-not-writable = Agents can't change this setting. You can, in Settings.
settings-failure-config-changed = config.json kept changing while Ensemblr saved it, so nothing was saved. Try again.
# $variable is the name of an environment variable.
settings-failure-root-from-environment = { $variable } sets the root folder, so it can't be changed here.
settings-failure-unknown-open-target = That app isn't there anymore. Refresh the list and pick another.
settings-failure-launch-failed = The app didn't start.
# $status is the exit status number.
settings-failure-launch-exited = The app didn't start: it exited with status { $status }.
settings-failure-preview-stale = The settings changed after the preview. Preview the merge again.
# $count is the number of conflicts.
settings-failure-merge-conflicted = { $count ->
    [one] The merge has { $count } conflict, so neither file changed. Resolve it by hand.
   *[other] The merge has { $count } conflicts, so neither file changed. Resolve them by hand.
}
settings-failure-root-settings-staged = The Project's settings.toml has staged or conflicted changes, so it wasn't restored.
settings-failure-publish-failed = GitHub didn't create the repository, so nothing was created.

# Why a file wasn't written. $path is the file's path.
settings-write-permission-denied = Ensemblr isn't allowed to write { $path }.
settings-write-no-space = The disk is full, so { $path } wasn't written.
settings-write-read-only = { $path } is on a read-only disk.
settings-write-other = Ensemblr couldn't write { $path }. Its log says why.

# Why a folder can't be the root.
settings-root-relative = Choose the folder by its full path.
settings-root-not-a-directory = That's a file, not a folder.
settings-root-not-writable = Ensemblr can't write to that folder.
# $entries is the number of other items in the folder.
settings-root-unmanaged-content = { $entries ->
    [one] That folder already holds { $entries } other item. Choose an empty folder, or one Ensemblr used before.
   *[other] That folder already holds { $entries } other items. Choose an empty folder, or one Ensemblr used before.
}
settings-root-forbidden = That folder belongs to Ensemblr 0.2 or Concierge. Choose another one.

# A notice: why a new Project wasn't published to GitHub.
settings-notice-publish-gh-missing = The Project stays on this computer for now: gh isn't installed.
settings-notice-publish-gh-signed-out = The Project stays on this computer for now: gh isn't signed in.
settings-notice-publish-owner-refused = The Project stays on this computer for now: that owner doesn't take new repositories.
settings-notice-publish-failed = The Project stays on this computer for now: GitHub refused to create it.
# A notice after the root moved. $count is the number of repositories in the new root's repos folder that aren't Projects yet.
settings-notice-unregistered-clones = { $count ->
    [one] One repository in the new root's repos folder isn't a Project yet. Use Open Project… to add it.
   *[other] { $count } repositories in the new root's repos folder aren't Projects yet. Use Open Project… to add them.
}
