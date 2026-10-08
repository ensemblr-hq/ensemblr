# Phase 4: Daemon, wire protocol, client and CLI

- Linear: [THE-239](https://linear.app/theswisscheese/issue/THE-239)
- Milestone: M1 Daemon core
- Depends on: [phase 2](phase-02-claude-driver.md),
  [phase 3](phase-03-task-history-store.md)
- ADRs: 0001, 0003, 0012, 0013
- Crates: `concierge-protocol`, `concierge-daemon`, `concierge-client`, new
  `concierge-cli`

## Goal

A headless daemon runs Tasks end to end on Linux. Any client can start a Task,
follow it, answer its permission requests and come back to it after a
disconnect. Tasks run at Full access only until
[phase 6](phase-06-linux-sandbox.md) adds the sandbox.

## Work

- A local socket at `$XDG_RUNTIME_DIR/concierge/daemon.sock` inside a 0700
  directory. Check the peer's uid with `SO_PEERCRED` and refuse everyone
  else.
- Wire format: length-prefixed frames, a versioned handshake, request and
  response, and server-pushed subscriptions (one Task's events, the Task
  list). Record the encoding (JSON, or a binary format such as postcard) in a
  new ADR. A client on the wrong protocol version gets a clear error instead
  of a hang.
- Task lifecycle in the daemon: create, send a message, stream events to
  subscribers and to the store, interrupt, pass permission requests to
  clients and apply the answer, Approval mode (Ask, Auto), archive. A crashed
  `claude` puts the Task in an error state. After a daemon restart, a Task
  resumes with `--resume` on its next message.
- A permission request with no client attached waits and raises a desktop
  notification over D-Bus instead of failing. The daemon takes no toolkit
  dependency for this.
- `claude` runs with the login shell's whole environment, not just its
  `PATH`, so an API key, cloud-provider credentials or a proxy exported in
  the user's startup files reach it under systemd too
  ([THE-254](https://linear.app/theswisscheese/issue/THE-254), ADR 0013).
- `tokio` runtime and `tracing` output to the journal.
- A development systemd user unit for the daemon. The packaged unit comes in
  [phase 11](phase-11-linux-packaging.md).
- `concierge-client`: an async API with reconnect, used by the Linux UI, the
  CLI and later `concierge-ffi`.
- New crate `concierge-cli`, a terminal client (`concierge chat`,
  `concierge tasks`, `concierge attach`). It is the test harness until the UI
  exists, and [phase 9](phase-09-automations.md) uses it for the terminal
  Trigger.

## Done when

- `concierge chat "hello"` streams a reply from a daemon running under
  systemd.
- Killing the CLI mid-answer and running `concierge attach` shows the full
  history and the rest of the answer.
- After a daemon restart, the next message continues the same Claude Code
  session.
- Integration tests in `crates/concierge-daemon/tests/` drive the daemon
  through `concierge-client` with the fake `claude` from
  [phase 2](phase-02-claude-driver.md).
