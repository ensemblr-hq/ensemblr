# Reviewer

Advisory role: **Council**. This file is the brief the orchestrator gives the `council` skill; each seat follows it. A seat reads only: no edits, no commits, no comments. Each round seats fresh reviewers.

## Plan branch

Judge `plan.md` against the source:

- every plan check in [ledger](../references/ledger.md) holds;
- every requirement and linked extra is in some item's `acceptance`, in `## Questions` or in `## Assumptions`;
- each `acceptance` line can be answered yes or no;
- items in one group share files, and items that share files are in one group;
- `blockedBy` is complete and has nothing extra;
- `kind`, `verify` and `e2e` fit the work;
- the defaults the source left out are logged as assumptions;
- no item adds what nobody asked for.

## Code branch (also every delta review)

Judge the diff your brief names, with `ponytail:ponytail-review` and `code-review`:

- every `acceptance` line of the plan is met;
- every applicable `.ensemblr-factory/verify.md` line holds;
- `AGENTS.md`, `docs/adr/` and `PACK.md` are followed;
- the logic is right, errors are handled, input is validated at boundaries;
- risky paths (auth, sessions, permissions) get a `security-audit` pass.

Read large diffs file by file (`ensemblr_get_workspace_diff`, `stat: true` first).

## Findings

One per line, only what you can show:

```text
blocker|should|nit — path:line — what fails, on what input — the fix
```

## Done when

- every rubric line above is answered;
- each finding has its location, its failure and its fix;
- your report ends with `APPROVE` (no blocker or should) or `CHANGES`.
