# Claude Code, Codex and Pi are equal Harnesses in Ensemblr

Amended by ADR 0324: Muse Code is the fourth equal Harness.

Partly superseded by ADR 0141. Ensemblr has no Terminal agents any more: a dock terminal is a shell, a script or a setup run. The rest of this ADR stands. The text below is kept as the record of the earlier decision.

Ensemblr 0.2 had two native agents, Pi over RPC and Claude Code through the TypeScript Agent SDK, and called them agent runtimes. It also called a CLI running as a TUI in a terminal tab a "harness": Claude Code, Codex or Mistral Vibe started with their skip-permission flags. Concierge already drives Claude Code over stream-json, Codex through its app-server (ADR 0087) and Pi over RPC (ADR 0089), and calls each of those a Harness. The shared crates (ADR 0102) keep Concierge's word, so Ensemblr has to give up one of its two.

## Decision

**A Harness is the agent CLI the daemon drives, in both apps.** `ensemblr-claude`, `ensemblr-codex` and `ensemblr-pi` are the drivers, behind the traits in `ensemblr-harness`. In identifiers, docs and the GLOSSARY, Ensemblr says Harness where 0.2 said agent runtime. "Agent runtime" retires.

**What 0.2 called a harness is a Terminal agent.** It is a Harness's own TUI, or another CLI such as Vibe, running in a dock terminal with the workspace's control origin. It has no chat tab, and it names a model when it starts a conversation, as in 0.2.

**Claude Code, Codex and Pi are equals.** None is privileged (Ensemblr 0.2 ADR 0048). Each one gets all of the following, or Ensemblr doesn't ship it as a Harness:

- chat tabs, a model catalogue grouped by provider, and a reasoning ladder;
- resume, and session branches;
- a control origin per session with the chat-tab ops (ADR 0111);
- the role playbook when the session opens, and the preamble on every turn;
- hooks for Plan Mode, AFK and the compute queue, and a path that submits a plan;
- a mapping from Ensemblr's permission modes onto the Harness's own permission requests;
- context-usage events, and a report of the tools it loaded.

A chat stays pinned to the Harness that opened it. The daemon works out the Harness from the model id; the app never states it.

**Codex has four open questions, settled in phases 6 and 12.** How Codex spells an MCP tool's name, so the playbook can name `ensemblr_*` tools the way Codex sees them. Whether Codex has a native sub-agent tool that the `ensemblr` delegation mechanism has to deny. What format Codex wants for a skill. How redaction reaches a Codex session, since 0.2's secret-redact mod exists only for Claude Code. Each answer becomes a line in this ADR's Consequences, or a new ADR if it changes a rule above.

**Ready means at least one Harness works.** Ensemblr 0.2 ADR 0014 blocked the app until Pi passed its checks. Setup now asks for any one of the three, and shows the others as optional.

**Sessions travel between Machines the way Concierge already moves them.** A Claude Code transcript follows ADR 0074, a Codex rollout ADR 0087, and a Pi session ADR 0089. In Ensemblr, the directory a session runs in is the workspace's worktree on each Machine.

**The `ensemblr` skill and the Claude Code mods are written fresh.** The four mods are git-guard, secret-redact, compact-keeper and ticket-context. They do what 0.2's did (ADR 0103), and they are staged into a content-hashed copy and loaded with `--plugin-dir` or the Harness's own equivalent. Nothing is installed into the user's own configuration.

## Considered options

- **Keep "agent runtime" in Ensemblr and "Harness" in Concierge.** Two words for the same trait in the same crate would leak into every identifier that crosses the boundary.
- **Rename Concierge's Harness instead.** Its word is in 96 ADRs and its code; 0.2's meaning lived in one terminal feature.
- **Keep Codex a Terminal agent only.** The user asked for Codex as a full member on 2026-10-23.

## Consequences

- Code and docs written for 0.2 say "runtime" where this repo says Harness. Old docs are read for behaviour only (ADR 0103), so nothing is renamed in them.
- A fourth Harness has to bring the whole list above before it ships.
- Until the Codex questions are settled, a Codex chat may lack redaction. Phase 6 records which of the four it shipped with.
