# Phase 22: Install, Sign-in and one Harness is enough

- Linear: [TSC-410](https://linear.app/theswisscheese/issue/TSC-410)
- Milestone: M4 macOS app
- Depends on: [phase 15](phase-15-macos-ui.md), and part B of Ensemblr's
  [phase 20](ensemblr/phase-20-install-and-sign-in.md), which holds the
  shared code. The two phases are one piece of work.
- Takes over the install part of
  [TSC-282](https://linear.app/theswisscheese/issue/TSC-282), with two of
  its choices changed: the vendor's script comes first and Homebrew second,
  and the output sits behind "Show details". Updating an outdated `claude`
  stays in TSC-282.
- ADRs: 0199, 0200, with 0001, 0025, 0050, 0063, 0087, 0089
- Crates: `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`,
  `concierge-core`, `concierge-protocol`, `concierge-client`,
  `concierge-daemon`, `concierge-app`, `concierge-cli`

## Goal

A Machine with any one Harness ready runs Concierge. On a Mac the Setup
screen installs Claude Code or Codex at a click, and on Linux and macOS it
signs in to either.

## Work

- **First checks, before code depends on them.**
  - A Codex Task below Full access on a Machine without `claude`, in one live
    run. The sandbox's list of the user's programs comes from Claude Code's
    location today (`task/sandbox.rs`).
  - Whether Computer use reaches a Codex Task (`connectors/plan.rs`).
- **A. One Harness is enough** (ADR 0200).
  - **One answer for setup.** The check the Setup screen reads covers Claude
    Code, Codex and Pi. Codex's part carries what Claude Code's has: the
    sign-in the daemon started and the restart (`concierge-protocol`'s
    `claude.rs` and `diagnostics.rs`).
  - **The daemon.** It looks again for a missing Harness whatever Claude
    Code's state is, and restarts once it finds one, as ADR 0050 and
    ADR 0025 say (`claude_setup.rs`, `diagnostics.rs`).
  - **The default Harness.** A Task that names none starts on the default
    from Settings when it is ready, else on the first ready one. The app does
    this already; the daemon doesn't for the CLI and the Ensemblr Bridge
    (`remembered.rs`).
  - **Automations.** A Run starts on the same choice. `Task::new` no longer
    fixes Claude Code, and an Automation's definition gains no Harness.
  - **The login shell's `PATH`** comes from whichever Harness was found: for
    the sandbox's programs, Hosted programs and the search for `bwrap`.
  - **The gate.** The Setup screen shows when every Harness is known to be
    missing or signed out. A check that couldn't run stays a notice
    (`concierge-app`'s `model/setup.rs`, `state/app/setup.rs`, the
    `SETTING_UP` copy, `model/status.rs`).
  - **What only Claude Code can do** shows disabled with the reason on a
    Machine without it: the Browser control Grant and Claude Code's own MCP
    servers as Connectors. The warm spare stays off.
- **B. Install and Sign-in** (ADR 0199).
  - **Setup screen.** Claude Code and Codex side by side, each with Install
    on macOS and Sign in on both platforms, and a line that points to Pi's
    documentation. Claude Code's Sign in keeps its Anthropic Console choice.
  - **A row.** The line under the button names what runs and where it comes
    from. Homebrew, when found, is a second choice on Install. "Show details"
    opens the output, a failure shows the last lines with the command to
    copy, and Stop ends it.
  - **Settings → Diagnostics** offers the same for each Harness.
  - **The daemon** runs the Install, and `~/.local/bin` is added last to the
    `PATH` of what it starts. It takes in a new program as it does now: it
    looks again and restarts when idle.
  - Linux keeps its link to each setup guide for installs.

## Not in this phase

- git and `gh`: Concierge uses neither.
- Installs on Linux, and anything for Pi beyond its documentation.
- Sign out, an Update button, and another Machine's programs.
- A Harness saved on each Automation.

## Done when

- **Codex alone.** With a fake `codex` ready and no `claude`, the Setup
  screen doesn't show. A new Task from the app, from the CLI and from the
  Ensemblr Bridge starts on Codex, and so does an Automation Run.
- **Pi alone** opens the Main window too.
- **No Harness.** The Setup screen shows both cards. A check that couldn't
  run gives a notice and doesn't bring the screen up.
- **Install and Sign-in.** With fake programs on a temp home: each Install
  runs the expected command, each Sign-in ends in success, failure, the time
  limit or Stop as it should, and no path calls `sudo`.
- **Claude Code only features** show disabled with the reason on a
  Codex-only Machine.
- **Nothing lost.** A Machine with Claude Code behaves as before. The tests,
  snapshots and strings that said Claude Code is required are updated:
  `concierge-app`'s `model/setup.rs`, `state/app/setup/tests.rs`,
  `ui/snapshots/setup.rs` and `model/status.rs`, and `concierge-client`'s
  `report.rs`.
- **On a real Mac.** One pass by hand on a fresh macOS user account: Install
  and Sign in for Claude Code and for Codex work by clicks.
- **Shared gates.** `nix develop -c just check` is green for both apps,
  `just mac-check` passes, and `just ui-snapshots` covers the Setup screen's
  new scenes.
- **Isolation.** No test runs a real installer or signs in to a real
  account.
- **Linear issue.** TSC-410 is In Review, never Done, with a comment listing what's
  done and the assumptions made.
