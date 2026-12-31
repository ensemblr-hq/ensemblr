## Setup: each check's name, its pill and problem, its fix buttons, the footer's rollup, and the wizard's two project dialogs (Clone GitHub repo, Create Project).

# A setup check's name, in Setup, Diagnostics and the wizard. $forge is the forge of the CLI: github, gitlab or other.
setup-name-config = config.json
setup-name-store = Ensemblr's store
setup-name-root = Root folder
setup-name-shell = Login shell
setup-name-keyring = Keyring
setup-name-git = Git
setup-name-forge-installed = { $forge ->
    [gitlab] GitLab CLI
   *[other] GitHub CLI
}
setup-name-forge-signed-in = { $forge ->
    [gitlab] GitLab sign-in
   *[other] GitHub sign-in
}
setup-name-linear = Linear

# The name of Ensemblr's built-in test agent, shown where a Harness is named.
setup-harness-fake = Test agent

# A check's state, as its pill says it. Keep each pill short.
setup-state-pending = Not checked
setup-state-running = Checking
setup-state-passed = Ready
setup-state-failed = Needs fixing

# A check's problem in a pill's few words, the same in Setup, Diagnostics and the wizard. Keep each short.
setup-word-config-unparseable = Doesn't read
setup-word-root = Can't be used
setup-word-root-shared = Folder in use
setup-word-shell-fallback = Default PATH
setup-word-low-disk = Low on space
setup-word-keyring-unavailable = Not answering
setup-word-keyring-fallback = Kept in a file
setup-word-not-installed = Not installed
setup-word-git-old = Too old for worktrees
setup-word-too-old = Too old
setup-word-not-signed-in = Not signed in
setup-word-not-connected = Not connected
setup-word-linear-reconnect = Needs signing in again
setup-word-timed-out = Didn't answer
setup-word-exited = Failed

# A Harness check's problem in a pill's few words. Keep each short.
setup-word-harness-not-executable = Can't be run
setup-word-harness-version-unreadable = Version unknown
setup-word-harness-no-models = No models

# A Harness that runs on a version older than any Ensemblr was tested with: muted, the same words in Setup, Diagnostics and Settings › Harnesses.
setup-untested = Works · untested version

# The tooltip of the small mark beside a Harness whose version is newer than any Ensemblr was tested with. Reassuring: the Harness is Ready.
setup-newer = This version is newer than those tested with Ensemblr. It should work normally, but Ensemblr may not fully support some new features.

# A Harness that answered but whose models couldn't be read, under its name in Setup and on the onboarding card.
setup-models-unreadable = It answered, but Ensemblr couldn't read its models.
# The pill of that Harness: quiet, as the footer says it. Keep it short.
setup-models-unreadable-state = Models unreadable
# What Check again does for it, the line after that sentence.
setup-models-unreadable-next = Check again asks it for its models once more.

# The line over a sign-in command for a Workspace on another Environment, whose daemon this computer's Sign in can't reach. $environment is the Environment's name.
setup-run-on = Run this on { $environment }:

# What a check that passed found, when it says nothing else.
setup-passed-config = Read without problems.
setup-passed-store = Open.
setup-passed-root = Ensemblr can keep its clones and Workspaces here.
setup-passed-shell = Your login shell's PATH reaches every agent.
setup-passed-keyring = Secrets are kept in the system keyring.
setup-passed-installed = Installed.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-passed-forge-signed-in = { $forge ->
    [gitlab] Signed in to GitLab.
   *[other] Signed in to github.com.
}
setup-passed-harness = Installed and signed in.
setup-passed-linear = Connected.

# What a pending check waits for.
setup-pending-later = Arrives in a later version.
setup-pending-not-checked = Not checked yet.

# What a check that warns or fails found. $line and $column say where config.json stopped reading.
setup-problem-config-unparseable = config.json doesn't read at line { $line }, column { $column }. Ensemblr uses its last good copy until it's fixed.
# $dirs names the managed folders, such as "repos/ and workspaces/"; $count is how many there are.
setup-problem-root-shared = { $dirs } { $count ->
    [one] already holds
   *[other] already hold
} something: another copy of Ensemblr may use this folder.
setup-problem-shell-fallback = Your login shell's PATH couldn't be read, so agents get Ensemblr's own.
# $free is a size such as "1.5 GB".
setup-problem-low-disk = Only { $free } free where Ensemblr keeps its store.
setup-problem-keyring-unavailable = The system keyring doesn't answer.
setup-problem-keyring-fallback = Secrets are kept in Ensemblr's own file, as you chose.
# $version is the installed Git version; $major and $minor the oldest one that works.
setup-problem-git-old = Git { $version } is older than { $major }.{ $minor }, so a Child worktree can't merge back.
setup-problem-git-missing = Git isn't installed. Ensemblr needs it for Workspaces.
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-missing = { $forge ->
    [gitlab] The GitLab CLI, glab, isn't installed. Merge requests won't work without it.
   *[other] The GitHub CLI, gh, isn't installed. Pull requests won't work without it.
}
# $forge is the forge the CLI is for: github, gitlab or other.
setup-problem-forge-signed-out = { $forge ->
    [gitlab] The GitLab CLI isn't signed in. Merge requests won't work until it is.
   *[other] The GitHub CLI isn't signed in. Pull requests won't work until it is.
}
# $hosts lists the GitLab hosts a Project needs glab to be signed in to, such as "gitlab.com, git.acme.dev".
setup-problem-glab-signed-out-hosts = The GitLab CLI isn't signed in to { $hosts }. Merge requests there won't work until it is.
# $minimum is the oldest glab version that works, such as 1.122.0.
setup-problem-glab-old = glab is older than { $minimum }, the first version Ensemblr can read who is signed in with. Update it with Homebrew or from GitLab's install page.
setup-problem-linear-not-connected = No Linear account is connected.
setup-problem-linear-reconnect = { $count ->
    [one] { $count } Linear account needs to connect again.
   *[other] { $count } Linear accounts need to connect again.
}
setup-problem-timed-out = It didn't answer within 10 seconds.
# $status is the exit status of the check's command.
setup-problem-exited = The check's command failed with status { $status }.
setup-problem-exited-unknown = The check couldn't run.

# A Harness check's problem, as a sentence.
setup-harness-problem-not-installed = Not installed.
# $path is where Ensemblr looked for the program.
setup-harness-problem-not-executable = { $path } can't be run.
setup-harness-problem-version-unreadable = It ran but didn't say its version.
setup-harness-problem-not-signed-in = Not signed in.
setup-harness-problem-no-models = It offers no model Ensemblr may run.
setup-harness-problem-probe-timed-out = It didn't answer in time.
setup-harness-problem-untested = Version { $version } hasn't been tested with Ensemblr yet.

# A Harness older than Ensemblr can run, under its name. version: the oldest that works.
setup-harness-problem-too-old = Ensemblr needs version { $version } or later.

# The managed folders, named, when there are none.
setup-managed-none = The folder
# The managed folders, named, when there are two or more. $rest is the earlier names joined by commas, $last the final name.
setup-managed-list = { $rest } and { $last }

# A fix's button: runs a command the user copies. Keep it short.
setup-fix-run-in-terminal = Run in a terminal
# Says where a sign-in's terminal opened. $workspace is the Workspace's name.
setup-fix-terminal-started = Open the Dock in “{ $workspace }” to finish signing in.
# A fix's button: opens a page of instructions. Keep it short.
setup-fix-open-instructions = Open instructions
# A fix's button; $pane is a Settings pane's name. Keep it short.
setup-fix-open-pane = Open { $pane }
# A fix's button: opens config.json in the editor. Keep it short.
setup-fix-open-config = Open config.json
# A fix's button: picks a program from disk. Keep it short.
setup-fix-choose-program = Choose program
# A fix's button: picks another root folder. Keep it short.
setup-fix-choose-root = Choose another folder

# The toast after a fix's command was copied.
setup-copied = Copied. Run it in a terminal, then check again.
# Runs one check again. Keep it short.
setup-retry = Check again
# Diagnostics' one button that runs every check again. Keep it short.
setup-check-all = Check all again
# Under a command a fix offers.
setup-run-then-check = Run this in a terminal, then choose Check again:

# A fact under a check: a version. $version is the version number.
setup-fact-version = Version { $version }
# A fact under a check: the account a tool is signed in as.
setup-fact-account = Signed in as { $account }
# One GitLab account in a signed-in row. $user is the login, $host the host such as gitlab.com.
setup-fact-host-account = { $user } on { $host }
# A GitLab host glab is signed in to when it didn't say the user. $host is the host.
setup-fact-host = { $host }
# A GitLab host whose token comes from the environment. $host is the host, $variable the variable's name, such as GITLAB_TOKEN.
setup-fact-host-environment = { $host }, from { $variable }
# The same with the login. $user is the login.
setup-fact-host-account-environment = { $user } on { $host }, from { $variable }

# A size in bytes; $value is a whole number.
setup-bytes-plain = { $value } bytes
# A size in a larger unit; $value is a number such as 15 or 1.5, $unit is KB, MB, GB or TB.
setup-bytes-unit = { $value } { $unit }

# The footer popover's setup line while checks run.
setup-summary-checking = Checking setup…
# The footer popover's setup line when everything is fine.
setup-summary-ready = Set up and ready
# The footer popover's setup line when something deserves a look.
setup-summary-looking = { $count ->
    [one] Ready, with { $count } thing to look at
   *[other] Ready, with { $count } things to look at
}
# The footer popover's setup line when no agent works.
setup-summary-not-ready = No agent is ready yet

# The popover's heading over the checks.
setup-heading = Setup
# Opens Settings → Diagnostics.
setup-open-diagnostics = Open Diagnostics
# Opens Settings.
setup-settings = Settings

# The toast after the diagnostics bundle was copied. $path is where it was saved.
setup-bundle-copied = Copied the diagnostics bundle. Saved to { $path }.
# Shows the saved bundle in its folder.
setup-show-in-folder = Show in folder

## The wizard's project dialogs (phase 15 §1.6).

# Its Location row.
setup-location = Location
# Where a clone or a new project goes when no folder was chosen and the root isn't known yet.
setup-default-folder = Ensemblr's repos folder
# Picks another folder. Keep it short.
setup-browse = Browse
# The clone dialog's confirm button. Keep it short.
setup-clone = Clone repo
# Its confirm button while the clone runs. Keep it short.
setup-cloning = Cloning…
# The clone dialog closed while its clone runs.
setup-clone-goes-on = Still cloning. Its first Workspace opens when the clone is done.
# Create project closed while the Project is made.
setup-create-goes-on = Still creating the Project. Its first Workspace opens when it's ready.
# Recent repos while the daemon is away.
setup-recent-offline = Your repositories show here once Ensemblr reconnects.
# The row that clones what was typed. $repository is the text typed.
setup-clone-typed = Clone { $repository }
# The pill of a private repository. Keep it short.
setup-private = Private

# Quick start's title.
setup-quick-start-title = Create Project
# Quick start's one line.
setup-quick-start-note = Create a local folder and initialize a new git repository.
# Its name field's label.
setup-name = Project name
# The name field's placeholder.
setup-name-placeholder = my-new-project
# Its parent folder row.
setup-parent = Parent folder
# The Environment picker's tooltip in the flows that add a Project.
setup-environment-tip = Choose the computer the Project goes on
# Quick start's line when asking `gh` for the owners failed. $why is the reason `gh` gave.
setup-kept-local = Stays on this computer: { $why }
# Its confirm button. Keep it short.
setup-create = Create
# The Create button while the repository is made. Keep it short.
setup-creating = Creating…
# Why an organization can't take a new repository: no access. Keep it short.
setup-blocked-no-access = No access
# Why an organization can't take a new repository: only owners may. Keep it short.
setup-blocked-owners-only = Owners only
# A GitHub account the user owns, among the owners. $login is the account.
setup-owner-you = { $login } (you)

# A fact under a forge CLI's check: its git protocol, https or ssh. $protocol is it in capitals.
setup-fact-git-protocol = Git protocol { $protocol }

setup-name-kaneo = Kaneo
setup-passed-kaneo = Connected
setup-word-kaneo-reconnect = Reconnect required
setup-word-kaneo-spec-refused = Spec refused
setup-word-kaneo-unreachable = Unreachable
setup-word-kaneo-key-ambiguous = Ambiguous key
setup-problem-kaneo-not-connected = Kaneo is optional. Connect an account in Settings › Integrations.
setup-problem-kaneo-reconnect = Reconnect the Kaneo account in Settings › Integrations.
setup-problem-kaneo-spec-refused = This Kaneo instance lacks required API operations. Supported since v2.29.3.
setup-problem-kaneo-unreachable = Kaneo could not be reached. Check the address and try again.
setup-problem-kaneo-key-ambiguous = Several Kaneo projects have the key { $key }. Pick the one you mean in Settings › { settings-rows-repository } › { settings-pane-issues }.
