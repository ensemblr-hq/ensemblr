# Phase 2: Claude driver over stream-json

- Linear: [THE-237](https://linear.app/theswisscheese/issue/THE-237)
- Milestone: M1 Daemon core
- Depends on: [phase 1](phase-01-domain-model-and-ci.md)
- ADRs: 0001, 0004, 0006
- Crate: `concierge-claude`

## Goal

The daemon can start a `claude` process for a Task, read its events as typed
Rust values, answer its permission requests, interrupt it and resume it later.
All of it runs against the CLI the user already has installed and logged in.

## Work

- A small backend trait (start, send a user message, interrupt, set permission
  mode, answer a permission request, stop) with one implementation over the
  CLI. Nothing outside this crate sees stream-json.
- Spawn `claude -p --input-format stream-json --output-format stream-json
  --verbose --include-partial-messages --permission-prompts host
  --permission-prompt-tool stdio`. Without `--permission-prompt-tool stdio`,
  Claude Code 2.1.292 denies a permission prompt itself instead of sending
  it to the host. Give each new Task a UUID with `--session-id` so the
  daemon knows the Claude Code session from the start, and continue one
  with `--resume <id>`. Add `--append-system-prompt`, `--settings` for the
  Access level's rules ([phase 6](phase-06-linux-sandbox.md)), `--add-dir`
  for Folders ([phase 5](phase-05-projects-folders-scratch.md)), and
  `--permission-mode` and `--model` when the daemon picks them.
- Never pass `--bare`, `--safe-mode`, `--setting-sources` or
  `--strict-mcp-config`. Each one narrows what the user's own setup
  contributes. Add a test that fails if any of them shows up in a built
  command line.
- Typed events: system init, assistant and user messages, partial message
  deltas, tool use and tool results, result, control requests and responses.
  Keep unknown event types and fields as raw JSON instead of failing, because
  the protocol drifts between CLI releases.
- Control protocol: initialize, permission requests (`can_use_tool`),
  interrupt, set permission mode. Read it from the TypeScript Agent SDK and
  `claude-agent-sdk-rs`, and note which CLI version each message shape was
  checked against.
- Find `claude` the way the user's login shell would. A systemd user unit
  starts with a minimal `PATH`, and a plain lookup misses Nix profiles,
  `~/.local/bin` and npm prefixes.
- Detect a missing login and return a typed `NotLoggedIn` error that the UIs
  turn into "run `claude /login`". Never read, store or proxy credentials.
- Warm spare: keep one `claude` process started ahead of time for the next
  Chat. The working directory and flags are fixed at spawn, so key spares by
  their spawn settings and start with the default Chat.
- Read the CLI version at startup and warn when it's outside the tested range.
- Tests: recorded stream-json fixtures for every event type, a fake `claude`
  script for process tests, and a live smoke test behind
  `CONCIERGE_LIVE_CLAUDE=1`.

## Done when

- Fixture tests cover every event type the CLI emits for a session with tool
  use, a permission prompt and an interrupt.
- The live smoke test sends a prompt, approves a tool call, interrupts a long
  answer and resumes the session by id, against Claude Code 2.1.29x.
- A user who isn't logged in gets `NotLoggedIn`, not a parse error or a hang.
