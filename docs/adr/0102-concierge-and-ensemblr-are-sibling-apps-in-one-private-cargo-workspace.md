# Concierge and Ensemblr are sibling apps in one private Cargo workspace

> Amended by ADR 0181: Concierge's crates are Apache-2.0 too, the whole repository goes public at launch, and the dependency rules stay so that Concierge installs and runs without Ensemblr.

Ensemblr is being rebuilt in Rust and GPUI (TSC-312). Concierge already has a headless daemon, a thin GPUI client, Harness drivers for Claude Code, Codex and Pi, a sandbox, an event log and a Sync server. Ensemblr needs most of those mechanisms. GPUI Kit is pinned to an exact version (ADR 0015), and both apps have to move that pin together, which two repositories would do only by hand. Ensemblr is the flagship product, so the repository and the shared crates carry its name. Concierge stays private.

## Decision

**One Cargo workspace holds both apps and the crates they share.** Shared crates live in `crates/` and are named `ensemblr-*`. Ensemblr's own crates live in `apps/ensemblr/crates/`, Concierge's in `apps/concierge/crates/`. Each app has the same set of its own: `<app>-core` for the domain model, then `-protocol`, `-client`, `-daemon`, `-app` and `-cli`. Concierge's own crates keep the `concierge-` prefix, so a later rename of Concierge touches only them. There is one lockfile and one GPUI Kit pin.

**The restructure happens in place, in the concierge repository.** It is done on the branch `psoldunov/the-new-ensemblr`, with `git mv`, so every file keeps its history. The repository moves to `ensemblr-hq/ensemblr-next` later and stays private. The public `ensemblr-hq/ensemblr` keeps shipping the Electron app, untouched, until the new app replaces it.

**Each crate's `license` field says which side it is on.** Crates in `crates/` and `apps/ensemblr/crates/` are `Apache-2.0`. Crates in `apps/concierge/crates/` are `LicenseRef-Proprietary`.

**`just check` refuses a public crate that depends on a private one.** A check reads `cargo metadata` and fails, naming both crates, when anything in `crates/` or `apps/ensemblr/crates/` depends on a `concierge-*` crate, directly or through a dev or build dependency. This keeps the public part separable at any commit.

**Concierge's crates are split by what they use.**

| Today | Becomes | Work |
| --- | --- | --- |
| part of `concierge-core` | `ensemblr-base` | New crate with `SessionId`, `Model`, `ThinkingLevel`, `ConnectorSetting`, `MachineId`, `AccountId`, `EmailAddress`, `AccessLevel`, `Grant` and `Harness`. Tasks, Automations and Projects stay in `concierge-core`. |
| `concierge-harness`, `-claude`, `-codex`, `-pi` | `ensemblr-harness`, `-claude`, `-codex`, `-pi` | Rename only |
| `concierge-sandbox`, `concierge-dictation` | `ensemblr-sandbox`, `ensemblr-dictation` | Rename only |
| `concierge-event`, `-sync`, `-server` | `ensemblr-event`, `-sync`, `-server` | Made generic first: they are keyed on `TaskId` and `AutomationId` today |
| `concierge-store` | stays Concierge's | Its tables are Task history |
| theme and components in `concierge-app` | `ensemblr-ui` | Extracted |

**Decisions and plans share the repository's places.** One ADR sequence in `docs/adr/` covers both apps and the shared crates. Concierge's plan stays in `docs/plan/`; Ensemblr's is in `docs/plan/ensemblr/`. `GLOSSARY.md` at the root holds the shared terms and Concierge's, and `apps/ensemblr/GLOSSARY.md` holds Ensemblr's.

## Considered options

- **A new repository, with Concierge's history merged into it.** That gives the same result with an extra rewrite of history, for nothing the move in place doesn't give.
- **Three repositories: a core and one per app.** Each app would depend on the core by git revision, and the GPUI Kit pin would have to be coordinated by hand on every bump.
- **Neutral names for the shared crates.** That would be a third brand, next to the two products, for crates nobody installs on their own.
- **Moving Concierge's docs under `apps/concierge/docs/`.** Links in about a hundred files would break, and ADRs are cited by number anyway.

## Consequences

- Concierge's `just check` has to stay green through every commit of the restructure. A rename that breaks a Concierge test isn't finished.
- `concierge-core` keeps only what is Concierge's own, so Ensemblr's domain model never depends on Tasks.
- At launch, either the public crates are exported from the private repository, which stays the source of truth, or Concierge moves to a private repository of its own and depends on them. That choice waits until then.
- The shared crates go public under Apache-2.0 at launch. That includes the Harness drivers, the sandbox, and the sync engine and server.
