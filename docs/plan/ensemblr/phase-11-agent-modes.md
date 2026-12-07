# Phase 11: Plan Mode, AFK, checkpoints and attachments

- Linear: [TSC-323](https://linear.app/theswisscheese/issue/TSC-323)
- Milestone: M4 Agents and control
- Depends on: [phase 6](phase-06-agent-sessions.md), [phase 8](phase-08-timeline-and-composer.md), [phase 9](phase-09-terminals.md), [phase 10](phase-10-review-and-prs.md)
- ADRs: 0104, 0105, 0107, 0108, 0109, 0110, 0116, 0121
- Ensemblr 0.2 ADRs, read for behaviour only: 0012, 0036, 0044, 0047, 0050, 0057, 0060, 0061, 0063, 0064, 0067, 0068, 0079, 0082 (compute queue), 0084
- Crates: `ensemblr-policy` (new, in `apps/ensemblr/crates/`), `ensemblr-core`, `ensemblr-daemon`, `ensemblr-protocol`, `ensemblr-app`, the shared drivers through `ensemblr-harness`

Read for behaviour, in `~/Ensemblr/repos/ensemblr/apps/desktop/docs/`: `guide/06-agents.md`, `guide/09-agent-control.md` and `considerations/agent-orchestration-playbook.md`. Write the code and the playbook text fresh (ADR 0103).

## Goal

Unattended work is safe. Plan Mode can't write and fails closed. AFK carries a change to an open pull request without asking anyone and never merges it. Every turn can be undone. Attachments survive restarts and sync.

## Work

- **Plan Mode (Ensemblr-only, ADR 0104).** A per-chat toggle (⌥⇧P), with sub-agents inheriting a snapshot of it when they're spawned.
  - `ensemblr-policy` holds the one classifier. It has three parts: a tool guard (write tools blocked), a read-only bash classifier (a shell lexer plus an allowlist that denies by default), and the control-op denials from `agent-control.md`'s Plan Mode section.
  - ADR 0234 widens it. On Claude Code, an MCP tool its server annotates read-only passes, and context-mode's shell code goes through the bash classifier. In Plan Mode the file tools may write scratch files under `.context/`, but not in `.context/plans/`.
  - Every Harness asks it on every guarded call. Claude Code goes through the daemon answering its permission requests and a `PreToolUse` hook; Codex through its approval requests over app-server; Pi through the extension's `tool_call` hook, until phase 12 provides `/invoke`.
  - No answer means blocked.
  - All Harnesses submit plans through Ensemblr's `exit_plan_mode`. If the tool is unavailable, the plan block asks the agent to give the plan in its final message (ADR 0223).
  - Plans are saved to `.context/plans/<timestamp>-<slug>.md`. The review bar offers **Approve**, **Refine** and **Hand off**. Workspaces started in planning get a provisional name (Ensemblr 0.2 ADR 0050).
- **AFK (Ensemblr-only, ADR 0104).** A per-chat toggle (⌥⇧A), stored in the daemon.
  - It refuses `ask_user_question` with instructions: act on your best reading and record the assumption. Phase 12 serves `ask_user_question`, so that refusal arrives with it.
  - It auto-approves only prompts that the Approval required mode would ask about. It refuses peer spawns, frontier-model spawns and merges.
  - Children inherit it, and it can't be on together with Plan Mode. The tab strip is tinted while it's on.
  - Switched on while a turn runs, its blocks are steered into that turn, as Plan Mode's are. The timeline's divider names only what changed: "Switched to AFK" adds "Plan Mode off" only when Plan Mode was on.
  - A write outside the Workspace is refused with a pointer to `.context/`, which every Session's playbook names as the place for scratch files instead of `/tmp`.
- **Delivery loop.** Write the playbook fresh from Ensemblr 0.2 ADRs 0061, 0064, 0068 and 0084. The loop runs plan, build, review, review rounds, push, open the PR, then watch checks.
  - The reviewer can be the agent itself or a delegated one.
  - The short path is chosen by evidence, not by the size of the change.
  - Red checks the agent's own commits caused are fixed with new commits. It never amends, force-pushes, resolves review threads or merges. It ends with a final report.
- **Checkpoints** (Ensemblr 0.2 ADR 0012).
  - At the start of each turn the daemon writes one private ref, `refs/ensemblr/checkpoints/<workspace-id>/<turn-id>`. It snapshots the tree, untracked files included, through a temporary index, so the user's index is untouched.
  - Restoring puts the files back as unstaged changes and never edits a Harness's session files. Keep every Harness's own checkpoint feature switched off.
- **Attachments** (Ensemblr 0.2 ADRs 0036, 0047, 0067, 0079). Phase 8 built them, since phases 9 and 10 attach to the composer first: the ordered list in the draft, the daemon's store at `.context/attachments/<sha256>/<name>` (the name keeps a terminal pane's, so equal bytes from two panes stay two attachments), names from the sniffed format, the tray for pastes over 5,000 characters, and `<attached_file>` blocks. What is left here: attaching a folder from the file picker, and attachments coming back with a synced Workspace (phase 16).
- **Linked directories.** A per-chat read grant, stored in the daemon and passed to the Harness as an added directory.
- **Caffeinate.** While any agent runs, hold a sleep inhibitor through logind's `Inhibit` over D-Bus. macOS gets the same in phase 18.
- **Compute queue** (Ensemblr 0.2 ADR 0082, compute queue).
  - App-wide slots for heavy commands, with a classifier for heavy commands such as `cargo build` and `bun install`. Settings cover the slots, niceness and the **Extra heavy** and **Exempt** lists.
  - It's enforced on every path: Claude Code's Bash hook, Codex's approvals, Pi's hook, and, from phase 12, `write_terminal`.
  - Logs go to `.context/compute-queue/`, and ending a session cancels its jobs.
  - Phase 12 serves `run_queued`; the heavy refusal stays off until then.
- **UI.**
  - The Plan Mode toggle, the review bar, the AFK chip, the checkpoint restore menu and the compute-queue panel.
  - Every new action goes into the command table so the macOS menu bar stays complete: both toggles, restore checkpoint, and attach folder (phase 8 has Attach File).
- **Benchmark.** With 50 fake agents streaming and every tool call going through the classifier, a classification takes under 1 ms at p99. Creating a checkpoint on a repo the size of this one takes under 50 ms at p99.

## Done when

- Tests cover the classifier with a table of at least 200 shell commands (allowed and denied), plus the tool and control-op denials. An unreachable classifier blocks the call.
- A fake-harness AFK run goes all the way to an open PR on a fake `gh` without a question. It refuses a merge, and its fix rounds add commits without rewriting history.
- Restoring a checkpoint brings back the turn's files as unstaged changes, including files that were untracked.
- Attachments survive a daemon restart and land under content-hash names.
- `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
- Every new action is in the command table and reachable from the menu bar and the palette.
- `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-11.md`.
- Every new view went through the `design-taste-frontend` skill (app screens), and its findings are fixed.
- `just ui-snapshots` covers every new view at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with both Linux and macOS chrome.
- Tests run in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr` or Concierge's state.
- TSC-323 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
