# Assumptions

Decisions the work made without asking the user, recorded here for them to review. Add one entry each time the plan, the ADRs or the docs don't settle something and you choose for yourself. Write the choice down, then keep going instead of waiting.

A choice that is bigger than one phase gets an ADR, numbered from 0117, before any code depends on it. In this file, link that ADR rather than repeating it. That covers anything that changes a contract, a crate boundary, a performance budget or what the user sees across several views.

## How to write an entry

Each entry gets these fields:

- **Date:** the date and time.
- **Phase:** the phase number and its TSC id.
- **Decision:** what was chosen, in one or two sentences.
- **Why:** what was unclear, and why this option won over the others.
- **How to undo:** the files, crates or commits to change, and how much work that is.
- **ADR:** the number, if one was written.

## Entries

Newest first.

### 2026-10-23 21:45 · Plan (TSC-312)
- **Decision:** The plan's ADRs are renumbered from 0097–0111 to 0102–0116 (old number plus 5), and new ADRs start at 0117 instead of 0112. Every reference in the plan, the ADRs and `apps/ensemblr/GLOSSARY.md` moved with them.
- **Why:** master already had ADRs 0097–0101 (Accounts, encryption, Aliases, Storage) when the plan was committed. Two ADRs per number would make citations such as `concierge-crypto (ADR 0098)` in `AGENTS.md` ambiguous. Mapping: 0097→0102 sibling apps, 0098→0103 clean room, 0099→0104 mechanisms and policy, 0100→0105 thin client, 0101→0106 isolation, 0102→0107 0.2's files keep working, 0103→0108 performance, 0104→0109 no sandbox, 0105→0110 equal Harnesses, 0106→0111 control layer, 0107→0112 Concierge Bridge, 0108→0113 Workspace sync, 0109→0114 terminals, 0110→0115 English first, 0111→0116 UI.
- **How to undo:** rename the 15 files back and subtract 5 in the plan files. Ten minutes, but master's 0097–0101 would collide again.
- **ADR:** none.

### 2026-10-23 21:45 · Plan (TSC-312)
- **Decision:** The work runs on the branch `psoldunov/the-new-ensemblr`, not `psoldunov/tsc-312-build-the-new-ensemblr-in-rust-and-gpui` as ADR 0102 first said. ADR 0102 now names the branch the workspace is on.
- **Why:** Ensemblr names a workspace's branch once, from the work's title, and renaming it behind the app leaves the workspace pointing at a branch that no longer exists.
- **How to undo:** nothing depends on the name. Rename the branch from Ensemblr if wanted.
- **ADR:** none.

<!-- Example:
### 2026-10-24 02:40 · Phase 4 (TSC-316)
- **Decision:** Projects registered with "Open project" stay where they are and are not cloned into `~/Ensemblr-next/repos/`.
- **Why:** guide 03 describes it that way for 0.2; cloning would duplicate large repos.
- **How to undo:** `ensemblr-daemon` project registration, about an hour.
- **ADR:** none.
-->
