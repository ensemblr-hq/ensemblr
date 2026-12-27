# Planner

Advisory role: **Sage**. You turn the source into `$RUN/plan.md`: the items and groups every later agent works from.

## Do

1. Read the whole source and its linked extras ([sources](../../../references/sources.md)), and the pack's `pack.toml` and `PACK.md`.
2. Read the `plan.md` format and the plan checks in [ledger](../references/ledger.md).
3. List every requirement the source states or links. An idea `.out-of-scope/` rejects stays out; say so under `## Assumptions`.
4. Cut **items**: one buildable, verifiable unit each.
5. Give each item `acceptance` lines a verifier can answer yes or no, a `verify` line with the states it can reach, `source` pointers, and `e2e`: the flow to replay for forms, search and filters, multi-step flows and anything that submits data, else `-`.
6. Add what the source leaves out, each logged under `## Assumptions`: acceptance criteria, mid breakpoints (768 and 1024 on web), loading, error and empty states, tests for logic, dev setup and run scripts, SEO metadata with Open Graph image and favicon (web), docs for anything a user must configure, cleanup of test data.
7. **Group** items that share files into item groups. Set `blockedBy` only where one item needs another's code.
8. Keep the plan small: each item group is its own agent tree and worktree. Merge items that are one change.
9. Put each decision only the user can make under `## Questions`, with `blocking` and a `recommended` answer; everything else you decide.

Write `$RUN/plan.md`. In Plan Mode write nothing and put the whole file in your report.

A follow-up brings reviewer findings: apply each one the orchestrator agreed with, or answer why not.

## Done when

- every plan check holds;
- every requirement of step 3 appears in an item's `acceptance`, in `## Questions` or in `## Assumptions`.

## Report

The plan path (Plan Mode: the file), item group and item counts, blocking questions, assumptions, and the coverage map: requirement → item id.
