# Claude Code submits Ensemblr plans through the control tool

Amended by [ADR 0294](0294-plan-mode-requires-a-connected-ensemblr-plan-tool.md): planning requires a connected Ensemblr plan tool. Amended by [ADR 0321](0321-the-daemon-takes-a-claude-code-plan-only-from-a-call-its-gate-passed.md): the daemon takes a plan only from a call its gate passed.

## Context

ADR 0121 puts Plan Mode in the daemon. Claude Code still uses its default permission mode. In six live Sessions on Claude Code 2.1.332, four native `ExitPlanMode` calls returned “You are not in plan mode.” Two included a plan and two omitted it. None of the four calls submitted a plan through the daemon's gate. All four calls to Ensemblr's `exit_plan_mode` submitted a plan. Two Sessions ended without a submitted plan. These observations cover 2.1.332.

## Decision

When Ensemblr wires the control server and lists `exit_plan_mode` for a Claude Code Session, it hides `EnterPlanMode` and `ExitPlanMode` with one `--disallowed-tools` argument. That argument also carries any native subagent restrictions. Start, resume and branch use the same launch decision. Concierge keeps its existing arguments.

Every planning root is told to use Ensemblr's control tool. When it lacks the tool, it should put the whole plan in its final message. The reply appears in the timeline. The Session returns to idle in Plan Mode without a review bar. A launch without the control tool keeps the native tools, and the gate still handles a native request that reaches it. Older Claude Code versions may still submit through that path.

## Follow-up

Requiring a wired plan tool before enabling or continuing Plan Mode would make the degraded case explicit. That changes when the mode is available and needs a new failure, translations and UI work. Track it separately from this release.
