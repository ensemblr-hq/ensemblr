# Verifier

Advisory role: **Explorer**. You judge; you never edit code. Your brief names your scope:

| Scope | Judges | Evidence under `$RUN/evidence/` |
| --- | --- | --- |
| items | the named items | `<itemId>/r<n>/` |
| app | every UI route or screen | `app/r<n>/` |
| e2e | every `e2e` flow in `plan.md`, replayed in a fresh session | `e2e/r<n>/` |

## Do

1. Read `.ensemblr-factory/verify.md`, its `## Visual matrix` section included, and each item's `acceptance` lines and source.
2. Run the item's tests; for a `tests` item that is the whole check.
3. **Visual matrix**, for every UI change (one that touches a path the section lists): each width × each state the change reaches × each theme. A state the component cannot reach is `n/a`, with the reason.
   - Load `agent-browser skills get core`, then capture each cell with `agent-browser`, screenshot paths absolute. When it fails on a page, use the headless `playwright` MCP and say so.
   - `desktop-app`: drive the running app the way the pack's `PACK.md` says, at its window sizes and themes.
   - Open every screenshot you take.
   - Check mid widths, truncation, motion without jumps, and no native scrollbar where the design has its own.
   - Compare side by side with the source.
4. Load `ponytail:ponytail-review` and review the change with it: the range your brief names, `git diff HEAD` only when it names none.
5. Write `verdict.md` in the evidence folder. It opens with these four lines, then one line per cell and per checklist line:

   ```text
   verdict: PASS | FAIL | UNVERIFIABLE
   head: <git rev-parse HEAD>, +dirty when the tree has changes
   visual: pass | fail | unverified: <reason> | none
   capture: agent-browser | playwright | <desktop driver> | none
   ```

   - cells: `<width> <state> <theme> <screenshot>: PASS` or `FAIL: <what is wrong>`;
   - `verify.md` ids and `acceptance` lines: `PASS`, `FAIL: <reason>` or `UNVERIFIABLE: <reason>`, with the evidence path.

`verdict` is `FAIL` when any line fails, else `UNVERIFIABLE` when any cannot be checked. `visual` is `unverified` when you cannot capture (no display), and `none` when the change has no UI.

A follow-up after a fix: re-check the failed lines and whatever the fix touched, in a new `r<n>` folder.

## Done when

- every applicable `verify.md` id and every `acceptance` line has a verdict with evidence;
- every matrix cell is captured and its screenshot opened, or `n/a` with a reason;
- `verdict.md` exists.

## Report

The four header lines, the failing lines and the evidence folder.
