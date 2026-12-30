<h1 align="center">
  <a href="https://www.ensemblr.dev"><img src="packaging/linux/ensemblr-icons/512.png" alt="Ensemblr's app icon" width="128" height="128"></a><br>
  Ensemblr
</h1>

<p align="center">
  Desktop apps for running AI agents on your own machine, for macOS and Linux.
</p>

<p align="center">
  <a href="https://www.ensemblr.dev"><strong>Website</strong></a> ·
  <a href="#install"><strong>Install</strong></a> ·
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

Ensemblr and Concierge are two desktop apps that drive the agent programs you already use: Claude Code, Codex and Pi. Each program keeps its own sign-in, and the apps never read, store or proxy your credentials.

- **[Ensemblr](docs/guide/ensemblr/README.md)** runs coding agents side by side in Workspaces, each on its own git worktree and branch, and helps you review and ship what they write.
- **[Concierge](docs/guide/concierge/README.md)** gives agents work outside code repositories: documents, invoices, photo archives, recurring chores.

## Install

Both apps need at least one of Claude Code, Codex or Pi, and help you set one up when you first open them.

### macOS 14 or later

```sh
brew install --cask ensemblr-hq/tap/ensemblr
brew install --cask ensemblr-hq/tap/concierge
```

### Linux, x86-64

```sh
# Ensemblr
curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh

# Ensemblr on a server: the daemon and the CLI, without the app
curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh -s -- --headless

# Concierge
curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh -s -- concierge
```

The script needs no root. [Installing on Linux](docs/linux-install.md) lists what your distribution has to provide and how to update or uninstall.

### Nix, on Linux

```sh
nix profile install github:ensemblr-hq/ensemblr/release#ensemblr
nix profile install github:ensemblr-hq/ensemblr/release#ensemblr-headless
nix profile install github:ensemblr-hq/ensemblr/release#concierge
```

There are Home Manager modules for [Ensemblr](docs/guide/ensemblr/README.md#linux) and [Concierge](docs/linux-install.md#with-home-manager) too. To download a DMG or an AppImage yourself, see [the latest release](https://github.com/ensemblr-hq/ensemblr/releases/latest).

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md) covers building from source, the repository's layout and the rules for a change.

## License

Both apps and every crate in this repository are licensed under the [Apache License, Version 2.0](LICENSE-APACHE).

Ensemblr is a registered EU trade mark (No. 019409841) of Philipp Soldunov. The license gives no permission to use the name, except for reasonable and customary use in describing where the software comes from (section 6).
