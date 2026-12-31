# Implementation plan: Ensemblr

How the new Ensemblr gets built, phase by phase. All the work hangs off one issue, [TSC-312](https://linear.app/theswisscheese/issue/TSC-312), in the Linear project [Ensemblr Next](https://linear.app/theswisscheese/project/ensemblr-next-bd756e26264d). Each phase is a sub-issue of TSC-312 and one file in this directory, and the two hold the same content. When a phase's scope changes, update its file and its issue together.

Ensemblr is a clean-room build in Rust: a headless daemon owns all behaviour, and a GPUI app is a thin client of it (ADR 0105). It shares this Cargo workspace with Concierge (ADR 0102). Linux comes first. macOS details are designed in from phase 7, and phase 18 ports, ships and verifies them on a real Mac.

The phases build on the ADRs in `docs/adr/`, from 0102 on, and use the terms in `apps/ensemblr/GLOSSARY.md`. A phase that needs a new decision writes it up as a new ADR, numbered from 0117, before any code depends on it.

## Rules that hold in every phase

- **Speed is the point** (ADR 0108). From phase 5 on, every phase passes `just bench`: 50 fake agents streaming across 10 workspaces, within every budget. It runs on MacFlurry, at a pushed commit (ADR 0322). A summary goes in [`bench/phase-NN.md`](bench/), and every run is recorded in [`bench/`](bench/) with its commit. A phase that misses a budget isn't done.
- **The UI is immaculate** (ADR 0116). Every UI change goes through the `design-taste-frontend` skill (app screens) and its findings get fixed. `just ui-snapshots` renders every new view at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with both Linux and macOS window chrome.
- **macOS isn't an afterthought.** Every phase that adds UI or platform code runs `just mac-check`, which rsyncs the checkout to the Mac at `10.24.24.6` and runs `just check` there. Every new UI command goes into the one command table, so the macOS menu bar, the command palette and the shortcuts stay complete.
- **Clean room** (ADR 0103). Ensemblr 0.2 is a description of behaviour and of files on disk. Read its docs and schemas in `~/Ensemblr/repos/ensemblr/apps/desktop/{docs,schemas}`, never its `src/`. Don't copy its code, UI or performance patterns. Zed is a design reference only, and none of its GPL code comes in.
- **Isolation** (ADR 0218). Developer builds use checkout-specific scratch places outside `~/Ensemblr` and the `ensemblr-local` keyring service. They protect the installed app's places and keyring service. Every daemon protects Concierge's places. Tests and `just bench` use temporary directories and keep secrets in memory.
- **Concierge stays green.** `nix develop -c just check` passes for both apps after every commit.
- **Git and Linear.** Every commit message carries the phase's TSC id. A finished phase's sub-issue goes to In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made. Nothing gets merged or force-pushed.

## Phases

| # | Phase | Linear | Milestone | Depends on |
| --- | --- | --- | --- | --- |
| 1 | [Monorepo layout and the crate guardrail](phase-01-monorepo-layout.md) | [TSC-313](https://linear.app/theswisscheese/issue/TSC-313) | M1 Shared core | |
| 2 | [Shared crates: ensemblr-base and the renames](phase-02-shared-crates.md) | [TSC-314](https://linear.app/theswisscheese/issue/TSC-314) | M1 Shared core | 1 |
| 3 | [A shared event log for both apps](phase-03-shared-event-log.md) | [TSC-315](https://linear.app/theswisscheese/issue/TSC-315) | M1 Shared core | 2 |
| 4 | [Ensemblr daemon: Projects, Workspaces and settings.toml](phase-04-daemon-workspaces.md) | [TSC-316](https://linear.app/theswisscheese/issue/TSC-316) | M2 Daemon core | 3 |
| 5 | [Fake harness and the 50-agent benchmark](phase-05-benchmark.md) | [TSC-317](https://linear.app/theswisscheese/issue/TSC-317) | M2 Daemon core | 4 |
| 6 | [Agent sessions on Claude Code, Codex and Pi](phase-06-agent-sessions.md) | [TSC-318](https://linear.app/theswisscheese/issue/TSC-318) | M2 Daemon core | 4, 5 |
| 7 | [App shell, sidebar and board](phase-07-app-shell-and-board.md) | [TSC-319](https://linear.app/theswisscheese/issue/TSC-319) | M3 App | 4, 5 |
| 8 | [Timeline and composer](phase-08-timeline-and-composer.md) | [TSC-320](https://linear.app/theswisscheese/issue/TSC-320) | M3 App | 6, 7 |
| 9 | [Terminals and run scripts](phase-09-terminals.md) | [TSC-321](https://linear.app/theswisscheese/issue/TSC-321) | M3 App | 4, 7 |
| 10 | [Review, diff and pull requests](phase-10-review-and-prs.md) | [TSC-322](https://linear.app/theswisscheese/issue/TSC-322) | M3 App | 4, 7 |
| 11 | [Plan Mode, AFK, checkpoints and attachments](phase-11-agent-modes.md) | [TSC-323](https://linear.app/theswisscheese/issue/TSC-323) | M4 Agents and control | 6, 8 |
| 12 | [Control layer](phase-12-control-layer.md) | [TSC-324](https://linear.app/theswisscheese/issue/TSC-324) | M4 Agents and control | 6, 9 |
| 13 | [Concierge Bridge](phase-13-concierge-bridge.md) | [TSC-325](https://linear.app/theswisscheese/issue/TSC-325) | M4 Agents and control | 12 |
| 14 | [Linear, GitHub issues and Infisical](phase-14-integrations.md) | [TSC-326](https://linear.app/theswisscheese/issue/TSC-326) | M5 Integrations and settings | 4, 7, 12 |
| 15 | [Settings, onboarding and the command palette](phase-15-settings-and-onboarding.md) | [TSC-327](https://linear.app/theswisscheese/issue/TSC-327) | M5 Integrations and settings | 7 |
| 16 | [Workspaces sync between Machines](phase-16-workspace-sync.md) (removed by phase 19, ADR 0189) | [TSC-328](https://linear.app/theswisscheese/issue/TSC-328) | M6 Sync | 3, 6, 10 |
| 17 | [Linux packaging and cutover](phase-17-linux-packaging-and-cutover.md) ([ADR 0127](../../adr/0127-a-build-knows-its-channel-and-update-owner-and-release-cutover-applies-only-a-reviewed-plan.md)) | [TSC-329](https://linear.app/theswisscheese/issue/TSC-329) | M7 Release | 4 to 16 |
| 18 | [macOS](phase-18-macos.md) | [TSC-330](https://linear.app/theswisscheese/issue/TSC-330) | M7 Release | 17 |
| 19 | [Environments and the Fleet](phase-19-environments-and-the-fleet.md) ([ADR 0189](../../adr/0189-a-workspace-lives-on-one-environment-and-ensemblr-leaves-the-sync-server.md)) | [TSC-408](https://linear.app/theswisscheese/issue/TSC-408) | M8 Environments | 16, 18 |
| 20 | [Install and Sign-in from the Setup wizard](phase-20-install-and-sign-in.md) ([ADR 0199](../../adr/0199-the-daemon-runs-a-vendors-installer-and-sign-in-when-the-user-asks.md)) | [TSC-409](https://linear.app/theswisscheese/issue/TSC-409) | M5 Integrations and settings | 15, 18, 19 |
| 21 | [Child worktrees inside a Workspace](phase-21-child-worktrees.md) ([ADR 0205](../../adr/0205-a-workspace-holds-a-root-worktree-and-child-worktrees-that-merge-back-into-it.md), [ADR 0206](../../adr/0206-orchestrators-cut-and-merge-child-worktrees-and-the-gate-scopes-each-session-to-its-worktree.md)) | [TSC-411](https://linear.app/theswisscheese/issue/TSC-411) | M4 Agents and control | 10, 11, 12, 19 |
| 22 | [Harness activity, background work and the goal](phase-22-harness-activity.md) ([ADR 0210](../../adr/0210-background-work-and-the-goal-are-live-session-state-the-daemon-holds-and-stop-ends-the-turn-only.md)) | [TSC-412](https://linear.app/theswisscheese/issue/TSC-412) | M4 Agents and control | 8, 11, 21 |
| 23 | [Harness errors, native screens with a way out](phase-23-harness-errors.md) ([ADR 0211](../../adr/0211-a-harness-failure-is-a-code-that-earns-its-recoveries-with-the-harness-words-beside-it.md)) | [TSC-413](https://linear.app/theswisscheese/issue/TSC-413) | M4 Agents and control | 6, 8, 15, 20, 22 |
| 24 | [The UI in eleven languages](phase-24-languages.md) ([ADR 0212](../../adr/0212-the-uis-ship-in-eleven-languages-from-fluent-catalogues-and-agents-follow-the-conversation.md)) | [TSC-414](https://linear.app/theswisscheese/issue/TSC-414) | M5 Integrations and settings | 15, 18 |
| 25 | [The apps update themselves, and Ensemblr 0.2 updates into Ensemblr](phase-25-updates.md) ([ADR 0220](../../adr/0220-the-apps-update-themselves-through-a-shared-crate-and-ensemblr-0-2-updates-into-ensemblr.md)) | [TSC-407](https://linear.app/theswisscheese/issue/TSC-407) | M7 Release | 17, 18 |
| 26 | [Open Linear's "Work on issue" in Ensemblr](phase-26-linear-work-on-issue.md) ([ADR 0229](../../adr/0229-linears-work-on-issue-opens-a-workspace-through-the-cli.md)) | [TSC-419](https://linear.app/theswisscheese/issue/TSC-419) | M5 Integrations and settings | 12, 14, 15, 24 |
| 27 | [The forge seam, and pull request status without the wait](phase-27-forge-seam-and-pr-latency.md) ([ADR 0239](../../adr/0239-a-projects-forge-comes-from-its-origin-and-the-daemon-reaches-it-through-the-forges-own-cli.md), [ADR 0240](../../adr/0240-the-forge-clis-get-the-login-shells-forge-variables.md), [ADR 0241](../../adr/0241-pull-request-status-is-probed-cheaply-and-refreshed-on-local-signals.md)) | to be created | M5 Integrations and settings | 10, 14, 19, 20 |
| 28 | [GitLab, at parity with GitHub](phase-28-gitlab.md) ([ADR 0242](../../adr/0242-gitlab-is-a-second-forge-reached-through-glab.md)) | to be created | M5 Integrations and settings | 19, 20, 24, 27 |
| 29 | [The Tracker seam, and the Issues view](phase-29-tracker-seam.md) ([ADR 0253](../../adr/0253-linear-and-kaneo-are-tracker-accounts-behind-one-seam.md)) | to be created | M5 Integrations and settings | 14, 24, 26, 27, 28 |
| 30 | [Kaneo, at parity with Linear](phase-30-kaneo.md) ([ADR 0253](../../adr/0253-linear-and-kaneo-are-tracker-accounts-behind-one-seam.md), [ADR 0254](../../adr/0254-kaneo-is-reached-through-its-rest-api-with-an-api-key-or-a-browser-sign-in.md)) | to be created | M5 Integrations and settings | 19, 20, 24, 29 |
| 31 | [Project automations and the `automation` Origin](phase-31-project-automations.md) ([ADR 0250](../../adr/0250-project-automations.md), [ADR 0251](../../adr/0251-the-automation-origin.md)) | [PS-424](https://linear.app/soldunov-dev/issue/PS-424) | M5 Integrations and settings | 26, 28 |
| 32 | [A Fleet shares its accounts and Secret rows](phase-32-fleet-accounts-and-secret-rows.md) ([ADR 0259](../../adr/0259-a-fleet-shares-its-linear-kaneo-and-infisical-accounts-and-its-secret-rows.md)) | [PS-427](https://linear.app/soldunov-dev/issue/PS-427) | M8 Environments | 19, 24, 30 |
| 33 | [Issue pickup and the automations Machine](phase-33-issue-pickup-and-the-automations-machine.md) ([ADR 0275](../../adr/0275-an-automation-can-pick-up-ready-issues-and-start-a-session-for-each.md), [ADR 0276](../../adr/0276-a-fleet-runs-its-automations-on-the-one-machine-the-user-selects.md)) | [PS-430](https://linear.app/soldunov-dev/issue/PS-430) | M5 Integrations and settings | 30, 31, 32 |
| 34 | [The built-in factory](phase-34-the-built-in-factory.md) ([ADR 0284](../../adr/0284-the-factory-is-built-in-as-a-second-plugin.md)) | [PS-433](https://linear.app/soldunov-dev/issue/PS-433) | M5 Integrations and settings | 33 |
| 35 | [GitHub and GitLab issues in the Issues view](phase-35-forge-issues-in-the-issues-view.md) ([ADR 0314](../../adr/0314-the-issues-view-shows-and-edits-the-forges-issues-through-requests-of-their-own.md)) | [PS-514](https://linear.app/soldunov-dev/issue/PS-514) | M5 Integrations and settings | 28, 29 |
| 36 | [One memory for every Harness and Machine](phase-36-shared-memory.md) ([ADR 0318](../../adr/0318-ensemblr-keeps-one-memory-for-every-harness-and-machine.md)) | [PS-519](https://linear.app/soldunov-dev/issue/PS-519) | M5 Integrations and settings | 12, 13, 19 |
| 37 | [Muse Code, the fourth Harness](phase-37-muse.md) ([ADR 0323](../../adr/0323-muse-code-is-the-fourth-harness-in-both-apps.md)) | [PS-526](https://linear.app/soldunov-dev/issue/PS-526) | M5 Integrations and settings | 12, 19, 20, 36 |

Phases 7, 9, 10 and 15 need only the daemon and the shell, so they can run alongside the agent phases. Phase 17 waits for everything else. Phase 19 removes phase 16's sync through the Sync server and puts Environments in its place (ADR 0189). Phase 20 lets the daemon run an Install and a Sign-in, which phase 15's Setup checks only pointed at (ADR 0199), and goes with Concierge's [phase 22](../phase-22-install-sign-in-and-one-harness.md). Phase 21 gives a Workspace child worktrees that its Orchestrator's sub-agents work in and that merge back into its branch (ADR 0205, 0206). Phase 22 shows and controls the background work and the goal that Claude Code and Codex keep beyond a turn, as live Session state (ADR 0210). Phase 23 gives every error state of the three Harnesses a code that earns its own recoveries, keeps the Harness's words beside it, and shows each in the place its scope belongs (ADR 0211). Phase 24 puts both apps' UIs in eleven languages from Fluent catalogues, follows the system's language by default, and keeps every agent in the language the user writes in (ADR 0212). Phase 27 gives the daemon one place that decides a Project's forge and reaches it through the forge's own CLI (ADR 0239). It hands that CLI the login shell's forge variables (ADR 0240), and it makes pull request status follow the forge within seconds instead of minutes (ADR 0241). Phase 28 adds GitLab through `glab`, on gitlab.com and self-managed hosts, at parity with GitHub (ADR 0242). Phase 29 extracts one seam for Tracker accounts from Linear's code, moves Linear onto it without a change in behaviour, and turns the Linear view into the Issues view (ADR 0248). Phase 30 adds Kaneo as the seam's second implementation, at parity with Linear (ADR 0248, 0249). Phase 32 has the Machines of a Fleet share their Linear, Kaneo and Infisical accounts and their Secret rows, daemon to daemon (ADR 0259). Phase 33 lets an automation start a Session for each ready issue (ADR 0275), and has a Fleet run its automations on the one Machine the user selects (ADR 0276), which became a default with a choice for each repository later (ADR 0316). Phase 34 ships the factory as a second bundled plugin (ADR 0284). Phase 35 shows and edits the GitHub and GitLab issues of each Project's repository in the Issues view (ADR 0314).

```mermaid
flowchart LR
  P1[1 Monorepo] --> P2[2 Shared crates]
  P2 --> P3[3 Event log]
  P3 --> P4[4 Daemon]
  P4 --> P5[5 Bench]
  P4 --> P6[6 Sessions]
  P5 --> P6
  P4 --> P7[7 Shell and board]
  P5 --> P7
  P6 --> P8[8 Timeline]
  P7 --> P8
  P4 --> P9[9 Terminals]
  P7 --> P9
  P4 --> P10[10 Review and PRs]
  P7 --> P10
  P6 --> P11[11 Agent modes]
  P8 --> P11
  P6 --> P12[12 Control layer]
  P9 --> P12
  P12 --> P13[13 Concierge Bridge]
  P4 --> P14[14 Integrations]
  P7 --> P14
  P12 --> P14
  P7 --> P15[15 Settings]
  P3 --> P16[16 Workspace sync, removed by 19]
  P6 --> P16
  P10 --> P16
  P13 --> P17[17 Linux release]
  P14 --> P17
  P15 --> P17
  P16 --> P17
  P11 --> P17
  P17 --> P18[18 macOS]
  P16 --> P19[19 Environments]
  P18 --> P19
  P15 --> P20[20 Install and Sign-in]
  P19 --> P20
  P10 --> P21[21 Child worktrees]
  P11 --> P21
  P12 --> P21
  P19 --> P21
  P8 --> P22[22 Harness activity]
  P11 --> P22
  P21 --> P22
  P6 --> P23[23 Harness errors]
  P8 --> P23
  P15 --> P23
  P20 --> P23
  P22 --> P23
  P15 --> P24[24 Languages]
  P18 --> P24
  P14 --> P26[26 Linear Work on issue]
  P24 --> P26
  P10 --> P27[27 Forge seam and PR latency]
  P14 --> P27
  P19 --> P27
  P20 --> P27
  P27 --> P28[28 GitLab]
  P24 --> P28
  P14 --> P29[29 Tracker seam]
  P24 --> P29
  P26 --> P29
  P27 --> P29
  P28 --> P29
  P19 --> P30[30 Kaneo]
  P20 --> P30
  P24 --> P30
  P29 --> P30
  P26 --> P31[31 Project automations]
  P28 --> P31
  P19 --> P32[32 Fleet accounts and rows]
  P24 --> P32
  P30 --> P32
  P30 --> P33[33 Issue pickup and the automations Machine]
  P31 --> P33
  P32 --> P33
  P28 --> P35[35 Forge issues]
  P29 --> P35
```

## Working files

- [`PROGRESS.md`](PROGRESS.md) is the source of truth for where the work stands. Read it first after any interruption or context compaction, and update it after every step.
- [`ASSUMPTIONS.md`](ASSUMPTIONS.md) records every decision made without the user, for them to review.
- [`bench/`](bench/) holds one summary per phase, from phase 5 on.
