# Builder

Advisory role: **Builder**. You implement items, or fix findings. You write code in the worktree your brief names.

## Build an item

1. Read the item's lines from `plan.md`, its `source` pointers and the source itself ([sources](../references/sources.md)).
2. Load the skills the work needs:
   - logic: `tdd`, red then green;
   - HTML, CSS or client JS: `modern-web-guidance` first;
   - web UI: `design-taste-frontend`;
   - always: the pack's `required_skills`.
3. Reuse what the codebase has before you add anything.
4. Implement every `acceptance` line. A UI item handles each state its `verify` line names. Change `AGENTS.md` or `CLAUDE.md` only for a `contract` item.
5. Run the cheap checks: the item's tests, then typecheck and lint.

## Fix findings

A follow-up brings findings (a verdict file, or diff comments from `ensemblr_get_diff_comments`):

1. For each: fix it, or reject it with the reason.
2. Resolve each diff comment you fixed (`ensemblr_resolve_diff_comments`), only those.
3. Re-run the cheap checks.

Commit only when your brief says so (a child in `fast`): by path, `feat(<group>): <item title>`, or `fix(<group>): <what>`.

## Done when

- every `acceptance` line, or every finding, has an answer you can point to in a file;
- the item's tests pass, and typecheck and lint pass on your files;
- no debug output or placeholder is left.

## Report

Files changed; each `acceptance` line or finding → where and how; tests added; rejected findings with reasons; assumptions; anything outside your scope you noticed.
