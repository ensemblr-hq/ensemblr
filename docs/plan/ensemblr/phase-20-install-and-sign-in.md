# Phase 20: Install and Sign-in from the Setup wizard

- Linear: [TSC-409](https://linear.app/theswisscheese/issue/TSC-409)
- Milestone: M5 Integrations and settings
- Depends on: [phase 15](phase-15-settings-and-onboarding.md), whose Setup checks and Setup wizard it extends, [phase 18](phase-18-macos.md) and [phase 19](phase-19-environments-and-the-fleet.md)
- Goes with: Concierge's [phase 22](../phase-22-install-sign-in-and-one-harness.md), in the same piece of work. It uses part B's shared code.
- ADRs: 0199, with 0001, 0050, 0105, 0110, 0116
- Crates:
  - Shared: `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`
  - Ensemblr: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-app`, `ensemblr-cli`

## Goal

Someone who has never opened a terminal gets from first launch on a Mac to a running agent by clicking. The Setup wizard installs a Harness, git and `gh`, and signs in to the Harness and to GitHub. Settings offers the same afterwards. Linux gets the Sign-ins and keeps its install links.

## Work

The parts run in this order, and each ends with `just check` green for both apps.

- **First checks, before code depends on them.**
  - Whether `claude install`, which Anthropic's script runs at its end, writes to shell startup files.
  - The exact lines the current `gh` prints for `gh auth login --web` without a terminal, to pin in the fake `gh`.
- **A. The rule and the model** (ADR 0199).
  - `ensemblr-core`'s `setup` module: `Fix` gains Install and Sign-in, and its doc comment drops "the app never runs a fix itself". The other Fixes stay as they are.
  - The setup report carries what an Install or a Sign-in is doing: running, waiting for the browser, the code to show, or failed with the last lines printed.
- **B. The shared runner, and the Harnesses' Installs and Sign-ins** (shared crates).
  - What `ensemblr-claude`'s `sign_in.rs` does around a child process moves to `ensemblr-harness`, so both drivers use it: wait with a limit, keep the last lines, stop on drop. Concierge's Claude Code sign-in behaves as before.
  - `ensemblr-claude`: Install on macOS, by Anthropic's script or the `claude-code` cask.
  - `ensemblr-codex`: Install on macOS, by OpenAI's script with `CODEX_NON_INTERACTIVE=1` or the `codex` cask, and Sign-in with `codex login`.
  - Homebrew is found at `/opt/homebrew/bin/brew` or `/usr/local/bin/brew`, without a login shell.
- **C. The daemon.**
  - Requests to start and to stop an Install or a Sign-in. One runs at a time for a program. When one ends, its check runs again and the Harness is probed again.
  - A Sign-in gives up after 15 minutes, as Concierge's does.
  - git: Install runs `xcode-select --install`. The git check is asked again every few seconds while the wizard's GitHub step or Settings → Diagnostics shows.
  - `gh` Install: `brew install gh` when Homebrew is found. Otherwise the latest release's `gh_<version>_macOS_<arch>.zip`, checked against the release's checksums file and against GitHub's Developer ID signature (team `VEKTX9H2N7`), then unpacked to `~/.local/bin/gh`.
  - `gh` Sign-in: `gh auth login --hostname github.com --git-protocol https --web`. The daemon reads the one-time code and the address from what `gh` prints and keeps them in the report until `gh` is signed in.
  - After `gh` signs in: `gh auth setup-git`. Then git's global `user.name` and `user.email`, only when both are unset: the account's name, or its login when it has none, and GitHub's noreply address.
  - `~/.local/bin` is added last to the `PATH` of everything the daemon starts: its own `gh` and git calls, Sessions, terminals and scripts.
  - Linux: the install Fixes stay a command to copy and a page to open. The Sign-ins work as on macOS.
- **D. The app.**
  - **Setup wizard.** The Harness step's cards get Install and Sign in; Claude Code's Sign in offers an Anthropic Console account as a second choice. The GitHub step has three rows, git first, then `gh`, then signed in to GitHub, and its gate asks for all three.
  - **A row.** The line under the button names what runs and where it comes from. Homebrew, when found, is a second choice on Install. "Show details" opens the output. A failure shows the last lines with the command to copy. Stop ends it.
  - **`gh`'s code** shows with a Copy button until `gh` is signed in.
  - **Settings.** Diagnostics draws the same rows. Harnesses gets Install and Sign in on each tab, the account it is signed in as, and "Sign in again".
  - The account's email stays out of the diagnostics bundle, as in Concierge (ADR 0050).
  - Install and Sign-in show only for the Environment on the app's own Machine. Any other Environment keeps the Fixes the user takes.
  - `ensemblr setup` in the CLI prints an Install or a Sign-in as the command to run. It runs neither.
  - New actions go into the command table.

## Not in this phase

- Installs on Linux, and anything for Pi beyond its links.
- Install and Sign-in on another Machine's Environment.
- Sign out, and an Update button. A `gh` installed from the archive doesn't update itself, which is a follow-up.
- Codex's device-code sign-in, and Claude Code's paste-a-code way, which stays the terminal's (ADR 0050).
- Installing Homebrew, and anything else that needs an administrator password.
- Renaming the `onboarding` modules.

## Done when

- **Installs.** With fake installers on a temp home, each program's Install runs the expected command and its check then passes. A failure shows the last lines, and Stop kills the child. No path calls `sudo`.
- **`gh` from the archive.** Against a release served on loopback, a wrong checksum is refused, and so is a binary that isn't signed by GitHub.
- **Sign-ins.** With a fake `claude`, `codex` and `gh`: success, failure, the time limit and Stop each end as they should. `gh`'s code is in the report while it waits and gone once it is signed in.
- **git after `gh`.** `gh auth setup-git` ran. The name and email are set when both were unset, and a value the user had is never overwritten.
- **`PATH`.** A Session's shell and a terminal find a program in `~/.local/bin` when the login shell's `PATH` lacks it, and the user's own entries come first.
- **Wizard.** On a temp home with nothing installed, the Harness cards and the three GitHub rows go from Install to Sign in to ready by clicks alone.
- **Another Environment.** Its rows show only the Fixes the user takes.
- **On a real Mac.** One pass by hand on a fresh macOS user account: each Install and each Sign-in works by clicks, with real accounts. The `just ensemblr-test-live-*` recipes still pass.
- **Shared gates.**
  - `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
  - `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-20.md`.
- **UI checks.**
  - Every new view went through the `design-taste-frontend` skill, and its findings are fixed.
  - `just ui-snapshots` covers those views at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- **Isolation.** Tests run in temp dirs with fake programs. None runs a real installer, signs in to a real account, or touches the user's `~/.local/bin` or `~/.gitconfig`.
- **Linear issue.** TSC-409 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
