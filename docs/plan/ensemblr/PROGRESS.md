# Progress

**Resume here:** Phase 1 has not started yet. Read [README.md](README.md), then [phase-01-monorepo-layout.md](phase-01-monorepo-layout.md).

This file is the source of truth for where the work stands. Read it first after any interruption or context compaction. Update it after every step: rewrite the "Resume here" line, change the phase's status line, and add a log entry.

## Current phase

None yet.

## Phases

Status is one of: Todo, In progress, Blocked, In Review. Done is the user's call alone.

| # | Phase | Linear | Status | Note |
| --- | --- | --- | --- | --- |
| 1 | Monorepo layout and the crate guardrail | TSC-313 | Todo | |
| 2 | Shared crates: ensemblr-base and the renames | TSC-314 | Todo | |
| 3 | A shared event log for both apps | TSC-315 | Todo | |
| 4 | Ensemblr daemon: Projects, Workspaces and settings.toml | TSC-316 | Todo | |
| 5 | Fake harness and the 50-agent benchmark | TSC-317 | Todo | |
| 6 | Agent sessions on Claude Code, Codex and Pi | TSC-318 | Todo | |
| 7 | App shell, sidebar and board | TSC-319 | Todo | |
| 8 | Timeline and composer | TSC-320 | Todo | |
| 9 | Terminals and run scripts | TSC-321 | Todo | |
| 10 | Review, diff and pull requests | TSC-322 | Todo | |
| 11 | Plan Mode, AFK, checkpoints and attachments | TSC-323 | Todo | |
| 12 | Control layer | TSC-324 | Todo | |
| 13 | Concierge Bridge | TSC-325 | Todo | |
| 14 | Linear, GitHub issues and Infisical | TSC-326 | Todo | |
| 15 | Settings, onboarding and the command palette | TSC-327 | Todo | |
| 16 | Workspaces sync between Machines | TSC-328 | Todo | |
| 17 | Linux packaging and cutover | TSC-329 | Todo | |
| 18 | macOS | TSC-330 | Todo | |

## Blockers

Anything that stopped a phase: what blocked it, what was tried, and which phase work moved on to instead.

- None.

## Log

Newest first. One entry per meaningful step: the date and time, the phase, what changed, the commit hash, and the result of `just check` and, from phase 5 on, `just bench`.

<!-- Example:
- 2026-10-24 03:10 · Phase 2 (TSC-314) · moved the harness drivers into crates/ensemblr-{harness,claude,codex,pi}; `just check` green; commit abc1234
-->
