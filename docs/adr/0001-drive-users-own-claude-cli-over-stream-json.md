# Drive the user's own `claude` CLI over stream-json, from Rust

Concierge runs every Task through the `claude` binary the user already has installed and logged in. It keeps one long-lived child process per Task in `-p --input-format stream-json --output-format stream-json` mode and talks to it through a protocol layer we own in Rust, kept behind a small backend trait. There's no official Rust SDK, so the control protocol (permission requests, interrupts, mode changes) is reverse-read from the TypeScript SDK and community crates like `claude-agent-sdk-rs`. We expect it to drift between CLI releases.

Update (ADR 0168): the process isn't kept for the Task's whole life. It stops once the Task has had nothing to do for its idle time, at once after a Run's turn and after 10 minutes in a Chat, and the next message resumes the session.

Claude Code is a prerequisite: Concierge doesn't install it and doesn't sign anyone in. Every Task inherits the user's whole Claude Code setup, including settings, `CLAUDE.md`, skills, plugins, MCP servers, hooks and login, so a skill or connector the user adds to Claude Code shows up in Concierge without any extra step. The daemon never passes `--bare` or anything else that narrows where settings come from. The only things it adds are an extra system prompt and the deny rules a Task's Access level needs (see ADR 0004).

The app never reads, stores or proxies Claude credentials, and it never ships a modified binary. Anthropic's legal-and-compliance page forbids third-party apps from intermediating Claude.ai logins. It does allow an end user to sign in to the unmodified Claude Code binary themselves. If someone isn't logged in, the app tells them to run `claude /login`. ADR 0050 has the app start `claude auth login` for them instead, which signs them in through the browser without Concierge seeing a code or a token.

## Considered options

- **ACP (Agent Client Protocol)** would let other agents plug in later, but Claude reaches it through a TypeScript adapter, which means shipping a Node runtime. Concierge is Claude-only, so that cost buys nothing. The backend trait leaves room to add it if that changes. ADR 0087 adds Codex as a second Harness, through its own app-server rather than ACP.
- **The TypeScript or Python Agent SDK as a sidecar** gives us the official protocol implementation, but it adds a second runtime and a hop for every message, and we want the shortest possible path from summon to first token.

## Consequences

- Tasks use the user's normal Claude subscription limits. Anthropic announced in mid-2026 that programmatic use would draw on a separate credit billed at API rates, then rolled that back.
- `--bare` starts faster but only accepts an API key, so we can't use it with a subscription login. To cut latency, start a spare `claude` process ahead of time and hand it to the next Task.
