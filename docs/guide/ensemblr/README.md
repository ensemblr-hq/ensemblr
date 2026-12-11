# Ensemblr

Ensemblr runs coding agents side by side, each in its own git worktree, and helps you review and ship what they produce. This page covers what Ensemblr is, how to install it, what the setup wizard does, how to open a first Project, create a first Workspace and start a first Session, and what each part of the Main window shows. It ends with an index of the rest of this guide.

## What Ensemblr is

Ensemblr is a desktop app for macOS and Linux. It drives the agent programs you already use, called Harnesses: Claude Code, Codex and Pi. Ensemblr does not hold their credentials. Each Harness keeps its own sign-in.

The work is organized in four levels:

- A **Project** is a codebase Ensemblr tracks, usually a git repository.
- A **Workspace** is one stream of work on a Project. It has its own worktree and branch, so agents in different Workspaces never touch each other's files.
- A **Session** is one conversation with one Harness inside a Workspace. A Workspace can have any number of them, each in its own chat tab.
- A **Board** shows every Workspace in five columns, from Backlog to Canceled.

A background process, the daemon, owns all the work: Projects, Workspaces, git, terminals and the agents themselves. The app only shows what the daemon reports. If you quit the app, the daemon keeps running agents, and the app picks them up again when you reopen it.

Concierge, a separate app in the same repository, gives agents work outside code repositories. See the [Concierge guide](../concierge/README.md). The two apps meet only through the Ensemblr Bridge, described in [Integrations](integrations.md).

## Install

### Linux

Ensemblr ships for Linux as an AppImage and as a Nix package.

Download `Ensemblr-<version>-x86_64.AppImage` from GitHub Releases, run `chmod +x` on it and start it. It needs an x86_64 distribution with glibc 2.39 or later, such as Ubuntu 24.04, Debian 13 or Fedora 40, and a Vulkan driver. The release AppImage starts its own daemon and updates itself where supported. Run `Ensemblr-<version>-x86_64.AppImage cli` to use the `ensemblr` command. See [Installing on Linux](../../linux-install.md) for details.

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

The cask installs the app and the GitHub CLI, `gh`. The app updates itself, so the cask is marked `auto_updates true`: a plain `brew upgrade` skips a copy that is already current but still replaces one older than the tap's version, which is how an Ensemblr 0.2 install reaches 0.3.0. `brew upgrade --cask ensemblr` is the command that moves a 0.2.6 install to 0.3.0. `--greedy` also checks auto-updating casks, but it won't upgrade a copy whose recorded version equals the tap's.

The app starts its bundled daemon on demand. To update by hand, download a newer DMG and replace the app.

### From Ensemblr 0.2

If you used Ensemblr 0.2, an installed copy can add its Projects, Workspaces and resumable Sessions on macOS and Linux. Quit 0.2 before applying the review. If you dismissed the first-launch offer, open **Move from Ensemblr 0.2…** from the app menu or command palette. See [Environments](environments.md).

## Before you start

Ensemblr needs three things on your Machine:

- git.
- At least one Harness, installed and signed in.
- The GitHub CLI, `gh`, signed in, if you want to clone from GitHub or open pull requests.

You do not have to prepare all of this by hand. The setup wizard checks each one and, where it can, offers to install it or start its sign-in for you.

## The setup wizard

The first time Ensemblr opens, and while no wizard has finished, a column covers the window with the setup wizard. **Skip for now** on the first step leaves it. Every other step can wait with **Do this later**, and you can run the wizard again whenever you like.

![The wizard's first step, asking how to start](images/readme-wizard-welcome.png)

The wizard has five steps, and the progress line, **Step 1 of 3** and so on, counts the three that have a gate.

| Step | Title | What it does |
| --- | --- | --- |
| Welcome | **Welcome to Ensemblr** | Asks how you want to start: **Open a GitHub Project**, **Open a Project** or **Quick start**. You can also pick none of them and decide later. |
| Harness | **Choose an agent** | Lists Claude Code, Codex and Pi with their state. One installed and signed in is enough to continue. |
| GitHub | **Set up GitHub** | Checks git, `gh` and the GitHub sign-in. |
| Linear | **Connect Linear** | Optional. Lets agents read the issue a Workspace comes from and move it along. |
| Ready | **Ready to start** | Shows what is set up, with a tally such as **3 of 3 ready**, and performs the start you picked. |

![The Harness step with Codex ready and Claude Code and Pi not installed](images/readme-wizard-harness.png)

On the Harness and GitHub steps, a check that fails shows a problem and a fix. A fix is one of these buttons:

- **Install** (macOS only) runs the program's own installer after you click. It never asks for an administrator password. On Linux the wizard offers the install command to copy, or the vendor's page.
- **Sign in** or **Sign in again** starts the program's own sign-in and waits for you to finish it in the browser.
- **Copy**, **Open guide**, **Open settings** and **Open file** hand you a command or a page to use yourself.

Claude Code also offers **Use a Console account** for an Anthropic Console sign-in instead of a subscription.

Continue is available once the step's gate passes. When it does not, **Do this later** defers the step and moves on, and **Check again** re-runs the checks after you fix something by hand. The Harness step reads **Get one agent ready first.** and the GitHub step reads **Install git and gh, and sign in to GitHub, first.** until their gates pass. Linear is optional, so Continue is always available there.

Ready lists anything you deferred and what it costs you: no agent can start until one is installed and signed in, pull requests do not work until GitHub is signed in, and Workspaces do not link to Linear issues until Linear is connected. Its last button is the start you picked on Welcome (**Open a GitHub Project**, **Open a folder** or **Create a Project**), or **Open Ensemblr** if you picked none.

To run the wizard again, choose **Setup Wizard…** from the Help menu, or use **Re-run wizard** under Diagnostics in Settings. Running it again changes nothing you already set. [Settings](settings.md) covers the setup checks, **Fix**, **Install** and **Sign-in** in full.

## Open your first Project

A Project is a codebase on a Machine. There are three ways to add one, from the wizard or from the **New Project** menu at the top of the sidebar.

- **Open Project…** (also **Open a Project** in the wizard) picks a checkout already on your computer and uses it where it is.
- **Open GitHub Project…** clones one of your repositories, or any repository by its URL.
- **Quick Start…** creates a new private repository for you.

Ensemblr shows the new Project in the sidebar. The setup script, run scripts and other per-Project settings live in `.ensemblr/settings.toml`; see [Terminals and scripts](terminals.md).

## Create your first Workspace

1. Select a Project in the sidebar. Its row also has a **+** button (**New Workspace in …**) that does the same in one click.
2. Press `⌘N` on macOS or `Ctrl+N` on Linux, or choose **New Workspace** from the File menu.

Ensemblr cuts a new worktree from the Project's default branch, on a branch of its own, and selects it. It then runs the Project's setup script, if it has one, in the Dock. To start from a different branch, a pull request or a tracker issue, use **Create Workspace from…** (`⇧⌘N` or `Ctrl+Shift+N`). [Workspaces](workspaces.md) covers all of this.

## Start your first Session

A Workspace always has a chat tab, and a new one starts with an empty tab in the centre region. If you closed it, press `⌘T` or `Ctrl+T` for a new one.

1. Click the message field. Its placeholder starts with **Message the agent.**
2. Optionally choose a model with the **Choose model** button. A Session keeps the Harness it starts with, so pick before the first message.
3. Type what you want done and press Enter to send. The hint under the field shows the send key and how to add a new line.

The agent's answer streams into the timeline above the field. While it works you can press **Stop**, or `⌘.` on macOS and `Ctrl+.` on Linux. When the agent needs you, because it wants approval, has a question or has a plan to review, the Workspace shows a **Needs you** mark in the sidebar and the tray. Press `⌘J` or `Ctrl+J` to jump to it. [Sessions](sessions.md) covers the Composer, the timeline and every Session control, and [Agent modes](agent-modes.md) covers what agents may do without asking.

## A tour of the Main window

The Main window has a title band across the top and four regions below it: the sidebar, the centre, the right panel and the Dock.

![The Main window: sidebar, chat tabs with a Session, the Composer and the Dock](images/readme-main-window.png)

Press `F6` to move focus from one region to the next and `Shift+F6` to move back. `Escape` closes the nearest layer, such as a dialog or a menu.

### Title band

The band holds the sidebar toggle and, on Linux, a **Menu** button that stands in for the menu bar. Next to them it shows where you are: the Project, the Workspace and, on a wide enough window, the branch, with the Base branch it merges into. It also shows the Workspace's changes against that Base branch (for example `+412 −38 · 9 files`), the linked issue and the pull request's state when there are any, the **Open in** button and the right panel's toggle.

### Sidebar

From top to bottom, the sidebar holds:

- **New Project** and a search field, **Filter Projects and Workspaces**.
- **Board**, **History**, **Linear** (only while a Linear account is connected) and **Needs you** (only while something waits, with a count).
- **Pinned** Workspaces, then your **Projects**, each with its Workspaces.
- The footer: a health mark, then **Settings** and **Keyboard shortcuts**.

Each Workspace row carries a mark for what its agents are doing: **Idle**, **Working**, **Needs you: approval**, **Needs you: a question**, **Needs you: a password**, **Needs you: a plan to review** or **Finished, unread**. It also shows the pull request's state, from **No pull request yet** to **Pull request #12 merged**. The row's **More** menu holds Pin, Rename, Archive and the other Workspace actions.

The health mark in the footer summarizes the daemon and each Harness, for example **Ready** or **No agent installed**. Click it for the details and a shortcut to Diagnostics.

### Centre

The centre shows one of four things:

- The selected Workspace's **chat tabs**, one Session each, with **New chat** to add a tab.
- The **Board**, every Workspace in five columns: Backlog, In progress, In review, Done and Canceled.
- **History**, the archived Workspaces, which you can restore or delete.
- **Linear**, your Linear issues, when Linear is connected.

With no Project yet, it shows a welcome screen with the line **Run coding agents side by side, each in its own worktree.**

### Right panel

The right panel has four tabs for the selected Workspace: **Agents**, **All files**, **Changes** and **Checks**. **Agents** lists the Workspace's Sessions and their state, see [Orchestration](orchestration.md). **Changes** and **Checks** hold the diff, the review comments and the pull request's checks, see [Review](review.md).

![The right panel on its Changes tab, beside a chat tab](images/readme-right-panel.png)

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

## Index of this guide

| Page | Covers |
| --- | --- |
| [Ensemblr](README.md) | This page: install, the setup wizard, a first Project, Workspace and Session, a tour of the Main window. |
| [Workspaces](workspaces.md) | Projects, Workspaces, base and owned branches, creating a Workspace from a branch, pull request or issue, archiving, the Board and Moves, linked directories, Open in. |
| [Sessions](sessions.md) | Chat tabs, Harnesses, models and thinking levels, the Composer, the timeline, questions, Session branches, checkpoints, Restart, failure details and Harness activity. |
| [Agent modes](agent-modes.md) | Plan Mode, AFK, Permission modes, the delivery loop and what the app enforces on every agent tool call. |
| [Orchestration](orchestration.md) | Orchestrators, Managers and Leaves, the Agents panel, Promote, the control layer, Child worktrees and Merge back, the compute queue. |
| [Terminals and scripts](terminals.md) | The Dock, terminals, shell commands, setup and run scripts, the full `.ensemblr/settings.toml` reference. |
| [Review](review.md) | The Changes panel, diffs, review comments, review Sessions, pull requests, checks, merging and close-out. |
| [GitLab](gitlab.md) | Opening a GitLab project, signing in with `glab`, self-managed hosts and the `git.forge` setting, merge requests, merge methods and what is unknown on older servers. |
| [Integrations](integrations.md) | GitHub, Linear, Infisical, other trackers and the Ensemblr Bridge with Concierge. |
| [Settings](settings.md) | Every Settings section, appearance, languages, keyboard shortcuts, the command palette, setup checks and fixes, the tray. |
| [Environments](environments.md) | Machines, Environments, the Fleet, Channels, workspace sync and the cutover from Ensemblr 0.2. |
| [Command-line client](cli.md) | The `ensemblr` command. |

## See also

- [Workspaces](workspaces.md)
- [Sessions](sessions.md)
- [Settings](settings.md)
