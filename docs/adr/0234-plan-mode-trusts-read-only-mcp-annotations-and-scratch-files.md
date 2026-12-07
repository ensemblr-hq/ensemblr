# Plan Mode trusts read-only MCP annotations and scratch files

## Context

ADR 0121 makes the daemon's gate the only enforcer of Plan Mode, and ADR 0109 runs the same classifier on every call while a Workspace is Read only. The gate refused every MCP tool missing from the user's trust list (`app.providers.claudeReadOnlyTools`) and every file write. That blocked research a plan needs: SearXNG's page read and context-mode's search, which their servers annotate read-only, lookups in Firecrawl and Context7, and context-mode's `ctx_execute` running `git log`. Planning agents also had nowhere to keep notes, though `.context/` is the Workspace's scratch folder and git ignores it.

## Decision

While classifying, an MCP tool of a Claude Code Session passes when its server annotates it `readOnly` and not `destructive`, which is what Claude Code's own plan mode trusts. The daemon reads the annotations from each MCP status report (`connectors::after_init`) and keeps them in the gate's facts for that Session. The trust list still clears a tool the annotation doesn't. Codex keeps Q14's empty list, and Pi reports no annotations.

context-mode's `ctx_execute` and `ctx_batch`, on a server whose name holds `context-mode`, are judged by the code they run, whatever the trust list says. Shell code passes only when the read-only shell classifier passes every command line; code in another language is refused. `ctx_index` stays refused unless the user trusts it.

In Plan Mode, and never while the Workspace is Read only, `Write`, `Edit`, `MultiEdit` and `NotebookEdit` may write a file under the Session's `.context/`, or under the root worktree's from a Child worktree (ADR 0207). Writes to `.context/plans/`, which holds the plans the user reviews, are refused in any case, and so are moves. A case-insensitive disk such as macOS's opens `PLANS` and `planſ` as that folder, so a first name under `.context/` that isn't plain ASCII is refused too. The gate reads the path as written. Before passing the call, the daemon resolves it on disk, so a link inside `.context/` can't lead out. A shell command that writes stays refused, `.context/` included.

## Consequences

A server that annotates a writing tool as read-only can write while Plan Mode is on. The user installed that server, and can still set its Connector to Ask first or Off. A tool whose server doesn't annotate it still needs the trust list; Firecrawl's and Context7's annotations weren't checked. Approve and Hand off keep reading the plan's file from `.context/plans/`, which no planning agent can write.
