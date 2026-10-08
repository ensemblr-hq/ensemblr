# Phase 1: Domain model and Linux CI

- Linear: [THE-236](https://linear.app/theswisscheese/issue/THE-236)
- Milestone: M1 Daemon core
- Depends on: nothing
- ADRs: 0002, 0003, 0004, 0008
- Crates: `concierge-core`, CI

## Goal

Every term in `GLOSSARY.md` has a type in `concierge-core`, the rules between
them are pure functions with tests, and every pull request runs `just check`
on Linux.

## Work

- Add id newtypes: `TaskId`, `ProjectId`, `AutomationId`, `RunId`,
  `MachineId`. The daemon generates the values and core only holds them, so
  core stays free of I/O and randomness.
- Model Task, Project, Folder, Scratch, Output, Instructions and Memory. A Task
  with no Folder is a Chat and a Task with one is a Cowork task. Derive that
  from the Folders instead of storing it.
- Model Approval mode (Ask, Auto) and the rule that permanent deletes and
  anything outside the Access level always ask, whatever the mode.
- Model Automation, Trigger (schedule, watched Folder, local webhook, login or
  wake, terminal command), Run and Home machine. "Run now" is not a Trigger
  variant.
- Add the Chat working-directory rule from ADR 0004 as a pure function:
  Sandboxed and Folder access run in the Scratch, Home and Full access in the
  home directory.
- Model an Access level change as a restart that resumes the same Claude Code
  session (ADR 0004). A running sandbox can't be widened in place.
- CI: a GitHub Actions workflow on Linux that runs `nix develop -c just check`
  with a Nix store cache. The macOS job comes in
  [phase 13](phase-13-macos-daemon.md).

## Done when

- Every Glossary term under Work, Access, Automation and Machines maps to a
  type or a rule in `concierge-core`, with unit tests named after the
  behaviour they check.
- `concierge-core` still has no dependency that does I/O.
- CI runs on every pull request and is required to merge.
