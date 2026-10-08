# Installing Concierge on Linux

Concierge on Linux is a daemon that runs in the background as a systemd user unit, the app `concierge-linux` that owns the tray icon, the Main window and the Quick panel, and the terminal client `concierge`. The daemon starts Claude Code for every Task, so `claude` has to be installed and logged in (`claude /login`) on your login shell's `PATH`.

There are two ways to install it: the Nix flake, with or without home-manager, and the AppImage for everyone else.

## Nix flake

The flake builds Concierge from source at the revision you point it at. It has no release channel: following `master` gets you whatever `master` is, and `nix flake update concierge` moves you forward. The first build compiles the whole workspace and takes a while; later builds only rebuild when the source changed.

The repository is private. Nix fetches `github:psoldunov/concierge` with the GitHub token in its `access-tokens` setting (`access-tokens = github.com=<token>` in `nix.conf`).

The flake has these packages for `x86_64-linux` and `aarch64-linux`:

| Package | What it holds |
| --- | --- |
| `concierge` (also `default`) | Every program below, the daemon's systemd user unit, the desktop entry and the icon. |
| `concierge-daemon` | `concierge-daemon`, `concierge-sandbox-init` and `lib/systemd/user/concierge-daemon.service`. |
| `concierge-linux` | The app, its desktop entry and its icon. |
| `concierge-cli` | `concierge`. |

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
    concierge.url = "github:psoldunov/concierge";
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

With `enable = true`, the module installs the package, starts the daemon at login as `concierge-daemon.service`, and starts the app with the graphical session as `concierge-ui.service` (`concierge-linux --hidden`, which opens no window until you ask for one). Its options:

| Option | Default | What it does |
| --- | --- | --- |
| `programs.concierge.package` | this flake's `concierge` | The package to install and run. |
| `programs.concierge.logLevel` | `"info"` | What the daemon logs to the journal, as `CONCIERGE_LOG`: `debug`, or `info,concierge_daemon=debug` for the daemon alone. |
| `programs.concierge.daemon.shell` | `null` | The login shell the daemon reads `PATH` from to find `claude`. When unset, the daemon uses the `SHELL` systemd gives it, which is the shell from your user account. |
| `programs.concierge.daemon.extraPath` | `[ ]` | Packages added to the end of the daemon's `PATH`, for tools your login shell doesn't put on it. |
| `programs.concierge.daemon.environment` | `{ }` | More environment variables for the daemon, such as `CONCIERGE_WEBHOOK_PORT`. systemd expands `%` specifiers in them, so write a literal `%` as `%%`. |
| `programs.concierge.ui.autostart` | `true` | Whether to start the app with the graphical session. |

`home-manager switch` doesn't restart a daemon that is already running, because that would stop every running Task. The new daemon takes over at your next login, or when you run `systemctl --user restart concierge-daemon`. The app restarts with the switch.

Follow the daemon with `journalctl --user -u concierge-daemon -f`.

### Without home-manager

Install the package into your profile and enable the unit it ships:

```sh
nix profile install github:psoldunov/concierge
systemctl --user enable --now ~/.nix-profile/lib/systemd/user/concierge-daemon.service
```

Then start `concierge-linux --hidden` with your session, the way your desktop runs programs at login. The desktop entry is in `~/.nix-profile/share/applications`.

### Sway, Hyprland and other compositors

`concierge-ui.service` starts with `graphical-session.target`. KDE Plasma and GNOME start that target. Sway and Hyprland start it only with their systemd integration: home-manager's `wayland.windowManager.sway.systemd.enable` or `wayland.windowManager.hyprland.systemd.enable`, or UWSM. Without it, start the app from the compositor's config, for example `exec systemctl --user start concierge-ui` in Sway or `exec-once = systemctl --user start concierge-ui` in Hyprland.

[Opening the Quick panel on Linux](linux-quick-panel.md) explains how to bind the Quick panel to a key where the desktop has no GlobalShortcuts portal.

### Nix on a distribution other than NixOS

The daemon and `concierge` run as they are. The app draws with Vulkan, and a Nix-built program can't load the GPU driver your distribution installed. Start it through [nixGL](https://github.com/nix-community/nixGL), or use the AppImage, which uses the host's Vulkan loader and drivers.

## AppImage

The AppImage isn't released yet. It will come with phase 11's release workflow, and this section will say how to install it.
