<h1 align="center">
  <a href="https://www.ensemblr.dev"><img src="packaging/linux/ensemblr-icons/512.png" alt="Ensemblr's app icon" width="128" height="128"></a><br>
  Ensemblr
</h1>

<p align="center">
  Desktop apps for running AI agents on your own machine, for macOS and Linux.
</p>

<p align="center">
  <a href="https://www.ensemblr.dev"><strong>Website</strong></a> ·
  <a href="#download"><strong>Download</strong></a> ·
  <a href="docs/guide/ensemblr/README.md"><strong>Ensemblr guide</strong></a> ·
  <a href="docs/guide/concierge/README.md"><strong>Concierge guide</strong></a>
</p>

<p align="center">
  <a href="https://github.com/ensemblr-hq/ensemblr/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/release/ensemblr-hq/ensemblr.svg?variant=ghost&amp;font=geist-mono&amp;mode=dark&amp;label=RELEASE&amp;logo=lu:Tag&amp;valueColor=60A5FA"><img alt="Latest release" src="https://shieldcn.dev/github/release/ensemblr-hq/ensemblr.svg?variant=ghost&amp;font=geist-mono&amp;mode=light&amp;label=RELEASE&amp;logo=lu:Tag&amp;valueColor=2563EB"></picture></a>
  <a href="https://github.com/ensemblr-hq/ensemblr/actions/workflows/ci.yml"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/ci/ensemblr-hq/ensemblr.svg?variant=ghost&amp;font=geist-mono&amp;mode=dark&amp;workflow=ci.yml&amp;branch=master&amp;label=CI&amp;logo=lu:Hammer&amp;valueColor=4ADE80"><img alt="CI status on master" src="https://shieldcn.dev/github/ci/ensemblr-hq/ensemblr.svg?variant=ghost&amp;font=geist-mono&amp;mode=light&amp;workflow=ci.yml&amp;branch=master&amp;label=CI&amp;logo=lu:Hammer&amp;valueColor=16A34A"></picture></a>
  <a href="LICENSE-APACHE"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/LICENSE-Apache--2.0.svg?variant=ghost&amp;font=geist-mono&amp;mode=dark&amp;logo=lu:Scale"><img alt="License: Apache-2.0" src="https://shieldcn.dev/badge/LICENSE-Apache--2.0.svg?variant=ghost&amp;font=geist-mono&amp;mode=light&amp;logo=lu:Scale"></picture></a>
  <br>
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/MACOS-14%2B.svg?variant=ghost&amp;font=geist-mono&amp;mode=dark&amp;logo=apple"><img alt="macOS 14 or later" src="https://shieldcn.dev/badge/MACOS-14%2B.svg?variant=ghost&amp;font=geist-mono&amp;mode=light&amp;logo=apple"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/LINUX-x86--64.svg?variant=ghost&amp;font=geist-mono&amp;mode=dark&amp;logo=linux"><img alt="Linux on x86-64" src="https://shieldcn.dev/badge/LINUX-x86--64.svg?variant=ghost&amp;font=geist-mono&amp;mode=light&amp;logo=linux"></picture>
  <picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/RUST-GPUI.svg?variant=ghost&amp;font=geist-mono&amp;mode=dark&amp;logo=rust&amp;valueColor=FB923C"><img alt="Written in Rust with GPUI" src="https://shieldcn.dev/badge/RUST-GPUI.svg?variant=ghost&amp;font=geist-mono&amp;mode=light&amp;logo=rust&amp;valueColor=EA580C"></picture>
</p>

<p align="center">
  <img src="docs/guide/ensemblr/images/readme-main-window.png" alt="Ensemblr's Main window: the sidebar with Projects and Workspaces, a Session in a chat tab, the composer, the Dock and the right panel listing the agents at work">
</p>

This repository holds two desktop apps that drive the agent programs you already have installed: Claude Code, Codex and Pi.

- **Ensemblr** runs coding agents side by side in Workspaces, each Workspace on its own git worktree and branch, and helps you review and ship what they write.
- **Concierge** gives agents work outside code repositories: documents, invoices, photo archives, recurring chores.

Both apps are written in Rust with GPUI, the UI framework from the Zed editor. Each one is a background daemon that owns all the work, plus a thin app window and a command-line client that talk to it. The apps never read, store or proxy your Claude, Codex or Pi credentials: each agent program keeps its own sign-in.

## Download

Version 0.3.6:

| | macOS, Apple silicon | macOS, Intel | Linux, x86-64 |
| --- | --- | --- | --- |
| Ensemblr | [DMG](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/Ensemblr-0.3.6-arm64.dmg) | [DMG](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/Ensemblr-0.3.6-x64.dmg) | [AppImage](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/Ensemblr-0.3.6-x86_64.AppImage) |
| Concierge | [DMG](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/EnsemblrConcierge-0.3.6-arm64.dmg) | [DMG](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/EnsemblrConcierge-0.3.6-x64.dmg) | [AppImage](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/EnsemblrConcierge-0.3.6-x86_64.AppImage) |

The Mac apps need macOS 14 or later and are signed and notarized. The AppImages need glibc 2.39 or later, as on Ubuntu 24.04, Debian 13 or Fedora 40. They also need FUSE; [Installing on Linux](docs/linux-install.md#what-the-distribution-has-to-provide) says what to do without it. Check a download against [`SHA256SUMS`](https://github.com/ensemblr-hq/ensemblr/releases/download/v0.3.6/SHA256SUMS). For Homebrew and Nix, see [Install](#install).

## Ensemblr

You add a git repository as a **Project** and start **Workspaces** on it. Each Workspace has its own worktree and branch, so several agents can work on the same codebase at once without touching each other's files. Inside a Workspace you talk to agents in **Sessions**, one per chat tab, and watch their changes appear in the diff as they work.

What Ensemblr does:

- Runs Claude Code, Codex and Pi Sessions in any number of Workspaces at once, with a model and thinking level per Session.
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

![The Board with Workspaces in its columns](docs/guide/ensemblr/images/workspaces-board.png)

Start with the [Ensemblr guide](docs/guide/ensemblr/README.md).

## Concierge

Concierge is for work that isn't code. You describe a job in a **Task**, choose the Folders the agent may use and how far it may reach, and the files it creates or changes appear beside the conversation.

What Concierge does:

- Runs Tasks as Chats, with no Folder, or as Cowork tasks that read and write the files in the Folders you attach. Projects group Tasks that share Folders, Instructions and Memory, and Skills teach every Task how to do a kind of work.
- Sets how far each agent reaches with its **Access level**. Below Full access the agent runs inside an OS sandbox; at Full access it acts as you. Concierge can also stop and ask before an agent acts.
- Connects agents to online services, apps and programs on your computer through **Connectors**, with Browser control and Computer use for the jobs that need them.
- Runs **Automations** on a schedule, when something in a watched Folder changes, on a local webhook call, at login or wake, or from a terminal command.
- Opens a **Quick panel** from a global shortcut, takes files, links and text shared from other apps, and puts an icon in the tray or menu bar.
- Syncs Tasks and Projects across your Machines through a Sync server you can host yourself, with end-to-end encryption, Published copies and Collaborators.

![Concierge's Main window with a Task asking to create a file](docs/guide/concierge/images/readme-main-window-task.png)

Start with the [Concierge guide](docs/guide/concierge/README.md).

## Install

Every [release](https://github.com/ensemblr-hq/ensemblr/releases) has the files under [Download](#download). The apps also install with Nix on Linux and Homebrew on macOS:

| App | Linux | macOS |
| --- | --- | --- |
| Ensemblr | Nix package, Home Manager module, or `Ensemblr-<version>-x86_64.AppImage` | DMG or Homebrew |
| Concierge | Nix package, Home Manager module, or AppImage | DMG or Homebrew |

The Nix packages are for Linux. Use `github:ensemblr-hq/ensemblr/release#ensemblr` for Ensemblr or `github:ensemblr-hq/ensemblr/release#concierge` for Concierge. The same package names are available on `master` at `github:ensemblr-hq/ensemblr`. If you used the default package or Home Manager module with Ensemblr 0.2, switch to `#ensemblr` or `homeManagerModules.ensemblr`. The defaults in this flake select Concierge.

On a Mac, install either app from the Homebrew tap:

```sh
brew install --cask ensemblr-hq/tap/ensemblr
brew install --cask ensemblr-hq/tap/concierge
```

The install steps for each app and platform:

- Ensemblr: [Install](docs/guide/ensemblr/README.md#install) in the Ensemblr guide, and [Installing on Linux](docs/linux-install.md#ensemblrs-appimage) for the AppImage and for servers.
- Concierge: [Installing on Linux](docs/linux-install.md) and [Installing Concierge on macOS](docs/macos-install.md).

Either app needs at least one of Claude Code, Codex or Pi installed and signed in. Ensemblr also needs git, and `gh` for GitHub or `glab` for GitLab, signed in, to clone from a forge and open pull or merge requests. On first launch each app checks for the tools it needs and helps you set up a Harness. Depending on the app, the platform and the Harness, it runs the Harness's own installer, starts its sign-in, or links its setup guide.

## Build from source

Everything builds inside the Nix dev shell, which pins the Rust toolchain and every native library. On macOS the shell needs Apple silicon and uses Xcode's linker and SDK, so install Xcode 26 or later first.

```sh
git clone https://github.com/ensemblr-hq/ensemblr.git
cd ensemblr
nix develop          # or `direnv allow` once
just setup           # fetches crates and prepares the checkout
```

Then, inside the shell:

| Command | What it does |
| --- | --- |
| `cargo build -p ensemblr-daemon --bins` | Builds Ensemblr's daemon. The app and the CLI start the daemon they find beside themselves when none is running. |
| `just ensemblr-app` | Builds and opens Ensemblr with checkout-specific scratch directories and the `ensemblr-local` keyring service. |
| `just ensemblr project list` | Runs the `ensemblr` CLI. |
| `just daemon-start` | Builds Concierge's daemon and starts it as a user service: a systemd unit on Linux, a launchd agent on macOS. `just daemon-stop` stops it. |
| `just app` | Builds and opens Concierge. |
| `just concierge chat "hello"` | Runs the `concierge` CLI against Concierge's running daemon. |
| `just check` | Runs every gate: formatting, the flake's evaluation, the workflow lint, the crate boundaries, the packaging and release script tests, Clippy, rust-doctor, cargo-deny and the tests. |
| `just` | Lists every recipe available on this platform. |

## Repository layout

| Path | Holds |
| --- | --- |
| `apps/ensemblr/` | Ensemblr's own crates: its domain model, daemon, protocol, client, CLI and GPUI app, plus its terminals, policy gate, control layer, Fleet, Linear, Kaneo and Infisical clients. |
| `apps/concierge/` | Concierge's own crates: its domain model, daemon, store, protocol, client, CLI and GPUI app, plus Computer use, Published copies and the macOS Share extension. |
| `crates/` | What both apps share: the Harness drivers for Claude Code, Codex and Pi, the sandbox, the event log, the UI's look and dictation. Concierge's Sync server, its wire types and its encryption live here too, though only Concierge uses them. |
| `docs/guide/` | The user guides for both apps. |
| `docs/adr/` | Architecture decision records for both apps, numbered in one sequence. |
| `docs/plan/` | The implementation plans, one file per phase: Concierge's at the top, Ensemblr's in `docs/plan/ensemblr/`. |
| `nix/`, `packaging/` | The dev shell, the Nix packages and modules, and the AppImage, macOS bundle and server image builds. |
| `integrations/` | KDE's Share menu plugin and the browser extension for Concierge. |

## Documentation

- User guides: [Ensemblr](docs/guide/ensemblr/README.md) and [Concierge](docs/guide/concierge/README.md).
- Ensemblr's [control tools reference](apps/ensemblr/docs/control-tools.md): every tool an agent can call to drive the app.
- The glossaries, which define each term the apps and their docs use: [Concierge and shared terms](GLOSSARY.md), [Ensemblr](apps/ensemblr/GLOSSARY.md).
- [`AGENTS.md`](AGENTS.md): the rules for working in this repository, for people and coding agents alike.

## Contributing

Read [`AGENTS.md`](AGENTS.md) before you change anything. In short:

- Behaviour lives in each app's daemon; the windows only present what it reports.
- A new decision, or a change to an old one, gets the next ADR number in `docs/adr/`.
- `just check` must pass before work is done. CI compiles nothing: it runs `just ci`, and `just signoff` posts the result of `just check` on a clean, pushed commit to GitHub.
- Commits follow Conventional Commits (`feat:`, `fix:`, `docs:` and so on).
- Ensemblr is a clean-room build. Don't copy code from the Electron-based Ensemblr 0.2, and don't bring GPL code into Ensemblr or the shared crates.

## License

Both apps and every crate in this repository are licensed under the [Apache License, Version 2.0](LICENSE-APACHE).

Ensemblr is a registered EU trade mark (No. 019409841) of Philipp Soldunov. The license gives no permission to use the name, except for reasonable and customary use in describing where the software comes from (section 6).
