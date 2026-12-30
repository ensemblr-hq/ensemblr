# Installing on Linux

This page starts with the [install script](#install-script) for both apps. It then covers Concierge, [Ensemblr's AppImage](#ensemblrs-appimage) and [Ensemblr on a server](#ensemblr-on-a-server-with-no-display). For Ensemblr's Nix package on a desktop, see the [Ensemblr guide](guide/ensemblr/README.md#linux).

## Install script

The script installs either app for your user on an x86_64 distribution with glibc 2.39 or later. It needs `curl` and no root:

```sh
curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh
```

Arguments go after `sh -s --`, as in `curl … | sh -s -- --headless`:

| Arguments | What they do |
| --- | --- |
| none | Install Ensemblr: the app, its menu entry and the `ensemblr` command. |
| `--headless` | Install Ensemblr's daemon and the `ensemblr` command, without the app, for [a server](#ensemblr-on-a-server-with-no-display). |
| `concierge` | Install Concierge: the app, its daemon and the `concierge` command. |
| `--uninstall` | Remove Ensemblr, or Concierge with `concierge --uninstall`. Quit the app first. This stops the daemon and its agents. Your data and settings stay, and so does lingering, which other services of yours may use. |

It takes the last release, checks the download against the release's `SHA256SUMS` and puts it in `~/.local/lib/ensemblr` or `~/.local/lib/concierge`, with the command in `~/.local/bin`. It never replaces a command, menu entry or service that Nix or you put there.

- **The apps** are the AppImages, so they need [what the distribution has to provide](#what-the-distribution-has-to-provide), FUSE included. They update themselves.
- **`--headless`** needs no FUSE and no graphics libraries. It doesn't update itself, so run the script again for a new version. A daemon that is running keeps its version until you run `ensemblr daemon stop && ensemblr daemon start`, which stops its agents.

## Concierge

Concierge on Linux is a daemon that runs in the background as a systemd user unit, the app `concierge-app` that owns the tray icon, the Main window and the Quick panel, and the terminal client `concierge`. The daemon starts the Task's Harness, Claude Code, Codex or Pi, so at least one of them has to be installed and signed in, on your login shell's `PATH`.

There are two ways to install it: the Nix flake, with or without home-manager, and the AppImage for everyone else, which the script above sets up.

However it is installed, the app starts the daemon with `systemctl --user start concierge-daemon` when it finds it isn't running, and tries again every 15 seconds until the daemon answers. A daemon you stop while the app runs comes back within seconds, so quit the app first if you want it to stay stopped.

## Nix flake

The flake builds Concierge from source at the revision you point it at. It has two channels, which are branches of the repository:

| Input | Follows |
| --- | --- |
| `github:ensemblr-hq/ensemblr/release` | The last release. Each published release moves the `release` branch to its tag. |
| `github:ensemblr-hq/ensemblr` | `master`, whatever is merged. |

`nix flake update concierge` moves either one forward. The first build compiles the whole workspace and takes a while; later builds only rebuild when the source changed.

Both GitHub inputs above work without credentials. You can also use a local checkout or fetch over SSH:

| Input | When to use it |
| --- | --- |
| `git+file:///path/to/concierge` | A checkout on this machine. `nix flake update concierge` picks up new commits. |
| `git+ssh://git@github.com/ensemblr-hq/ensemblr?ref=release` | Fetches the latest release branch over SSH with your GitHub key. |

To select Concierge explicitly on the release channel, use `github:ensemblr-hq/ensemblr/release#concierge`. For Ensemblr, use `github:ensemblr-hq/ensemblr/release#ensemblr` or import `homeManagerModules.ensemblr`. The examples below follow `master`. Add `/release` after the repository name to follow the last release.

The flake has these Concierge packages for `x86_64-linux` and `aarch64-linux`. It also has `ensemblr`, `ensemblr-headless`, `ensemblr-daemon`, `ensemblr-cli`, `ensemblr-app` and `concierge-server`.

| Package | What it holds |
| --- | --- |
| `concierge` (also `default`) | Every program below, the daemon's systemd user unit, the three desktop entries (the app, the daemon and "Send to Concierge") and the icon. |
| `concierge-daemon` | `concierge-daemon`, the helpers it starts (`concierge-sandbox-init` and `concierge-computer-use-mcp`), `lib/systemd/user/concierge-daemon.service` and the daemon's hidden desktop entry, which the GlobalShortcuts portal reads for Computer use's kill switch. |
| `concierge-app` | The app, its desktop entries and its icon, and the Dolphin, Nemo, Thunar and Nautilus menus that send files to it. |
| `concierge-cli` | `concierge`, and the native messaging host the browser extension starts. |
| `concierge-purpose` | "Send to Concierge" in KDE's Share menu: a Qt plugin, built on its own against the flake's KDE Frameworks. |
| `concierge-browser` | The "Send to Concierge" browser extension for Firefox and Chromium. |

The smaller packages are links into the one build, so installing two of them doesn't build twice.

The package brings its own bubblewrap for Tasks below Full access, and puts it last on the daemon's `PATH`. A `bwrap` from your distribution, found first on the login shell's `PATH`, takes precedence.

### With home-manager

Add the flake as an input and import its module:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    home-manager.url = "github:nix-community/home-manager";
    home-manager.inputs.nixpkgs.follows = "nixpkgs";
    concierge.url = "github:ensemblr-hq/ensemblr";
    concierge.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { nixpkgs, home-manager, concierge, ... }: {
    homeConfigurations.me = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      modules = [
        concierge.homeManagerModules.default
        { programs.concierge.enable = true; }
      ];
    };
  };
}
```

`concierge.homeModules.default` is the same module under home-manager's newer name. If the flake's `nixpkgs` doesn't follow yours, the build uses the nixpkgs pinned in Concierge's `flake.lock`.

With `enable = true`, the module installs the package, starts the daemon at login as `concierge-daemon.service`, and starts the app with the graphical session as `concierge-ui.service` (`concierge-app --hidden`, which opens no window until you ask for one). Its options:

| Option | Default | What it does |
| --- | --- | --- |
| `programs.concierge.package` | this flake's `concierge` | The package to install and run. |
| `programs.concierge.logLevel` | `"info"` | What the daemon logs to the journal, as `CONCIERGE_LOG`: `debug`, or `info,concierge_daemon=debug` for the daemon alone. |
| `programs.concierge.daemon.shell` | `null` | The login shell the daemon reads `PATH` from to find the Harnesses. When unset, the daemon uses the `SHELL` systemd gives it, which is the shell from your user account. |
| `programs.concierge.daemon.extraPath` | `[ ]` | Packages added to the end of the daemon's `PATH`, for tools your login shell doesn't put on it. |
| `programs.concierge.daemon.environment` | `{ }` | More environment variables for the daemon, such as `CONCIERGE_WEBHOOK_PORT`. systemd expands `%` specifiers in them, so write a literal `%` as `%%`. |
| `programs.concierge.ui.autostart` | `true` | Whether to start the app with the graphical session. Settings › General in the app shows this, but only this option changes it. |
| `programs.concierge.share.nautilus` | `true` | Whether to put "Send to Concierge" in Nautilus's Scripts menu. |
| `programs.concierge.share.browsers` | all four | The browsers among `firefox`, `chromium`, `google-chrome` and `brave` that get the browser extension's native messaging host. The extension is linked to `~/.local/share/concierge/browser`. |
| `programs.concierge.share.kde.enable` | `false` | Whether to install `concierge-purpose`, for "Send to Concierge" in KDE's Share menu. The flake's `nixpkgs` should follow yours. |

[Sending files, links and text to Concierge on Linux](linux-share.md) explains each way in.

`home-manager switch` doesn't restart a daemon that is already running, because that would stop every running Task. The new daemon takes over at your next login, or when you run `systemctl --user restart concierge-daemon`. The app isn't restarted either, so a switch doesn't close an open window; the new app starts at your next login, or when you quit it and run `systemctl --user start concierge-ui`.

Follow the daemon with `journalctl --user -u concierge-daemon -f`.

### Without home-manager

Install the package into your profile and enable the unit it ships:

```sh
nix profile install github:ensemblr-hq/ensemblr
systemctl --user enable --now ~/.nix-profile/lib/systemd/user/concierge-daemon.service
```

Then start `concierge-app --hidden` with your session, the way your desktop runs programs at login. The desktop entry is in `~/.nix-profile/share/applications`. The Open at login switch in Settings › General works only for the AppImage, so it is greyed out here.

### Sway, Hyprland and other compositors

`concierge-ui.service` starts with `graphical-session.target`. KDE Plasma and GNOME start that target. Plain Sway and Hyprland don't: a session started without UWSM never reaches `graphical-session.target`, so the app doesn't start at login. Either turn on the compositor's systemd integration (home-manager's `wayland.windowManager.sway.systemd.enable` or `wayland.windowManager.hyprland.systemd.enable`) or start the session with UWSM, or start the app from the compositor's config: `exec systemctl --user start concierge-ui` in Sway, `exec-once = systemctl --user start concierge-ui` in Hyprland.

[Opening the Quick panel on Linux](linux-quick-panel.md) explains how to bind the Quick panel to a key where the desktop has no GlobalShortcuts portal.

### Nix on a distribution other than NixOS

The daemon and `concierge` run as they are. The app draws with Vulkan, and a Nix-built program can't load the GPU driver your distribution installed. Start it through [nixGL](https://github.com/nix-community/nixGL), or use the AppImage, which uses the host's Vulkan loader and drivers.

## AppImage

The AppImage needs an x86_64 distribution with glibc 2.39 or later, such as Ubuntu 24.04, Debian 13 or Fedora 40. It holds the app, the daemon, the terminal client and the helpers the daemon starts. It leaves the Vulkan loader and the GPU drivers to the distribution. Check [what the distribution has to provide](#what-the-distribution-has-to-provide) first: without FUSE, a plain start fails.

### Install

1. Download `EnsemblrConcierge-<version>-x86_64.AppImage` and `SHA256SUMS` from the repository's GitHub Releases, and check the download with `sha256sum --check --ignore-missing SHA256SUMS`.
2. Move it where it will stay, for example `~/Applications`, and make it executable with `chmod +x`. The installation points at this path, so moving the file later breaks the daemon until you start the new path once.
3. Start it. The first start installs:
   - the daemon's systemd user unit, `~/.config/systemd/user/concierge-daemon.service`, then enables and starts it;
   - a login autostart entry, `~/.config/autostart/dev.ensemblr.concierge.desktop`, which starts the app with its window hidden;
   - desktop entries in `~/.local/share/applications` and the icon in `~/.local/share/icons`. One of them, "Send to Concierge", puts Concierge in Open with; the file managers' menus, KDE's Share menu and the browser extension come only with the Nix package.

`XDG_CONFIG_HOME` and `XDG_DATA_HOME` move those directories when they are set.

Every start checks those files and rewrites them when the AppImage has moved or is a different version. It doesn't restart a daemon that is already running, because that would stop its Tasks; the new daemon takes over at your next login, or when you run `systemctl --user restart concierge-daemon`. If something else already installed Concierge's unit or desktop entries, such as home-manager or `just daemon-start`, the AppImage leaves them alone. An older AppImage also leaves a newer one's installation alone while the newer file is still there; `--install` replaces it.

The AppImage updates itself. When a version is ready, choose **Restart to update** in the notice or in Settings › General. The update replaces the file in place, so its name keeps the old version number. To stop checks and downloads, turn off **Automatic updates** there.

To keep the app from opening at login, turn off Open at login in Settings › General. That removes the autostart entry, and later starts don't put it back until you turn the switch on again. Removing the entry in your desktop's autostart settings works the same way, and so does an entry your desktop turned off with `Hidden=true` or `X-GNOME-Autostart-enabled=false`. The daemon still starts at login either way, so Automations keep running.

To install from a terminal without the script, or to replace an installation made another way, run `./EnsemblrConcierge-<version>-x86_64.AppImage --install`. It keeps the app's autostart entry off if you turned it off. To undo the installation, run the AppImage with `--uninstall`. That stops and disables the daemon and removes only the files the AppImage wrote. Your Tasks and settings stay in `~/.local/share/concierge` and `~/.config/concierge`.

The AppImage also runs the daemon and the terminal client: `EnsemblrConcierge-<version>-x86_64.AppImage daemon` is what the unit starts, and `EnsemblrConcierge-<version>-x86_64.AppImage cli chat "hello"` is `concierge chat "hello"`.

### What the distribution has to provide

- **FUSE.** Install FUSE first. The AppImage mounts itself with `fusermount3` from the `fuse3` package, which Ubuntu 24.04 and Fedora install by default. If FUSE is unavailable, start either app and its CLI with `APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1`. The runtime unpacks into a shared directory with a predictable name in `/tmp`. On a computer shared with other people, set `TMPDIR` to a private directory you own. `NO_CLEANUP=1` keeps an app or CLI exit from deleting files the other still needs. Unpacked copies show a download link when an update is available. Concierge's login entry and daemon unit preserve extract mode when installed from an unpacked copy. The unit uses `KillMode=control-group` so systemd can stop the runtime, the daemon, and their children.
- **Vulkan.** The app draws with Vulkan, so it needs the distribution's Vulkan loader (`libvulkan1` on Ubuntu, `vulkan-loader` on Fedora) and a Vulkan driver for the GPU.
- **The X11 and Wayland client libraries and fonts**: `libxcb`, `libX11`, `libwayland-client`, fontconfig and freetype, which graphical desktops install. The AppImage doesn't bundle them.
- **PipeWire.** Computer use takes screenshots through PipeWire and uses the distribution's `libpipewire-0.3`, which the AppImage doesn't bundle. Every desktop with the ScreenCast portal has it; on a machine without it, install `libpipewire-0.3-0t64` (Ubuntu) or `pipewire-libs` (Fedora).
- **bubblewrap**, for Tasks below Full access: `bwrap` on the login shell's `PATH` or in `/usr/bin` (`bubblewrap` on Ubuntu and Fedora). Ubuntu 24.04 also needs unprivileged user namespaces allowed for it; see ADR 0016.
- **A Harness.** Claude Code, Codex or Pi on your login shell's `PATH`, signed in. For Claude Code, run `claude /login`.

Follow the daemon with `journalctl --user -u concierge-daemon -f`.

## Ensemblr's AppImage

The [install script](#install-script) sets this up for you. To do it by hand, download `Ensemblr-<version>-x86_64.AppImage` from GitHub Releases. It holds the app, the daemon and the `ensemblr` client, and needs an x86_64 distribution with glibc 2.39 or later. If your system uses an older glibc, upgrade your distribution.

Check the download against `SHA256SUMS`, make it executable and start it. There is no install step, and nothing is written to `~/.config/systemd`. The app starts the daemon when none answers, through the AppImage file itself (`Ensemblr-<version>-x86_64.AppImage daemon`), so the daemon has a mount of its own and keeps running after the app quits. The Open at login switch in Settings writes an autostart entry that starts the AppImage file with `--hidden`, not a path inside its mount. `Ensemblr-<version>-x86_64.AppImage cli --version` is `ensemblr --version`.

Ensemblr keeps its database in `$XDG_DATA_HOME/dev.ensemblr.app` (default `~/.local/share/dev.ensemblr.app`). The 0.2 AppImage uninstaller removes its own `ensemblr` folder beside it.

Read the daemon's log with `Ensemblr-<version>-x86_64.AppImage cli daemon logs`. To remove Ensemblr, turn off Open at login, quit the app, run the AppImage with `cli daemon stop` and delete the file. Its data stays in the folder above, its settings in `~/.config/ensemblr` and your repositories in `~/Ensemblr`.

Ensemblr needs the same host libraries and FUSE as Concierge. Install whichever agent CLIs you use. If FUSE is unavailable, use the fallback above. For both apps, a login entry written by an unpacked app sets the two extract variables. So do Concierge's other desktop entries and its daemon unit. Ensemblr unpacks each daemon into a private cache folder. The AppImage runtime removes its unpacked files on a normal exit. Once a later daemon starts serving, it clears leftover extraction folders more than an hour old and keeps its own.

The release AppImage updates itself where supported. To build it from source on x86-64 Linux with Docker, run `just ensemblr-appimage-docker`. For developers, `just ensemblr-appimage-smoke` starts a renamed copy in a clean `ubuntu:24.04` container under a virtual display, mounted (FUSE, when the host supports it), unpacked with `APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1` and unpacked with `--appimage-extract-and-run`. The app has to stay up for 20 seconds and start one daemon that keeps the AppImage path and mount location without passing on the runtime's launch flags. When the app is killed, that daemon has to keep its PID, run from files that still exist, and answer a connect-only `cli --socket` call on the same socket.

## Ensemblr on a server with no display

Ensemblr's app can use an Environment on another Machine over SSH. That Machine needs only the daemon and the CLI.

### With the install script

```sh
curl -fsSL https://raw.githubusercontent.com/ensemblr-hq/ensemblr/master/install.sh | sh -s -- --headless
```

This installs a systemd user service for the daemon, starts it and turns on lingering, so it keeps running after you log out. If the script can't turn lingering on without a password, it prints the command. Without systemd, the daemon starts when the app or the CLI first needs it.

### With Nix

The flake has a package without the app and its graphics libraries, `ensemblr-headless`. With home-manager, set the module's `headless` option:

```nix
programs.ensemblr = {
  enable = true;
  headless = true;
};
```

The package becomes `ensemblr-headless`, the module starts no `ensemblr-ui` service, and `ui.autostart` defaults to off. Turning it on with `headless` set fails the evaluation.

Without home-manager, install the same two programs into your profile and enable the unit the package ships:

```sh
nix profile install github:ensemblr-hq/ensemblr#ensemblr-headless
systemctl --user enable --now ~/.nix-profile/lib/systemd/user/ensemblr-daemon.service
```

### Keep the daemon running after you log out

The daemon runs as a systemd user service, which stops when your last login ends. Unless the install script did it for you, turn on lingering once:

```sh
loginctl enable-linger "$USER"
```

On NixOS, set `users.users.<name>.linger = true` instead.

`ensemblr daemon pipe`, the command the app runs over SSH, starts that user service when it is installed, so the daemon outlives the SSH session.

### Secrets without a keyring

A server usually has no Secret Service. Until you accept a weaker store, the daemon refuses to keep a secret. Run this once on the server:

```sh
ensemblr secrets use-file-store
```

It keeps secrets in a file in the daemon's data folder, readable only by your user and not encrypted by a login. Pass `--yes` to skip the question in a script.

### Check from the app's side

The app logs in with the `ssh` on its own Machine and your `~/.ssh/config`, then runs `ensemblr daemon pipe` as your login shell sees it. If `ensemblr` isn't on that shell's `PATH`, the app says so. Set the remote command for the Environment to a full path in that case.

If the daemon doesn't answer, `ensemblr --socket <path> daemon logs` prints its last log lines through a socket you forwarded yourself.
