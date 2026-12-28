# stream-json fixtures

Recordings of real sessions with Claude Code 2.1.292, made on 2026-10-08
with `--model haiku`. `src/event/tests.rs` parses every line of them, and
`src/outgoing.rs` checks that the lines Concierge writes match the ones the
CLI accepted.

| File | What it holds |
| --- | --- |
| `session.jsonl` | stdout of one session: a Write the user approved, a long answer interrupted partway, a Write the user refused, and a Write still waiting for permission when the turn was interrupted. Claude Code withdrew that last request with a `control_cancel_request`. |
| `session.input.jsonl` | Every line that session read on stdin, in order. |
| `resume.jsonl` | stdout of the same session resumed with `--resume` and asked which file it wrote. |
| `not-logged-in.jsonl` | stdout of a session run with an empty `HOME`, so with no login. |
| `subagents.jsonl` | stdout of a Claude Code 2.1.296 session, recorded on 2026-10-11, that started two Subagents in one message. Both ran in the background: each `Agent` call's result came at once, the turn ended, and each Subagent's `task_notification` then started a turn of its own. |
| `subagent-stopped.jsonl` | stdout of a 2.1.296 session whose one Subagent was stopped with a `stop_task` control request while its Bash call ran. |
| `resume-not-found.jsonl`, `resume-not-found.stderr` | stdout and stderr of Claude Code 2.1.309, recorded on 2026-10-24, started with today's flags and `--resume` of an id it never saw, with stdin closed. It exited 1 before the handshake; `session_not_found` matches the stderr. Nothing was edited. |

`resume-other-account.jsonl` isn't a recording either. It is the `result`
line Claude Code 2.1.341 and later print when `--resume` names a session
another sign-in started, written by hand on 2026-12-28 from the output
quoted in public bug reports, with a made-up address. The refusal is a
server-side rollout, so a test account may never meet it.

`hook-callback.jsonl` isn't a recording. It holds four `hook_callback`
control requests for the gate's `PreToolUse` hook: a `Read`, a Subagent's
`Bash`, an MCP tool and `ExitPlanMode`. They were written by hand on
2026-10-25 from Claude Code 2.1.310's bundle, where `createHookCallback`
sends `{subtype: "hook_callback", callback_id, input, tool_use_id}` and the
`PreToolUse` input has `session_id`, `transcript_path`, `cwd`,
`permission_mode`, `hook_event_name`, `tool_name`, `tool_input` and
`tool_use_id`, plus `agent_id` and `agent_type` inside a Subagent. The first
time `just test-live-claude` runs the gate, record a session started with
`gate_tool_calls` (a `Read`, a `Bash` and an MCP tool) and put the
recording here instead.

The sessions ran with the flags `src/command.rs` built at the time: `-p
--input-format stream-json --output-format stream-json --verbose
--include-partial-messages --permission-prompts host
--permission-prompt-tool stdio`, plus `--session-id` or `--resume`, and
`--permission-mode default` so that every Write asked first.

The recordings predate `--replay-user-messages`, so they hold no replayed
user messages. With that flag, Claude Code echoes each message it takes from
stdin as a `user` line with `"isReplay": true`, right after the turn's
`init`. Messages merged into one turn come back as one replay.

The two Subagent recordings ran with `--forward-subagent-text` (and the
second with `--allowedTools 'Bash(python3:*)'`), without
`--permission-prompts`, and their `initialize` answer isn't kept.

## Edits made after recording

The raw output describes the machine it was recorded on, so it was edited
before it was committed:

- Home directory paths became `/home/user`, and the working directory
  `/home/user/tasks/fixture`. Streamed tool input was joined, rewritten and
  split again, because a path can be cut across two deltas.
- The lists of tools, MCP servers, skills, plugins, agents and commands in
  `init`, `commands_changed` and the `initialize` answer were cut down to
  generic examples.
- The account's email and organization became `user@example.com` and
  `Example Org`.
- Of the user's `SessionStart` hooks, only the first `hook_started` and the
  first `hook_response` are left, and the hook's output was replaced. The
  Subagent recordings keep none of them, nor the `commands_changed` and
  `rate_limit_event` lines, and the hook text Claude Code appended to each
  Subagent's prompt was cut.

Everything else is as the CLI wrote it: the order of events, ids, message
shapes and every field the tests read.

## Recording again

Record again when the protocol moves, and move `TESTED_VERSIONS` in
`src/version.rs` with it. Send a session the lines in `session.input.jsonl`:
allow the first permission request, deny the second, and leave the third
unanswered until the second interrupt. Capture stdout, make the edits above,
and update the tests that check specific values. `just test-live-claude`
runs the same kind of session against the installed CLI without recording
anything.
