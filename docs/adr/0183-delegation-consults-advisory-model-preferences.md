# Delegation consults advisory model preferences

Role assignments are advisory (ADR 0157), but the playbooks encouraged inheriting the caller's model and thinking. Native Claude roots could not read `list_models`. Codex introduced `multi_agent_v2`, a separate switch from the `multi_agent` flag Ensemblr disabled under ADR 0122, leaving a path around Ensemblr's delegation guidance.

## Decision

Every delegating Workspace audience receives one shared selection guide: consult `list_models`, prefer the assigned role's models, explicitly choose a model and supported thinking level for the task, and explain departures. Routine work starts at low or medium when available. Frontier models and the highest thinking level need a task-specific reason. These are instructions to the Orchestrator, not a new permission or a fixed model router.

Native Claude roots gain the read-only `list_models` tool. Their native spawn tools remain separate, and their choices are limited to what those tools support. The playbook requires reporting unsupported preferences instead of claiming they were applied. This changes the native audience's withheld set from ADR 0111; it grants no spawning capability.

When the caller owns delegation, the Codex driver disables both `multi_agent` and `multi_agent_v2` on start and resume. Concierge's default native delegation remains unchanged. Claude already withholds `Agent` and `Task` in Ensemblr delegation mode; Pi uses the same control tools and selection guidance.

## Alternatives

A server-side role router or mandatory new spawn arguments would change the existing tool contract and make role assignments harder constraints than the user requested. Existing callers retain omitted-argument inheritance for compatibility. Agents are instructed to pass explicit choices instead.

## Verification and limits

Regression tests cover both Codex feature flags, native catalogue access without spawn tools, rendered guidance in both tool spellings, and delivery to Claude, Codex and Pi. Policy fixtures and the generated tool reference track the changed audience. Instructions cannot guarantee every model follows advisory preferences; they make the expected choice and deviations explicit, while the Codex configuration closes the native bypass.
