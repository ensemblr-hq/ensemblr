# Phase 12: Control layer

- Linear: [TSC-324](https://linear.app/theswisscheese/issue/TSC-324)
- Milestone: M4 Agents and control
- Depends on: [phase 6](phase-06-agent-sessions.md), [phase 9](phase-09-terminals.md)
- ADRs: 0104, 0105, 0107, 0108, 0110, 0111, 0121, 0122, 0157, 0158, 0183, 0184
- Ensemblr 0.2 ADRs, read for behaviour only: 0040, 0049, 0053, 0059, 0069, 0075, 0080, 0085
- Crates: `ensemblr-control` (new, in `apps/ensemblr/crates/`), `ensemblr-policy`, `ensemblr-daemon`, `ensemblr-protocol`; assets for the Pi extension, the `ensemblr` skill and the playbooks

The contract is documented in `~/Ensemblr/repos/ensemblr/apps/desktop/docs/`: `agent-control.md` (the tool reference tables), `considerations/agent-control-layer.md`, `considerations/agent-orchestration-playbook.md`, `harnesses.md` and `pi/rpc-protocol.md`. Tool names and argument shapes are a contract to match exactly (ADR 0107). The implementation is new (ADR 0103).

## Goal

Agents drive Ensemblr through the same tools they use today, from all three Harnesses and from terminals. Skills and playbooks written for Ensemblr 0.2 keep working without edits.

## Work

- **The server, in the daemon** (ADR 0111).
  - It binds `127.0.0.1` on an ephemeral port and serves `POST /invoke` (`{op, args}`), `POST /mcp` (stateless streamable HTTP, with the tool list cut to the caller on every request; `GET` and `DELETE` there get 405) and `GET /health`.
  - Every route authenticates. An unknown token gets 401.
  - The `Host` header must be `127.0.0.1` or `localhost`. Bodies are capped at 1 MB and connections at 512.
  - Failures use the envelope `{ok:false, code, error}`, with the codes and HTTP statuses `agent-control.md` lists.
- **Origins and tokens.**
  - There are three kinds of origin: an agent conversation (with `parentSessionId`, `rootSessionId`, `depth`), a workspace terminal (`ws:<workspaceId>:<daemonRunId>`), and the Concierge (phase 13).
  - Tokens are random 128-bit values, held in memory.
  - They're injected as `ENSEMBLR_CONTROL_URL`, `_TOKEN`, `_ROLE` and `_DEPTH`, plus the feature flags, and never put on a command line. Configs refer to the variable instead.
  - Lineage is persisted in the daemon's store. A parent that is unknown, sits in another workspace, has no root, or is at depth 2 or more turns its child into a depth-2 leaf with no root.
- **One tool table.**
  - A single Rust table (name, op, gate, callers, argument schema, description) drives the MCP tool list, `/invoke` dispatch, a generated reference page in `apps/ensemblr/docs/`, and the conformance test.
  - It covers the 54 tools named `ensemblr_<op in snake_case>`, plus the five ops served only over `/invoke`: `getSessionBrief`, `checkPlanModeTool`, `reportToolInventory`, `redactText`, `getLinkedIssue`.
  - Write `apps/ensemblr/crates/ensemblr-control/tests/fixtures/tools-0.2.json` by hand from the reference tables in `agent-control.md`. The test fails on any difference in names or argument names.
- **Policy.** One function, `withheld_ops(audience)`, folds the three axes (role and depth, chat tab, delegation mechanism) and gives one answer for both listing and dispatch.
  - The sub-agent policy: leaves are refused 23 ops, and managers keep five of them for fresh leaves they own. ADR 0177 later gave every sub-agent the terminal ops.
  - Scope: writes reach only the caller's own workspace, reads may span workspaces, and a mismatched owner is refused.
  - Waiting on an ancestor is refused as a deadlock, and stopping a conversation cascades to its children.
  - Plan Mode denials come from `ensemblr-policy`.
- **Guardrails.** Start from 0.2's defaults, configurable in `config.json`:
  - depth 2;
  - no lifetime cap on spawns per root tree unless `config.json` sets one (ADR 0157; 0.2 had 20), and 10 a minute;
  - 8 terminals open at once, and 10 starts a minute;
  - 6 queued jobs, and 20 enqueues a minute;
  - 10 Concierge messages a session, and 3 a minute;
  - 5-minute waits;
  - a 120-second dispatch timeout, except on the six blocking ops.
- **Permissions.** Classify every call as an app-control read or write against the permission mode. A peer spawn or a named frontier model always confirms with the user. An approved frontier model is remembered per workspace and model for the daemon's run. The AFK refusals come from phase 11.
- **Linear, enforced at the port.** Agents may never set a completed or canceled state, and an unknown state fails closed. They create an issue only after listing issues, Linear writes are root-only, and results are fitted to 32,000 characters with a note of what was cut. The service behind the port lands in phase 14, with a test double until then.
- **Questionnaire.**
  - One to four questions, two to six options each, distinct labels, and reserved labels refused. One questionnaire per session, with no timeout.
  - The MCP client timeout is forced to 86,400,000 ms (24 hours), with `notifications/progress` every 20 seconds.
  - It renders in place of the asking tab's composer and is withdrawn when the turn ends.
- **Wiring per Harness.**
  - Claude Code: `--mcp-config` with `{type:"http", url, headers}`, where the header value comes from the environment. Set a one-day timeout and `CLAUDE_CODE_MCP_STARTUP_WAIT_MS=0`, and wait for the `ensemblr` server alone.
  - Codex: `mcp_servers.ensemblr.url`, `bearer_token_env_var = "ENSEMBLR_CONTROL_TOKEN"` and `tool_timeout_sec`.
  - Pi: a new `ensemblr-control.ts` extension that posts to `/invoke` with `node:http` (undici's 5-minute `headersTimeout` kills long questionnaires). It registers the tools the daemon cuts for its Session and adds no hooks: Pi's calls already reach the gate through the shared permission dialog, and its per-turn blocks come in the daemon's preamble (ADR 0122).
  - Terminal agents (Claude Code, Codex, Vibe in a terminal) get the workspace origin. ADR 0141 removed them later.
  - Read each Harness's tool-name spelling from its tool inventory. If Codex's differs from `mcp__ensemblr__*`, record it in a new ADR.
- **Playbooks and the `ensemblr` skill, written fresh.**
  - Content: the roles (Sage, Coder, Builder, Grunt, Explorer), when to delegate, how to ask questions, the role playbook, and the per-turn preamble.
  - Delivery: Claude Code gets them through `--plugin-dir` and a system prompt append; Codex through MCP `instructions`; Pi through `--skill`.
  - Nothing is installed into the user's own setup (Ensemblr 0.2 ADR 0053).
- **Sub-agents the user watches, and can take over** (ADR 0157, added after review).
  - A Manager's or a Leaf's tab has no composer: a read-only strip shows its model, thinking level and context. Promote to Orchestrator (`Request::PromoteSession`) stops its turn, restarts its Harness as a root on the next message, and gives the tab its composer.
  - `send_follow_up` skips the target's queue: a running turn takes it as a steer.
  - No lifetime cap on a tree's spawns unless config.json sets one; the depth and 10 spawns a minute still hold. Managers are told to use Leaves.
  - The Delegation settings take effect in Settings → Models: cross-Harness delegation, a model picker per advisory role, and Agents delegate "When asked", a per-turn block for a root that isn't AFK.
  - A sub-agent never asks for the user's attention (ADR 0158): no unread dot, no desktop notification, and it lends its Workspace only Working or Idle. A chat the user talks to shows its dot only once its turn has ended, asked something or failed.
- **Delegation model selection** (ADR 0183). Every delegating Workspace audience consults the role preferences before selecting a model and thinking level, with task-specific reasons for overrides. Native Claude roots may read `list_models`; Codex disables both native multi-agent feature flags when Ensemblr owns delegation. Omitted spawn arguments stay compatible. Agent-proposed branch names apply the configured prefix once; exact user-requested names retain the manual override (ADR 0184).
- **Benchmark.** 50 fake agents each call a read tool once a second. Read dispatch takes under 5 ms at p99, and the app's frame budget holds.

## Done when

- The conformance test passes against `tools-0.2.json`. A policy matrix test covers every op against every audience. The guardrail tests run on a fake clock.
- `just test-live-claude`, `just test-live-codex` and `just test-live-pi` each list tools, call a read tool and answer a questionnaire through the real Harness.
- A token on a command line is impossible: there's a test that inspects the launch arguments.
- `nix develop -c just check` is green for both apps.
- `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-12.md`.
- The questionnaire view went through the `design-taste-frontend` skill, and `just ui-snapshots` covers it at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with Linux and macOS chrome.
- Tests run in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr` or Concierge's state.
- TSC-324 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
