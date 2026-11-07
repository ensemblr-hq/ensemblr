# Phase 6: Agent sessions on Claude Code, Codex and Pi

- Linear: [TSC-318](https://linear.app/theswisscheese/issue/TSC-318)
- Milestone: M2 Daemon core
- Depends on: [phase 4](phase-04-daemon-workspaces.md), [phase 5](phase-05-benchmark.md)
- ADRs: 0104, 0108, 0109, 0110, 0115; Concierge 0074, 0084, 0087, 0089, 0091, 0094
- Crates: `ensemblr-daemon`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-core`; the shared `ensemblr-harness`, `ensemblr-claude`, `ensemblr-codex`, `ensemblr-pi` (mechanisms only, per ADR 0104)

## Goal

The daemon runs agent sessions in Workspaces on Claude Code, Codex and Pi as equal Harnesses (ADR 0110). Each session is a chat tab with its model, thinking level, permission mode and approvals, and it resumes after a restart. The app in phases 7 and 8 has only to draw it.

## Work

1. Read for behaviour, in `/home/psoldunov/Ensemblr/repos/ensemblr/apps/desktop/docs/`:
   - `guide/06-agents.md`, `harnesses.md`, `claude/README.md`, `claude/sdk-surface.md` and `pi/rpc-protocol.md`;
   - Ensemblr 0.2 ADRs 0039, 0042, 0049 and 0075.

   Then read Concierge ADRs 0084, 0087, 0089, 0091 and 0094, and the shared driver crates.
2. A session manager in `ensemblr-daemon`:
   - one Harness process per running session, chat tabs unlimited per workspace, a session pinned to its Harness for life;
   - start, send, steer, stop and close;
   - the cwd is the workspace's worktree.

   Tab records (name, Harness, model, thinking level, how far the user has read) are `ensemblr/workspace` events. The permission mode is the Workspace's, an event too (ADR 0109). Whether a Session runs, and every other piece of per-session runtime state, stays local (phase 6 Q2, Q3).
3. Readiness and discovery for each Harness:
   - the executable from `PATH`, or from the override in `config.json`;
   - a readiness probe with a code for each failure (ADR 0115);
   - the model catalogue and reasoning ladder from each driver, named as Concierge ADRs 0091 and 0094 do;
   - live discovery of slash commands and the MCP roster where the Harness reports them (Claude Code's `init` message). Where a Harness doesn't report them, log the gap in `ASSUMPTIONS.md` rather than inventing a source.
4. Setting sources per ADR 0104: what an interactive run loads (user, project, local), with a policy hook the app can narrow later.
5. Resume after a daemon restart, on each Harness's session id rules: Claude Code takes the id the daemon picks; Codex's thread id is recorded as an event (Concierge 0087); Pi gets `--session-id` and its own directory (Concierge 0089). A session that can't be resumed fails with a code. It never quietly starts a fresh conversation.
6. Session branches: fork a session from an earlier user message where the Harness supports it (Claude Code's fork-on-resume; check Codex's app-server and Pi's RPC). Where one can't, the operation answers `branch-unsupported` and the app won't offer it.
7. Permission modes per ADR 0109, with the daemon answering every permission request, as Concierge 0084 does:
   - **Workspace trusted:** allows anything inside the worktree, and asks for paths outside it and for the always-ask set (merge, app settings);
   - **Approval required:** asks for every write;
   - **Read only:** refuses writes. A shell command runs when phase 11's read-only classifier finds it only reads (ADR 0121).

   Pending approvals are daemon state with Allow / Allow for this session / Deny. The shared Pi driver's extension already sends every tool call to the daemon as a permission request, so Pi runs all three modes, as Claude Code and Codex do (phase 6 Q1).
8. Follow-up behaviour Steer / Queue / Block, from `config.json`. Queued messages are daemon state and survive an app restart.
9. Context usage where the Harness reports it, sent as a summary field so it costs the app nothing for hidden workspaces. Plan usage and cost were shown here too until ADR 0141 removed them.
10. Failure rows as codes:
    - `rate-limit`, with the reset time when one is named;
    - `refusal`, `crash`, `disconnected` and `billing`;
    - the interrupted answer marked incomplete.
11. Naming: after the first turn, the provisional name from phase 4 stays until an agent renames the workspace through `set_branch_name` in phase 12. Leave a daemon operation and a test for it now.
12. The timeline: the daemon normalizes each Harness's stream into Ensemblr's entries (user prompt, text, thinking, tool call, sub-agent, task list, approval, failure). It stores them in its own store, paged, for fast reading. The Harness's own session files stay the source for resume.
13. Live tests behind `just ensemblr-test-live-claude`, `-codex` and `-pi`, modelled on Concierge's `test-live-*`. Each runs one short turn, a resume and an approval on the real CLI. They are not part of `just check`.
14. Bench: the fake Harness from phase 5 must go through the same normalizer and session manager. Re-run `just bench` and fix any regression.

## Done when

- `nix develop -c just check` is green for both apps, and Concierge is unchanged.
- The three live recipes pass on this machine. A recipe that can't run, for example because a CLI isn't signed in, is logged with its reason, and its unit tests with recorded fixture streams pass instead.
- A session started from the CLI on each Harness survives a daemon restart and resumes in the same conversation.
- Approval required and Read only behave as specified on Claude Code, Codex and Pi.
- `nix develop -c just bench` is within every ADR 0108 budget. The summary is committed as `docs/plan/ensemblr/bench/phase-06.md`, with the comparison against phase 5.
- `nix develop -c just mac-check` is green, or the Mac being unreachable is logged.
- Tests used temp dirs only (ADR 0106).
- TSC-318 is In Review, with a comment giving the bench numbers, the live-test results and any assumption logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.
