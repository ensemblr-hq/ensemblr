# The Dock, terminals and scripts

The Dock is the lower region of a Workspace. It holds the output of the Workspace's Setup script, the output of its Run scripts and any number of terminals. This page covers each of them, how to run a shell command from the composer, and every key of the `.ensemblr/settings.toml` file that sets up scripts and the rest of a repository's behaviour.

## The Dock

The Dock sits under the Session and its timeline of the selected Workspace. Each Workspace has its own Dock and its own tabs.

The tab bar has these tabs, from left to right:

- **Setup**, the output of the Setup script. It always shows.
- **Run**, the output of the Run script that is running, or of the one that ran last. Its icon is always a play triangle; the script's own icon is on the Run button.
- **Terminal**, then **Terminal 2**, **Terminal 3** and so on, one tab for each terminal you opened. A tab takes the name of the program in its foreground (`bun`, `vim`) while one runs, and its tooltip adds the title the program set. A terminal that runs in a Child worktree shows the name of that worktree after its tab name. Point at a terminal tab and an × appears on it, which closes the terminal.

At the left end of the bar is a button that hides or shows the Dock (**Hide the Dock** and **Show the Dock** in its tooltip). The button that opens a new terminal follows the last tab, and tabs that don't fit scroll sideways. At the right end are **Open :PORT**, while a Run script listens on an address, and the Run button, both described under [Run scripts](#run-scripts).

Each tab carries an icon that shows its state: running, finished, failed, or needs you. Needs you means a script is waiting at a password prompt. A shell that is open shows the idle state, since a shell always runs.

The first time you open a Workspace's Terminal tab, Ensemblr starts a shell behind it. Close the last terminal and the Dock closes too, since nothing is left to type into.

To change the height of the Dock, drag the small handle on its top edge. Drag it to the bottom of the window to collapse it. A new Dock takes about a third of the height of the Workspace's view, and never less than 160 px.

![The Main window with the Dock open on a Terminal tab under the Session, with Setup, Run, a second terminal named after its program, Open :3000 and Stop](images/terminals-dock-terminal.png)

![The Dock with a tab named Terminal · rate-limits, a shell in a Child worktree](images/terminals-child-tab.png)

| Action | macOS | Linux |
| --- | --- | --- |
| **Toggle Dock** | `⌥⌘J` | `Ctrl+Alt+J` |
| **New Terminal** | `` ⌃⇧` `` | `` Ctrl+Shift+` `` |
| **Next Terminal** and **Previous Terminal**, with the Dock focused | `⌃PageDown`, `⌃PageUp` | `Ctrl+PageDown`, `Ctrl+PageUp` |
| **Close Terminal** | no shortcut | no shortcut |

**New Terminal**, **Close Terminal**, **Toggle Dock** and the commands in the next sections also appear in the **View** menu and in the command palette. They are disabled, with a reason, when they cannot work: **Works in a Workspace's Dock.** or **Works in a terminal tab.**

## Terminals

A terminal is your login shell, started in the Workspace's worktree. It is a full terminal: programs such as editors and TUIs work, colours are 24-bit, and the environment sets `TERM=xterm-256color` and `COLORTERM=truecolor`.

Ensemblr runs three kinds of terminal:

| Kind | Where it shows | What it runs | Takes typing |
| --- | --- | --- | --- |
| Shell | **Terminal** tabs | Your login shell | Yes |
| Setup | **Setup** tab | The Setup script | No |
| Run | **Run** tab | One Run script | No, except a password |

A worktree has at most one running Setup terminal and one running Run terminal at a time, so a Child worktree's Setup script doesn't hold the root worktree's slot. A Workspace can have any number of shells. The Project's `run_mode` setting is a separate rule, about Run scripts in other Workspaces. Typing into a script's pane shows the message **A script's output takes no typing. Stop the script and run it again to change what it does.**

A script and a shell differ in how they start. A shell starts your login shell, so your startup files and aliases apply. A script starts in a POSIX shell, so a committed command such as `NODE_ENV=test npm run dev` works whichever shell you use.

### State, ending and restarting

A script pane's header shows the state of its terminal: **Running**, **Finished** (exit code 0), **Exited with code N**, **Stopped by signal N** or **Ended**. A terminal that cannot start says why: no shell was found, the system would not open a terminal for it, or the program could not be launched.

A shell whose program exits closes with its tab, as in a terminal app. A shell that could not start stays open and says why, with **Restart**, which starts a fresh shell in its place, and **Close**, which removes the tab.

![A Terminal tab that reads The terminal couldn't start: no shell was found, with Restart and Close](images/terminals-shell-failed.png)

### Scrollback

Each terminal keeps a limited amount of output. The limit is a size in megabytes, 10 MB by default, and the daemon turns it into a number of lines at the width of the terminal. Change it with **Scrollback** in **Settings** > **Appearance** > **Terminal** (1 to 200 MB). A new value applies to every terminal that is open.

Shells survive a restart of the Ensemblr daemon. When the daemon stops, or when a Workspace is archived, it saves each shell's scrollback to `.context/terminals/<id>.log` in the worktree, readable by you only. After a restart the shell comes back under a bar that reads **Restored from before the restart**, with that history above a dim line and a fresh process below it. Script terminals do not come back.

![A restored terminal with a bar reading Restored from before the restart above its history](images/terminals-restored.png)

### Fonts

**Font** and **Size** in **Settings** > **Appearance** > **Terminal** set the terminal font. The default is `JetBrainsMono Nerd Font Mono`, bundled with the app, at 12 points. The size takes whole numbers from 8 to 24. If you type a family that is not installed, the field shows "`<family>` isn't installed, so the bundled JetBrains Mono shows instead." The three terminal settings live in `config.json` as `app.appearance.terminalFont`, `terminalFontSize` and `terminalScrollbackMb`; a value out of range or of the wrong type falls back to its default.

### Typing, copy and paste

A focused terminal sends every key to its program, except some of the app's own shortcuts, such as **Toggle Dock**, **New Terminal**, and Copy and Paste. [Global shortcuts](settings.md#global) says which. On Linux, `Ctrl+C` therefore reaches the program as an interrupt, and the terminal's copy is `Ctrl+Shift+C`.

| Action | macOS | Linux |
| --- | --- | --- |
| **Copy** | `⌘C` | `Ctrl+Shift+C` |
| **Paste** | `⌘V` | `Ctrl+Shift+V` |

Right-click a terminal for a menu with **Copy**, **Paste** and **Attach Selection to Chat**. A paste over 4 MB is refused whole, with the message **That paste is over 4 MB, so none of it was sent.**

![The terminal's right-click menu with Copy, Paste and Attach Selection to Chat](images/terminals-context-menu.png)

![The notice That paste is over 4 MB, so none of it was sent](images/terminals-paste-refused.png)

On Linux a finished selection also becomes the primary selection, and a middle click pastes it.

### Mouse and links

- A drag selects text. A double click selects a word and a triple click selects a line. The selection lives in the terminal, so it moves with the output and can reach into the scrollback.
- The wheel scrolls through the scrollback.
- When a program asks for the mouse (as `vim` or `htop` can), clicks and drags go to the program. Hold `Shift` to select text in the terminal instead.
- Hold `⌘` on macOS or `Ctrl` on Linux and click a link to open it. Links are `http://` and `https://` addresses in the text and hyperlinks that a program writes itself. The link under the pointer is underlined while you hold the key. A terminal that runs on another Machine opens web links only.

![A link in a Run terminal, underlined while the pointer is on it](images/terminals-link.png)

### Attach a selection to the Session

Select text in a terminal and choose **Attach Selection to Chat**, from the right-click menu. The selection joins the composer's attachments as **Terminal selection**. With nothing selected you get **Select text in the terminal to attach it.** See [Sessions](sessions.md) for the composer.

![The composer with a Terminal selection attachment above a question about it](images/terminals-selection-chip.png)

### Secrets in output

Ensemblr removes secret values from a terminal's output before the terminal draws them. The values are the ones Ensemblr resolved for the Workspace: Infisical secrets and the Secret rows you set in Settings. Wherever such a value appears in the output, you see `[redacted:NAME]` with the name of the secret. The same applies to the saved scrollback and to what an agent reads from the terminal. This is best effort: a value that an escape sequence splits in two is not found. A value shorter than four bytes is never redacted. Plain environment variables are not secrets and are not redacted. See [Integrations](integrations.md) for Infisical.

### Passwords in scripts

A script cannot take typing, with one exception. When the cursor line of a Setup or Run script names a password or passphrase (in English, German, French, Spanish, Russian or Greek) and ends in a colon, as `sudo`, `doas`, `ssh` and Git over HTTPS do, the tab shows **Waiting for a password** and a masked field labelled **Password** appears over the output. Type the password and choose **Send**. Ensemblr echoes it back as `••••••••`. If the prompt is gone before your answer arrives, nothing is sent and you see **The prompt closed before the answer arrived.**

The Dock opens on the script's tab by itself: as soon as the prompt appears in the Workspace on screen, and for any other Workspace when you go there, from **Needs you**, the sidebar, the Board, the tray or the notification. Close the Dock and it stays closed while that prompt waits, unless you select the Workspace again. If the Dock is showing a shell when the prompt appears, it stays on the shell, since you may be typing in it, and only the script's tab shows that it needs you.

![The Setup tab waiting at a sudo password prompt, with the masked field and Send button](images/terminals-password-prompt.png)

## Shell commands from the composer

A message that starts with `!` is a shell command. The composer's placeholder says "! for a shell", and under the field it shows **Runs in a new terminal in the Dock. The agent watches it.** The Send button's tooltip reads **Run in the Dock**.

1. In a Session's composer, type `!` and a command, for example `!npm test`.
2. Send it.

Ensemblr opens a new terminal in the Dock, types the command at it and sends the Session that terminal as an attachment, so the agent can follow the output. Things to know:

- The draft must carry no attachment. With an attachment the message goes to the agent as text.
- A `!` with nothing after it shows **Type a command after the !, then send.**
- The command is typed into your login shell, with your aliases and environment. The terminal stays after the command ends, and you can use it as any other terminal. Closing it is up to you.
- If the terminal cannot start, the command comes back into the composer as the draft.

![The composer holding !just ui-snapshots-fast ensemblr, with the line Runs in a new terminal in the Dock. The agent watches it.](images/terminals-composer-shell.png)

## Setup scripts

The Setup script is the command in `[scripts] setup`. Ensemblr runs it in the **Setup** tab when a Workspace is opened, created or restored.

Ensemblr skips the run when nothing changed since the last successful one. It compares a fingerprint of the setup command and of the dependency lockfiles at the root of the worktree: `package-lock.json`, `npm-shrinkwrap.json`, `yarn.lock`, `pnpm-lock.yaml`, `bun.lock`, `bun.lockb`, `deno.lock`, `Cargo.lock`, `poetry.lock`, `uv.lock`, `Pipfile.lock`, `pdm.lock`, `go.sum`, `Gemfile.lock`, `composer.lock`, `mix.lock`, `pubspec.lock`, `Package.resolved`, `Podfile.lock`, `gradle.lockfile`, `packages.lock.json` and `flake.lock`. A lockfile over 64 MB counts as absent. The fingerprint tracks declared dependencies, so deleting `node_modules` does not trigger a new run. Only a run that exits with code 0 records the fingerprint, so a failed setup runs again the next time.

The Setup tab offers:

- **Run Setup script** when the script has not run or has ended. The same command is **Run Setup Script** in the **View** menu and the palette. It is disabled while setup runs (**Setup is running.**) and when no script is set (**This Workspace has no Setup script.**).
- **Stop** while it runs.
- **Set up scripts** when no script is set. The pane then reads **No Setup script in** `.ensemblr/settings.toml`. The button opens the Scripts pane described below.
- **Setup hasn't run in this Workspace.** until it has run once.

The pane's header names the state and the command of the script.

![The Setup tab before the script has run, saying Setup hasn't run in this Workspace, with Run Setup script](images/terminals-setup-not-run.png)

![The Setup tab while the Setup script runs, with its command in the header and a Stop button](images/terminals-setup-running.png)

![The Setup tab after the script finished, with Run Setup script](images/terminals-setup-finished.png)

![The Setup tab of a repository with no Setup script, with Set up scripts](images/terminals-no-setup-script.png)

The Setup script can also start the default Run script when it succeeds: see `auto_run_after_setup` in the reference.

## Run scripts

A Run script is a named command in `[scripts.run.<name>]`. Typical ones start a dev server, a test watcher or a build. A worktree runs one Run script at a time. Starting a second while one runs is refused with **A script of that kind is already running in this Workspace.**, and the run menu shows **Stop `<script>` first** beside the other entries.

The default Run script is the one marked `default = true`, or the first one declared when none is marked.

### Start, stop and restart

The Run button at the right end of the tab bar shows the default script's icon and name, and runs it. While a script runs, the button reads **Stop**. The arrow beside it opens **Run scripts**, which lists every script with its icon and ends with **Configure**, which opens the Scripts pane. The script the button runs has a check mark. While one script runs, it carries a dot and every other says **Stop `<script>` first**. A script that this Machine is not offered shows **Not on this machine** and cannot be started. With no Run scripts, the button reads **Set up scripts**, and the Run tab shows **No Run scripts in** `.ensemblr/settings.toml`.

The Run tab's header shows the script's name, state and command. While a script listens on a local address, the bar also shows **Open :PORT**, which opens that address in your browser. For a Workspace on another Machine, it opens the same port at that Machine's address. If you reach that Machine by a name that exists only in `~/.ssh/config`, Ensemblr asks `ssh` for the real host and opens its IP address. Ensemblr reads the port from the script's output: `localhost`, `127.0.0.1`, `0.0.0.0`, `[::1]` or `[::]` followed by a port, bare or after `http://` or `https://`, or a line such as `listening on port 3000`. An address printed as the very last thing a script ever writes may be missed.

![The Run tab of a running dev server, with Open :3000, Stop and the arrow for the other scripts](images/terminals-run-tab.png)

![The Run tab of a repository with no Run scripts, with Set up scripts](images/terminals-no-run-scripts.png)

The **View** menu also has a **Run** submenu that lists every script.

![On Linux, the View menu open on its Run submenu, listing Dev server, Storybook and E2e](images/terminals-view-run-menu.png)

| Action | macOS | Linux |
| --- | --- | --- |
| **Run or Stop Default Script** | `⌘R` | `Ctrl+Shift+R` |
| **Restart Run Script** | no shortcut | no shortcut |
| **Stop Run Script** | no shortcut | no shortcut |
| **Run Setup Script** | no shortcut | no shortcut |

On Linux a plain `Ctrl+R` stays a shell's reverse search. The commands are disabled with a reason when they cannot work: **This Workspace has no Run script for this machine.**, **No Run script is running.**

**Stop** sends the script `SIGTERM`. **Restart** stops the script that runs, waits for it to end and starts it again.

A script that is not in the file fails with **There's no Run script called `<script>`.**; one the Machine is not offered fails with **`<script>` isn't available on this machine.**

![The Run scripts menu with the default Dev server checked, Storybook, a script marked Not on this machine, and Configure](images/terminals-run-menu.png)

![The same menu while Dev server runs: it has a dot, and Storybook says Stop Dev server first](images/terminals-run-menu-running.png)

### One Workspace or several

`run_mode` decides what a started Run script does to the same Project's other Workspaces. With `concurrent`, the default, nothing: scripts run side by side. With `nonconcurrent`, starting a Run script first stops the Run scripts running in the Project's other Workspaces and waits for them to end, so a dev server on a fixed port finds the port free. In the Scripts pane the two choices read **Several Workspaces at once** and **One Workspace at a time**. Setting `run_mode` is a committed setting only; it has no personal layer.

### The Scripts pane

The Repository Settings panes in **Settings** include a **Scripts** pane. It edits the `[scripts]` block of the Workspace chosen in its **Writes to** row, since the file is committed on that Workspace's branch. Your changes reach the Project when that branch merges. The pane shows **Setup** and **Archive** (under **Lifecycle**), **Run scripts in**, **Run after setup**, **Default script** and the list of **Run scripts**, with **Add a Run script** for a name and a command. A name that is empty, already used or without a command is refused. When the file changed on disk since the pane read it, nothing is saved and you see "The file changed since it was read, so nothing was saved. Make the change again." A change here rewrites only `[scripts]` and leaves every other byte of the file as it was. Automations aren't here: they have their own **Automations** pane, described in [Automations](automations.md).

![The Scripts pane of the Repository settings, with Writes to, Setup, Archive and Run scripts in](images/terminals-scripts-pane.png)

![The Run scripts list of the Scripts pane, with Default script and Add a Run script below it](images/terminals-scripts-bottom.png)

Each Run script has a command field, a button that picks its icon and an × that removes it.

![The icon menu of a Run script open in the Scripts pane](images/terminals-script-icon.png)

Removing a script asks first, with **Remove `<name>`?**

![The question Remove check? with Cancel and Remove](images/terminals-script-remove.png)

With no Workspace to write to, the pane offers **Create a Workspace for scripts**.

![The Scripts pane with No Workspace to write to and the button Create a Workspace for scripts](images/terminals-scripts-no-workspace.png)

## Environment of scripts and terminals

Every terminal, the Setup script and the archive script start with the same environment. From lowest to highest, later layers win:

1. The daemon's own environment, without any inherited `ENSEMBLR_*` variable.
2. Infisical secrets, when the repository links a project.
3. Variables from `config.json`, then the repository's rules and defaults, then your personal variables for the Project, then `[environment_variables]` of `settings.toml`, which wins over the others; then the Secret rows of the app, the repository and the Workspace.
4. `PATH`. A layer's value wins, even an empty one. Otherwise the terminal takes the `PATH` that your login shell sets for the worktree, then the daemon's, with `~/.local/bin` last.
5. `TERM`, `COLORTERM` and, when no locale is set, a UTF-8 `LANG`.
6. Five reserved variables, which no layer can set.

| Variable | Value |
| --- | --- |
| `ENSEMBLR_WORKSPACE_NAME` | The Workspace's name. |
| `ENSEMBLR_WORKSPACE_PATH` | The Workspace's worktree. |
| `ENSEMBLR_ROOT_PATH` | The root. |
| `ENSEMBLR_DEFAULT_BRANCH` | The Workspace's Base branch. Unset when none is known. |
| `ENSEMBLR_PORT` | The first of ten ports reserved for the Workspace: stable, from 41000 to 41999 by default, and never shared with a sibling. `ENSEMBLR_PORT + 1` to `+ 9` are the Workspace's too. |

A dev server binds `ENSEMBLR_PORT` with the framework's default as the fallback, so the same command works outside Ensemblr: `next dev --port ${ENSEMBLR_PORT:-3000}`. A second server takes the next port, `storybook dev -p $((${ENSEMBLR_PORT:-6005} + 1))`, which falls back to Storybook's 6006. Workspaces created before Ensemblr reserved ten ports keep their port, and a new Workspace's ports never overlap the ten from it.

In a Child worktree, `ENSEMBLR_WORKSPACE_PATH` names the child's folder and `ENSEMBLR_ROOT_WORKTREE` the root worktree's. See [Orchestration](orchestration.md) for Child worktrees.

## The archive script

`[scripts] archive` runs once before a Workspace is archived, in the worktree and with the environment above. It has no pane: its output is discarded and it cannot ask for input. It has 5 minutes, after which Ensemblr kills it and its whole process group. If it fails, archiving goes on and you see a notice, **The archive script failed with status N.** or **The archive script didn't finish.**

![The notice The archive script failed with status 1](images/terminals-archive-failed.png)

## Agents and terminals

Agents can start, read, write to and stop terminals through the control tools, and they go through the same rules: one running Setup and one running Run terminal per worktree, redaction, and the [compute queue](orchestration.md). A heavy Setup or Run script holds a slot of the compute queue while it runs. Your own commands never wait for the queue.

## `.ensemblr/settings.toml` reference

A repository commits `.ensemblr/settings.toml` to share its scripts, Git defaults, prompts and secrets link with everyone who works on it. Ensemblr reads it from the active worktree. Start the file with this line to get editor completion and validation:

```toml
#:schema https://www.ensemblr.dev/schemas/settings.schema.json
```

### How Ensemblr reads the file

- A key it does not know is ignored, with the warning **Ensemblr doesn't know this key**. A value of the wrong type or outside its choices is ignored with a reason. Both show under the matching row of a Repository pane as **Ignored: `<reason>`.**
- A file that does not parse at all is read as if it set nothing, and the error names its line and column.
- Each key falls back on its own. One bad key never drops the rest of its table, except where the table below says the table is ignored.
- A committed value outranks your personal override for the same Project, which outranks the app-wide default from `config.json`, which outranks the built-in value. `[scripts]` has no personal layer (when the file sets no `setup` or `archive`, a command from `config.json` applies), and `[prompts]` is the exception to the order: your own prompt text outranks the committed one, for you only.

### Example

This is the repository's own file, shortened:

```toml
#:schema https://www.ensemblr.dev/schemas/settings.schema.json

[scripts]
setup = "nix develop -c just setup"

[scripts.run.check]
command = "nix develop -c just check"
icon = "shield-check"
default = true

[scripts.run.test]
command = "nix develop -c just test"
icon = "test-tube"

[scripts.run.mac-check]
command = "nix develop -c just mac-check"
icon = "upload"
```

### Top-level keys

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `file_include_globs` | list of strings | `.env*` when no layer sets any | Gitignore-style patterns for untracked files that a new worktree copies. A `.worktreeinclude` file at the Project's root outranks it. An empty list is a declaration and copies nothing. |
| `[environment_variables]` | table of strings | none | Variables for agents, scripts and terminals of this repository. A name must be letters, digits and `_` and must not start with a digit. The file is committed, so never put a secret here. This layer wins over every other plain variable. |
| `[git]` | table | see below | Per-repository Git defaults. |
| `[scripts]` | table | see below | Setup, archive and Run scripts. |
| `[automations.<name>]` | tables | none | Commands and issue pickup that run on an interval. See [Automations](automations.md). |
| `[infisical]` | table | see below | Where the repository's secrets come from. |
| `[linear]` | table | see below | The team's default for which Linear issues belong to the repository. |
| `[kaneo]` | table | see below | The same for Kaneo issues. |
| `[prompts]` | table | see below | Team-shared instructions for the Workspace buttons. |
| `enterprise_data_privacy` | boolean | none | Type-checked and ignored. Nothing reads it. |
| `[spotlight_testing]` | table | none | Type-checked and ignored. Nothing reads it. |
| `amp_executable_path`, `claude_executable_path`, `codex_executable_path`, `copilot_executable_path`, `gemini_executable_path`, `opencode_executable_path`, `open_code_executable_path`, `pi_executable_path` | string | none | Type-checked and ignored. Pin a Harness executable in **Settings** > **Harnesses** instead, which applies to the whole app. |

### `[git]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `branch_from` | string | none | The branch new Workspaces fork from. A blank value counts as unset. |
| `branch_prefix` | string | none | The prefix of new Workspace branch names. `branchPrefix` is accepted as an alias; it is the only camelCase key of `[git]` that is. |
| `remote_origin` | string | `origin` | The remote that Ensemblr treats as origin. |
| `delete_local_branch_on_archive` | boolean | `false` | Delete the local branch when a Workspace is archived. The remote branch stays. A branch that Ensemblr did not create is kept, with a notice. |
| `archive_after_merge` | boolean | `false` | Archive a Workspace once its pull request merges, which [deletes ignored files](workspaces.md#archive). |
| `update_base_after_merge` | boolean | `true` | After a pull request merges, fetch the base branch and fast-forward the local copy. A branch with local commits of its own is never touched. |
| `set_upstream_on_push` | boolean | `true` | Set the upstream of the branch when you push. |
| `show_upstream_issues` | boolean | `false` | List the GitHub issues of a fork's upstream instead of the repository `origin` points at. |
| `forge` | `"auto"`, `"github"`, `"gitlab"` or `"none"` | `auto` | Where the repository's pull or merge requests live. `auto` decides from `origin`: `github.com` is GitHub, `gitlab.com` and every host `glab` is signed in to is GitLab, and any other host has none. `gitlab` makes any host GitLab, `github` accepts `github.com` only, and `none` turns pull requests and Checks off. |

The defaults in the table are the app-wide ones, which you can change in **Settings** > **Git**. See [Workspaces](workspaces.md) and [Review](review.md) for what each does.

### `[scripts]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `setup` | string | none | The Setup script. Runs when a Workspace opens, is created or restored, unless its fingerprint is unchanged. |
| `archive` | string | none | The archive script. Runs before a Workspace is archived. |
| `run` | string or table | none | Either a single command, or a table of named scripts, `[scripts.run.<name>]`. A string becomes one script named `run`, with the `play` icon, marked as the default. An empty string is ignored with a warning. |
| `run_mode` | `"concurrent"` or `"nonconcurrent"` | `concurrent` | Whether Run scripts of the same Project run in several Workspaces at once. Another value is ignored with a warning and counts as `concurrent`. |
| `auto_run_after_setup` | boolean | `false` | Start the default Run script when the Setup script exits with 0. The committed value wins; without one, the app-wide setting under **Experimental** applies. |

### `[scripts.run.<name>]`

The table's key is the script's name. The Dock shows it with capital and spaces: `dev-server` appears as **Dev server**.

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `command` | string | none, required | The shell command. An entry without one, or with an empty one, is dropped with the warning **a Run script needs a command**. |
| `icon` | string | `play` | One of the icons below. Any other name is ignored with a warning and the icon is `play`. |
| `default` | boolean | `false` | Marks the script that the Run button and `⌘R` or `Ctrl+Shift+R` start. If two scripts claim it, the first declared keeps it and the other gets the warning **another Run script is already the default**. |
| `available_in` | list of strings | all places | Where the script is offered. A list without `local` hides the script from this Machine: it stays listed as **Not on this machine** and cannot be started. |

The 57 icons: `activity`, `badge-check`, `blocks`, `book-open`, `box`, `bug`, `calculator`, `cloud`, `code`, `cog`, `component`, `container`, `cpu`, `database`, `download`, `eye`, `file-code`, `flame`, `flask-conical`, `folder`, `gauge`, `git-branch`, `git-merge`, `git-pull-request`, `globe`, `hammer`, `hard-drive`, `key`, `layers`, `layout-dashboard`, `list-checks`, `lock`, `microscope`, `monitor`, `network`, `package`, `paintbrush`, `palette`, `play`, `plug`, `refresh-cw`, `repeat`, `rocket`, `search`, `send`, `server`, `settings`, `shield-check`, `smartphone`, `sparkles`, `terminal`, `test-tube`, `timer`, `trending-up`, `upload`, `wrench`, `zap`.

### `[automations.<name>]`

A name takes 1 to 64 letters, digits and `-`. A block is either a command (`command`, `timeout`) or issue pickup (`issues`, `prompt`, `max_active`, `batch`), never both. Ensemblr drops a block that mixes them, lacks a required key or has a value it can't use; a bad `timeout` only falls back to `10m`. An automation does nothing until you turn it on for an Environment, and only the file merged on the Base branch counts. [Automations](automations.md) describes them.

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `every` | string: a whole number and `s`, `m` or `h` | none, required | How often it runs. At least `1m`. |
| `command` | string | none | The shell command to run. |
| `timeout` | string, as `every` | `10m` | How long a run may last before Ensemblr stops it. |
| `issues` | string | none | The ready marker: a workflow status name on Linear and Kaneo, a label name on GitHub and GitLab. |
| `prompt` | string | none | What the Session is told, ahead of the issue's page. |
| `max_active` | number from 1 to 10 | `2` | The most picked-up Sessions of the repository at work at once. |
| `batch` | boolean | `false` | Start one Session in one Workspace for all free ready issues, at most 20. |

### `[infisical]`

The block links the repository to an Infisical project, so a teammate who clones it is pointed at the right secrets. Never write a credential here: the Machine Identity belongs to each Machine. The values reach the environment of terminals and scripts, and they are redacted from the output. See [The Secrets link](integrations.md#the-secrets-link) for the setup and for when a Workspace's own block counts. The block is ignored, with errors, when `project_id` or `environment` is missing or empty.

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `project_id` | string | none, required | The Infisical project id. |
| `environment` | string | none, required | The environment slug to read, such as `dev`. |
| `path` | string | `/` | The secret path inside the environment. |
| `recursive` | boolean | `false` | Also read folders nested under `path`. |
| `site_url` | string, a URL with a scheme | none | The instance address, for a self-hosted or EU cloud deployment. A value without a scheme is ignored. |
| `project_name` | string | none | The project's display name, so the Secrets pane can name it before a fetch. |

Keys that Ensemblr does not model are allowed in this block and kept when the app rewrites it.

### `[linear]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `teams` | list of strings | none | Linear teams whose issues belong to this repository, each as its key (`THE`, matched case-insensitively) or its id. A list picked in **Settings**, **Issues** is used instead of this one. Without either, and without `projects`, the repository takes every connected account's issues. An empty string in the list makes Ensemblr ignore the whole list. |
| `projects` | list of strings | none | Linear projects whose issues belong to this repository, each as its name (matched case-insensitively) or its id. With `teams` too, only those teams' issues in these projects do. A list picked in **Settings**, **Issues** is used instead of this one as well. |

### `[kaneo]`

| Key | Type | Default | Effect |
| --- | --- | --- | --- |
| `projects` | list of strings | none | Kaneo projects whose issues belong to this repository, each as its key (matched case-insensitively) or its exact id. Unset, the repository takes every project you can reach. |

### `[prompts]`

Each key adds text to the instructions of one action. Your own text, set in the **Actions** pane of the Repository Settings, outranks the committed text for you only. Use the first spelling of each row; the others are accepted aliases, and the first one that the file sets wins.

| Key | Aliases | Steers |
| --- | --- | --- |
| `code_review` | `review`, `codeReview` | The Review button. |
| `create_pr` | `createPr` | The Create PR button. |
| `fix_errors` | `fix_check_errors`, `fixCheckErrors`, `fixErrors` | The Fix errors button. |
| `resolve_conflicts` | `resolveConflicts` | The Resolve conflicts button. |
| `branch_rename` | `branch_naming`, `branchNaming`, `branchRename` | The generation of branch names. |
| `general` | none | A master prompt added to the first message of every new Session in the repository. |

All values are strings. See [Review](review.md) for the buttons.

## See also

- [Sessions](sessions.md): the composer, attachments and the `!` shell command in context.
- [Orchestration](orchestration.md): control tools, Child worktrees and the compute queue.
- [Integrations](integrations.md): Infisical and Linear in full.
- [Automations](automations.md): commands and issue pickup on an interval.
- [Workspaces](workspaces.md): creating, archiving and the Git defaults in practice.
- [Settings](settings.md): every Settings pane, including Appearance and the keyboard shortcuts.
