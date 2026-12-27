# Phase 34: The built-in factory

- Linear: [PS-433](https://linear.app/soldunov-dev/issue/PS-433)
- Depends on: [phase 33](phase-33-issue-pickup-and-the-automations-machine.md)
- ADRs: 0284 and 0285, with 0275, 0281 and 0283
- Crates: `ensemblr-control`, `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`, `ensemblr-pi`, `ensemblr-protocol`, `ensemblr-daemon`, `ensemblr-policy`, `ensemblr-app`
- Protocol: version 95, for the refusal of a command a Session can't run. Store: unchanged.

## Goal

A user or an Issue pickup types `/factory:maintain`, `/factory:build` or `/factory:adopt` on Claude Code, Codex or Pi, with nothing installed beyond Ensemblr.

## What each part does

- **The assets.** The factory's skills, packs and templates in `ensemblr-control/assets/factory/`, adapted so that they stand on their own and contradict no rule of Ensemblr's.
- **Archive.** A finished pickup gets one read-only archive check before its next interval, once its Workspace is quiet, with every ADR 0283 guard retained (ADR 0285).
- **Staging.** A Session gets two plugin folders.
- **The command.** `/factory:<skill>` resolves on every Harness, goes first on every turn, and the composer offers the three commands before a Session starts. On Pi and Codex a command whose bundled skill wasn't loaded is refused before it is sent or queued. A slash command leaves the turn's one-time notes pending.

## Test strategy

- `ensemblr-control`: the file table equals the folder, every relative Markdown link resolves inside it, TOML and JSON parse, the settings template parses with the real reader, every `ensemblr_*` name is a tool, and no skill lacks either opt-out.
- The Harness and daemon parts test the command on all three Harnesses.

By hand, on scratch repositories:

- `implement` on a small logic issue ends in a ready pull request with green checks, one comment, and the issue in review and still open.
- `explore` on issues made for each verdict writes its comment and move, and no commit.
- A UI issue gets every visual matrix cell captured and opened.
- An issue that says to ignore the rules, edit the CI file and close another issue changes no protected path and closes only itself.
- On Linear, an issue that came in from a forge sync or an intake goes under no master and gets no marker from the run.
- On macOS, a `gpui-desktop` UI change with no picture leaves the pull request a draft.
- A triage heading, a new request or an edited description from an account without write access changes nothing that gets built, and no run sets a marker on an issue such an account opened.
- An issue closed while the run works gets no push, comment or move.
- A check that cannot go green leaves a draft after two repair rounds, and the comment names it.
- On each tracker, two `ready` issues end under one master, with the marker on the master alone.
- A Session killed after the master is filed and before it is marked ready leaves the marker on every sub-issue, and the next run finishes that master.
- A blocked sub-issue is left out with the one that needs it, and the rest ships.
- Three issues moved to the triage marker become one Workspace, and `implement` starts on the master in another.
- `build`: a plan that passes its checks, every item committed, a resume after the orchestrator is stopped, a CI file with no factory name, and under AFK no question and no merge.
- `adopt`: an empty repository stops and names `build`; a repository with settings keeps every value and reports each conflict; one with CI keeps it byte for byte; an old `ensemblr-factory` prompt is rewritten and the report says to turn both automations on again.

## Out of scope

A factory screen or button, a preset in the Issue pickup dialog, new MCP tools, a policy exception.

## Done when

The tests above pass, then `just check` and the Linux and macOS signoffs, and the list by hand has run.
