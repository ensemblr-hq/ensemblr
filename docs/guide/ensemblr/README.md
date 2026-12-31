# Ensemblr

Ensemblr runs coding agents side by side, each in its own git worktree, and helps you review and ship what they produce. This page covers what Ensemblr is, how to install it, what the setup wizard does, how to open a first Project, create a first Workspace and start a first Session, and what each part of the Main window shows. It ends with an index of the rest of this guide.

## What Ensemblr is

Ensemblr is a desktop app for macOS and Linux. It drives the agent programs you already use, called Harnesses: Claude Code, Codex, Pi and Muse Code. Ensemblr does not hold their credentials. Each Harness keeps its own sign-in.

The work is organized in four levels:

- A **Project** is a codebase Ensemblr tracks, usually a git repository.
- A **Workspace** is one stream of work on a Project. It has its own worktree and branch, so agents in different Workspaces never touch each other's files.
- A **Session** is one conversation with one Harness inside a Workspace. A Workspace can have any number of them, each in its own chat tab.
- A **Board** shows every Workspace in five columns, from Backlog to Canceled.

A background process, the daemon, owns all the work: Projects, Workspaces, git, terminals and the agents themselves. The app only shows what the daemon reports. If you quit the app, the daemon keeps running agents, and the app picks them up again when you reopen it.

What Ensemblr does:

- Runs Claude Code, Codex, Pi and Muse Code Sessions in any number of Workspaces at once, with a model and thinking level per Session.
- Shows every Workspace on a **Board** with five columns: Backlog, In progress, In review, Done and Canceled.
- Puts Sessions in **Plan Mode**, **AFK** or a stricter **Permission mode**, and checks every tool call an agent makes against the mode it is in.
- Lets one agent orchestrate others: an Orchestrator starts sub-agents in their own chat tabs, or in child worktrees it merges back when they finish.
- Runs setup scripts, run scripts and terminals in a **Dock** under each Workspace, configured by a `.ensemblr/settings.toml` checked into your repository.
- Reviews changes in a diff with comments and viewed marks, opens pull requests on GitHub or merge requests on GitLab through `gh` or `glab`, shows their checks and merges them.
- Creates Workspaces from Linear, Kaneo, GitHub and GitLab issues, and loads secrets from Infisical.
- Runs **Automations** on an interval: a command, or an **Issue pickup** that creates a Workspace for each ready issue (or one for a batch of up to 20) and starts an agent in it with AFK on.
- Has the factory built in: `/factory:adopt` prepares a repository, `/factory:maintain` triages issues or turns them into pull requests, and `/factory:build` turns a spec, an issue, a Figma file or a live site into an app.
- Turns speech into text in the composer, on your own computer.
- Works across your computers: add another computer's Ensemblr as an Environment over SSH or pair your computers in a Fleet, then Move a Workspace from one to another when you choose.

Concierge, a separate app in the same repository, gives agents work outside code repositories. See the [Concierge guide](../concierge/README.md). The two apps meet only through the Ensemblr Bridge, described in [Integrations](integrations.md).

## Install

### Linux

Ensemblr ships for Linux as an AppImage and as a Nix package. This installs the AppImage, its menu entry and the `ensemblr` command for your user:

```sh
curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh
```

On a server, add `-s -- --headless` after `sh` to install only the daemon and the `ensemblr` command. [Install script](../../linux-install.md#install-script) covers both, with updating and uninstalling.

To set it up by hand, download `Ensemblr-<version>-x86_64.AppImage` from GitHub Releases, run `chmod +x` on it and start it. Either way it needs an x86_64 distribution with glibc 2.39 or later, such as Ubuntu 24.04, Debian 13 or Fedora 40, and a Vulkan driver. The release AppImage starts its own daemon and updates itself where supported. Without the script, `Ensemblr-<version>-x86_64.AppImage cli` is the `ensemblr` command. See [Installing on Linux](../../linux-install.md) for details.

To try the Nix package without changing your profile:

```sh
nix build github:ensemblr-hq/ensemblr/release#ensemblr
./result/bin/ensemblr --version
```

`github:ensemblr-hq/ensemblr/release` follows the last release. `github:ensemblr-hq/ensemblr` follows `master`. If you used the default package or Home Manager module with Ensemblr 0.2, switch to `#ensemblr` or `homeManagerModules.ensemblr`. The defaults in this flake select Concierge.

The package contains the daemon, the `ensemblr` command-line client and the app, `ensemblr-app`, with its desktop entry and icons. Nix owns updates: the app does not check for new versions or replace itself.

To install it with Home Manager, add the repository as a flake input and import its module:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    home-manager.url = "github:nix-community/home-manager";
    home-manager.inputs.nixpkgs.follows = "nixpkgs";
    ensemblr.url = "github:ensemblr-hq/ensemblr/release";
  };

  outputs = { nixpkgs, home-manager, ensemblr, ... }: {
    homeConfigurations.me = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      modules = [
        ensemblr.homeManagerModules.ensemblr
        { programs.ensemblr.enable = true; }
      ];
    };
  };
}
```

The module installs the package and a systemd user service for the daemon. Its other options are `package`, `headless` (the daemon and the command-line client only, with no app, for a Machine you reach over SSH; `ui.autostart` must then be off), `daemon.extraPath` (command-line tools added to the daemon's `PATH`), `daemon.environment`, `daemon.shell`, `logLevel`, `portRange` and `ui.autostart`. A switch leaves a running daemon and app on their current binaries; the new version starts the next time each process starts.

On NixOS, other Machines reach this one only when its firewall lets the Fleet port through. Import `ensemblr.nixosModules.ensemblr` and set `programs.ensemblr.fleet.openFirewall = true;`. See [Environments](environments.md) for the Fleet.

### macOS

On a Mac, Ensemblr ships as a signed and notarized `Ensemblr-<version>-<arch>.dmg` for macOS 14 or later. Choose `arm64` for Apple silicon or `x64` for Intel.

1. Download the DMG and check it against `SHA256SUMS`.
2. Open the DMG and drag Ensemblr onto Applications.
3. Open Ensemblr from Applications.

To install with Homebrew instead:

```sh
brew install --cask ensemblr-hq/tap/ensemblr
```

The cask installs the app and the GitHub CLI, `gh`, even if you only use GitLab. It does not install `glab`, which GitLab projects need. The app updates itself, so the cask is marked `auto_updates true`: a plain `brew upgrade` skips a copy that is already current but still replaces one older than the tap's version. `--greedy` also checks auto-updating casks, but it won't upgrade a copy whose recorded version equals the tap's.

The app starts its bundled daemon on demand. To update by hand, download a newer DMG and replace the app.

### From Ensemblr 0.2

Ensemblr no longer moves anything over from 0.2. Install the current version and add your Projects by hand.

### Updates

The DMG, the Homebrew cask and the AppImage update themselves. When a new version has been downloaded, a notice in the window says **Version … is ready to install.** with **Restart to update**.

![A notice saying version 3.2.1 is ready to install, with a Restart to update button](images/readme-update-ready.png)

If restarting would stop work, the app asks first and says how many items it would stop: turns, scripts, programs running in terminals and compute jobs.

![A dialog asking to install version 3.2.1 and restart, warning that three items will stop](images/readme-update-confirm.png)

Where the app cannot replace itself, the notice gives the reason and offers **Download update**.

![A notice saying version 3.2.1 is available and must be downloaded by hand, with a Download update button](images/readme-update-blocked.png)

If a new version fails its check after it is installed, Ensemblr puts the previous version back where it can. It doesn't when the new version changed how data is stored, or when the backup fails its own check. Either way, the failed version no longer blocks a later update.

**Check for Updates** in the app menu looks for a new version right away. [Settings](settings.md) has the automatic update switch.

## Before you start

Ensemblr needs three things on your Machine:

- git.
- At least one Harness, installed and signed in.
- The GitHub CLI, `gh`, or the GitLab CLI, `glab`, signed in, if you want to clone your repositories or open pull and merge requests.

You do not have to prepare all of this by hand. The setup wizard checks each one and, where it can, offers to install it or start its sign-in for you.

## The setup wizard

The first time Ensemblr opens, and while no wizard has finished, a column covers the window with the setup wizard. **Skip for now** on the first step leaves it. The Harness, forge and tracker steps can wait with **Do this later**, and you can run the wizard again whenever you like.

![The wizard's first step, offering Open a Project, Clone a Project and Quick start](images/readme-wizard-welcome.png)

The wizard has five steps, and the progress line, **Step 1 of 3** and so on, counts the three in the middle.

| Step | Title | What it does |
| --- | --- | --- |
| Welcome | **Welcome to Ensemblr** | Asks how you want to start: **Open a Project**, **Clone a Project** or **Quick start**. You can also pick none of them and decide later. |
| Harness | **Choose an agent** | Lists Claude Code, Codex, Pi and Muse Code with their state. One installed and signed in is enough to continue. |
| Forge | **Connect a forge** | Checks git, then `gh` and the GitHub sign-in, or `glab` and the GitLab sign-in. One forge is enough. |
| Trackers | **Trackers** | Optional. Connects Linear or Kaneo, so Workspaces can link to issues and agents can work on them. |
| Ready | **Ready to start** | Shows what is set up, with a tally such as **3 of 3 ready**, and performs the start you picked. |

![The Choose an agent step with Codex ready and Claude Code, Pi and Muse Code not installed](images/readme-wizard-harness.png)

On the Harness and forge steps, a check that fails comes with a fix:

- **Install** (macOS only) runs the program's own installer after you click. It never asks for an administrator password. Claude Code, Codex and Muse Code also offer **Use Homebrew**. Where there is no button, the wizard shows an install command to copy, or the vendor's page.
- **Sign in** or **Sign in again** starts the program's own sign-in and waits for you to finish it in the browser.
- **Copy**, **Open guide**, **Open settings** and **Open file** hand you a command or a page to use yourself.

Claude Code also offers **Use a Console account** for an Anthropic Console sign-in instead of a subscription. Muse Code signs in with a code instead of opening a browser: the wizard shows it, with **Open page** for Meta's page.

![The Choose an agent step with Install buttons for Claude Code, Codex and Muse Code and an install command for Pi](images/readme-wizard-fixes.png)

![The Connect a forge step with git, both CLIs and both sign-ins ready](images/readme-wizard-forge.png)

A Harness version newer than any Ensemblr was tested with has a mark beside it. It should work normally.

Continue is available once the step's gate passes. When it does not, **Do this later** defers the step and moves on, and **Check again** re-runs the checks after you fix something by hand. The Harness step reads **Get one agent ready first.** and the forge step reads **Install git, then install gh or glab and sign in, first.** until their gates pass. Trackers are optional, so Continue is always available there.

![The Trackers step with Connect Linear and Connect Kaneo buttons](images/readme-wizard-trackers.png)

Ready lists what is still missing and what it costs you: no agent can start until one is installed and signed in, pull and merge requests do not work until `gh` or `glab` is installed and signed in, and Workspaces do not link to Linear or Kaneo issues until one is connected. Its main button is the start you picked on Welcome (**Clone a Project**, **Open a folder** or **Create a Project**), or **Open Ensemblr** if you picked none.

![The Ready to start step, with one of three items ready](images/readme-wizard-ready.png)

To run the wizard again, choose **Setup Wizard…** from the Help menu, or use **Re-run wizard** under Diagnostics in Settings. Running it again changes nothing you already set. [Settings](settings.md) covers the setup checks, **Fix**, **Install** and **Sign-in** in full.

## Open your first Project

A Project is a codebase on a Machine. There are three ways to add one, from the wizard or from the **New Project** menu at the top of the sidebar.

- **Open Project…** (**Open a Project** in the wizard) picks a checkout already on your computer and uses it where it is.
- **Open Repository…** (**Clone a Project** in the wizard) clones a repository from GitHub or GitLab, or from any git URL.
- **Quick Start…** (**Quick start** in the wizard) creates a new private repository for you.

![The New Project menu with Open Project, Open Repository and Quick Start](images/readme-new-project-menu.png)

Ensemblr shows the new Project in the sidebar. The setup script, run scripts and other per-Project settings live in `.ensemblr/settings.toml`; see [Terminals and scripts](terminals.md).

## Create your first Workspace

1. Select a Project in the sidebar. Its row also has a **+** button (**New Workspace in …**) that does the same in one click.
2. Press `⌘N` on macOS or `Ctrl+N` on Linux, or choose **New Workspace** from the File menu.

Ensemblr cuts a new worktree from the Project's default branch, on a branch of its own, and selects it. It then runs the Project's setup script, if it has one, in the Dock. To start from a different branch, a pull request or a tracker issue, use **Create Workspace from…** (`⇧⌘N` or `Ctrl+Shift+N`). [Workspaces](workspaces.md) covers all of this. Ensemblr can also start work by itself, from a Project's automations or from picked-up issues, and tells you when one of them needs you: see [Automations](automations.md).

## Start your first Session

A Workspace always has a chat tab, and a new one starts with an empty tab in the centre region. If you closed it, press `⌘T` or `Ctrl+T` for a new one.

1. Click the message field. Its placeholder starts with **Message the agent.**
2. Optionally choose a model with the **Choose model** button. A Session keeps the Harness it starts with, so pick before the first message.
3. Type what you want done and press Enter to send. The hint under the field shows the send key and how to add a new line.

The agent's answer streams into the timeline above the field. While it works you can press **Stop**, or `⌘.` on macOS and `Ctrl+.` on Linux. When the agent needs you, because it wants approval, has a question or has a plan to review, the Workspace shows a **Needs you** mark in the sidebar and the tray. Press `⌘J` or `Ctrl+J` to jump to it. [Sessions](sessions.md) covers the Composer, the timeline and every Session control, and [Agent modes](agent-modes.md) covers what agents may do without asking.

## A tour of the Main window

The Main window has a title band across the top and four regions below it: the sidebar, the centre, the right panel and the Dock.

![The Main window: sidebar, chat tabs with a Session, the Composer, the right panel on its Agents tab and the Dock closed to its tabs](images/readme-main-window.png)

Press `F6` to move focus from one region to the next and `Shift+F6` to move back. `Escape` closes the nearest layer, such as a dialog or a menu. Short notices, such as a refused paste or a pull request joining the merge queue, appear at the top right of the window.

![A notice saying a pull request joined the merge queue](images/readme-toast.png)

### Title band

The band holds the sidebar toggle and, on Linux, a **Menu** button that stands in for the menu bar. Next to them it shows where you are: the Project, the Workspace and, on a wide enough window, the branch and the Base branch it merges into.

![The left of the title band: sidebar toggle, Project, Workspace and the No base branch chip](images/readme-title-band.png)

![The Menu button on Linux, open on its menus: Ensemblr, File, Edit, View, Window and Help](images/readme-linux-menu.png)

Each entry opens a submenu with the commands the macOS menu bar holds. **File** and **View** are longer than the submenu shows at once, so they scroll.

![The Ensemblr menu open on Linux](images/readme-menu-app.png)

![The top of the File menu](images/readme-menu-file.png)

![The end of the File menu, with Pull or Merge Request, Changes, Close Tab and Close Window](images/readme-menu-file-end.png)

![The Edit menu, with Undo, Cut, Copy, Send, Stop and the plan commands](images/readme-menu-edit.png)

![The top of the View menu](images/readme-menu-view.png)

![The middle of the View menu, with the run script commands, the right panel tabs and the diff choices](images/readme-menu-view-middle.png)

![The end of the View menu, with Command Palette, Settings and Appearance](images/readme-menu-view-end.png)

![The Window menu](images/readme-menu-window.png)

![The Help menu, with Keyboard Shortcuts, Setup Wizard and Copy Diagnostics Bundle](images/readme-menu-help.png)

On the right are the linked issue and the pull request's state when there are any, the **Open in** button and the right panel's toggle.

![The pull request's number and Ready to merge state, with its Merge button](images/readme-title-pr.png)

![A linked issue beside the right panel toggle](images/readme-title-issue.png)

### Sidebar

From top to bottom, the sidebar holds:

- **New Project** and a search button that opens the **Filter Projects and Workspaces** field.
- **Board**, **History**, **Issues** (only while a tracker account is connected or a Project has a GitHub or GitLab repository) and **Needs you** (only while something waits, with a count).
- **Pinned** Workspaces, then your **Projects**, each with its Workspaces.
- The footer: a health mark, then **Settings** and **Keyboard shortcuts**. A bell appears beside the health mark while agents have left you messages, and a globe when you have other Machines.

Each Workspace row carries a mark for what its agents are doing: **Idle**, **Working**, **Needs you: approval**, **Needs you: a question**, **Needs you: a password**, **Needs you: a plan to review**, **Needs you: an agent left a message** or **Finished, unread**. It also shows the pull request's state, from **No pull request yet** to **Pull request #12 merged**. The row's **More** menu holds Pin, Rename, Archive and the other Workspace actions.

The health mark summarizes the daemon and each Harness, for example **Ready** or **No agent installed**. Click it for the details, any setup checks that need a look and **Open Diagnostics**.

![The health popover: the daemon, each Harness, two setup checks and Open Diagnostics](images/readme-health.png)

The bell lists **Messages from agents**. Opening one goes to its Workspace and clears it.

![The Messages from agents popover with three messages](images/readme-messages.png)

The globe lists each Machine and whether it is connected, with **Open settings**.

![The globe popover listing four Machines and their connection states](images/readme-machines.png)

### Centre

The centre shows one of four things:

- The selected Workspace's **chat tabs**, one Session each, with **New chat** to add a tab.
- The **Board**, every Workspace in five columns: Backlog, In progress, In review, Done and Canceled.
- **History**, the archived Workspaces, which you can restore or delete.
- **Issues**, the issues of your connected trackers and of your Projects' GitHub and GitLab repositories.

With no Project yet, it shows the line **Run coding agents side by side, each in its own worktree.** above **Open a Project**, **Clone a Project** and **Quick start**.

![The first screen, with no Project yet and three ways to add one](images/readme-welcome-screen.png)

An empty Board column says that it has nothing in it.

![A Board with all five columns empty](images/readme-board-empty.png)

### When the daemon is not there

If the app cannot use the daemon, the centre says why. **Can't reach the Ensemblr daemon.** means Ensemblr is still trying, with longer waits between tries; **Retry** tries at once, as does **Retry Connecting** in the File menu.

![The Can't reach the Ensemblr daemon message with a Retry button](images/readme-daemon-unreachable.png)

When the system’s service manager cannot start the daemon, the message repeats what the service manager said.

![The Can't reach the Ensemblr daemon message quoting a failed systemctl start, with Details and Retry](images/readme-no-daemon-service.png)

When the daemon stops as it starts, the message names the reason and offers the log and diagnostics. One example is a folder that belongs to Concierge:

![A message that the daemon won't use a folder, with Copy path, Open log and Copy diagnostics](images/readme-daemon-refused.png)

A damaged history database has a **Recovery help** button that shows the file to move aside. Ensemblr then starts with an empty history.

![A message that Ensemblr can't open its local history, with a Recovery help button](images/readme-history-unreadable.png)

After an update, an app older than the running daemon asks you to quit and reopen it.

![The Versions don't match screen](images/readme-versions.png)

When the two versions don't match and the app is not the older one, the centre reads **The running daemon is from another version of Ensemblr.** and shows the command that stops it. Run the command in a terminal, then select **Retry**.

![The message that the running daemon is from another version, with a pkill command and Retry](images/readme-daemon-mismatch.png)

### Right panel

The right panel has four tabs for the selected Workspace: **Agents**, **All files**, **Changes** and **Checks**. **Agents** lists the Workspace's Sessions and their state, see [Orchestration](orchestration.md). **All files** lists the worktree's files. **Changes** and **Checks** hold the diff, the review comments and the pull request's checks, see [Review](review.md). Each tab's tools float over its content.

![The right panel on its Changes tab, with a stopped rebase and the changed files](images/readme-right-panel.png)

### Dock

The Dock is the lower region. It has **Setup**, **Run** and **Terminal** tabs: the Project's setup script, its run scripts and your own shells. See [Terminals and scripts](terminals.md).

### Shortcuts for the window

| Action | macOS | Linux |
| --- | --- | --- |
| Command palette | `⌘K` | `Ctrl+K` |
| New Workspace | `⌘N` | `Ctrl+N` |
| Create Workspace from… | `⇧⌘N` | `Ctrl+Shift+N` |
| New chat tab | `⌘T` | `Ctrl+T` |
| Toggle sidebar | `⌘B` | `Ctrl+B` |
| Toggle right panel | `⌥⌘B` | `Ctrl+Alt+B` |
| Toggle Dock | `⌥⌘J` | `Ctrl+Alt+J` |
| Jump to Needs You | `⌘J` | `Ctrl+J` |
| Settings | `⌘,` | `Ctrl+,` |
| Keyboard shortcuts | `⌘/` | `Ctrl+/` |
| Next, previous region | `F6`, `Shift+F6` | `F6`, `Shift+F6` |

The palette, opened with **Command Palette…**, searches commands, Workspaces, Projects, chats and files. It is also the quickest way to find a command whose shortcut you do not remember. [Settings](settings.md) lists every shortcut.

## Closing the window and quitting

Closing the window leaves Ensemblr running in the tray, and the first time it does, a notice says so and how many agents keep working. Open the window again from the tray. Where there is no tray to bring it back, such as GNOME without a tray extension, closing the window quits the app. Quitting (`⌘Q` on macOS) ends the app but not the daemon, so agents keep working. **Stop All Agents and Quit…** asks first, then stops every agent on this Machine mid-turn and stops the daemon too.

![A dialog asking to stop 13 Sessions and quit](images/readme-stop-all.png)

The tray menu holds **Open Ensemblr**, up to 12 Workspaces whose agents are working or waiting for you, **Quit Ensemblr** and **Stop All Agents and Quit…**.

![The tray menu on Linux: Open Ensemblr, the busy Workspaces, Quit Ensemblr and Stop All Agents and Quit](images/readme-tray-menu.png)

## The star invitation

Once, on a later launch after you finish the setup wizard, a dialog asks for a star on GitHub. **Star on GitHub** opens the repository in your browser. Either that or **No thanks** closes it for good, unless a later release asks everybody again.

![A dialog asking to support Ensemblr with a star on GitHub](images/readme-star.png)

## Index of this guide

| Page | Covers |
| --- | --- |
| [Ensemblr](README.md) | This page: install, the setup wizard, a first Project, Workspace and Session, a tour of the Main window. |
| [Workspaces](workspaces.md) | Projects, Workspaces, base and owned branches, creating a Workspace from a branch, pull request or issue, archiving, the Board and Moves, linked directories, Open in. |
| [Sessions](sessions.md) | Chat tabs, Harnesses, models and thinking levels, the Composer, the timeline, questions, Session branches, checkpoints, Restart, failure details and Harness activity. |
| [Agent modes](agent-modes.md) | Plan Mode, AFK, Permission modes, the delivery loop and what the app enforces on every agent tool call. |
| [Orchestration](orchestration.md) | Orchestrators, Managers and Leaves, the Agents panel, Promote, the control layer, Child worktrees and Merge back, the compute queue. |
| [Automations](automations.md) | A Project's automations, issue pickup and the built-in factory. |
| [Terminals and scripts](terminals.md) | The Dock, terminals, shell commands, setup and run scripts, the full `.ensemblr/settings.toml` reference. |
| [Review](review.md) | The Changes panel, diffs, review comments, review Sessions, pull requests, checks, merging and close-out. |
| [GitLab](gitlab.md) | Opening a GitLab project, signing in with `glab`, self-managed hosts and the `git.forge` setting, merge requests, merge methods and what is unknown on older servers. |
| [Kaneo](kaneo.md) | Connecting a Kaneo account, its issues, and linking them to Workspaces. |
| [Integrations](integrations.md) | GitHub, GitLab, Linear, Kaneo, Infisical and the Ensemblr Bridge with Concierge. |
| [What agents remember](memory.md) | The shared memory: what gets saved, who can save, imports and the Fleet. |
| [Settings](settings.md) | Every Settings section, appearance, languages, keyboard shortcuts, the command palette, setup checks and fixes, the tray. |
| [Environments](environments.md) | Machines, Environments, the Fleet, Channels and workspace sync. |
| [Command-line client](cli.md) | The `ensemblr` command. |

## See also

- [Workspaces](workspaces.md)
- [Sessions](sessions.md)
- [What agents remember](memory.md)
- [Settings](settings.md)
