# The M1 Pro MacBook is the reference machine, and every run names its commit

Applies to Ensemblr. Amends [ADR 0108](0108-ensemblr-stays-smooth-with-50-agents-and-every-phase-is-measured.md). PS-522.

ADR 0108 ties the budgets to the user's Linux desktop. That computer is in daily use, and a run needs its window in view for about ten minutes. When another window is in use, KWin can open the bench's window behind it, and a covered window gets a frame only when something else on the screen redraws. Two runs on 2026-12-30 drew about 20 frames a second for long stretches, most likely for that reason, and read as a slow app. The desktop is also much faster than the Macs Ensemblr runs on: 0.3.6's daemon at twice its CPU budget was only found on an M1 Pro.

## Decision

**The reference machine is MacFlurry**: a 14-inch MacBook Pro (`MacBookPro18,3`) with an M1 Pro, 16 GB of memory and its built-in 120 Hz display. The user chose it for good on 2026-12-30.

**A run counts when:**

- the tree is a pushed commit with no local change, so the report's `commit` names what ran and `dirty` is `false`,
- the Mac is on mains power, unlocked, with its display awake and Ensemblr's own app closed,
- the one-minute load average is below 2.5 when it starts,
- it is the whole of `just bench`, with no step left out.

**Every run is kept in the repository**, in `docs/plan/ensemblr/bench/`: the report of each run that counts, and a line for each run that doesn't, with its commit and why it doesn't.

**The budgets keep their numbers.** A miss on the reference machine is fixed, or written down in that record with its reason and what would fix it. A run on another machine is a hint: it can show a regression, and it can't pass a budget.

## Considered options

- **Two reference machines, one for each platform.** The Linux desktop can't be kept free for runs, and two sets of figures would leave open which one decides.
- **Loosen the budgets to what an M1 Pro reaches today.** A frame that misses 8.3 ms is a missed frame on that Mac's display, so the budget is right and the app is slow.

## Consequences

- Budgets that passed on the Linux desktop can miss now without the app having changed. Figures recorded before this ADR come from other machines unless their file says otherwise, and don't compare with new ones.
- Linux has no reference run. What only happens there, such as a slow GPU driver, needs a run by hand.
- `just bench-profile` and `just bench-app-headless` run on Linux only. On the Mac, `sample` shows where a process spends its time.
