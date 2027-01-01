# A finished pickup checks for archive before its next interval

Applies to Ensemblr. Amends [ADR 0283](0283-a-hand-over-starts-the-next-pickup-at-once-and-a-finished-pickups-workspace-is-archived.md).

Amended by [ADR 0330](0330-a-steer-lets-a-finished-pickups-workspace-go-and-the-log-names-what-keeps-one.md): only a prompt that started another turn rules the check out.

A triage Session can finish hours before its block next runs. Its Workspace should leave the Board shortly after it finishes, when the tracker and every archive guard allow it.

## Decision

**A pickup's own block runs once to check for archive after its Session stops working without failing**, when no turn is left open in any Session of its Workspace, a sub-agent's included. A Workspace that can never be archived this way gets no check: one with a pull or merge request on record, or with a second prompt. The next tick runs the check after any due runs and hand-over. It fetches, reads the trackers and records a report through the ordinary run path, under the same approval and Machine checks. It starts no Workspace or Session and asks for no model. A regular run begun since the Session ended already supplies the check.

**The block keeps its interval.** The check records the existing last-fired time again, even if its fetch fails. New marked issues wait for the regular interval. The check reports only the issues a Workspace holds, as taken. An issue no Workspace holds says nothing about one that is done, and naming them would let more than 50 waiting issues keep a finished Workspace. The run's reason is a code, which the app words in every language: it is an archive check, and new issues wait for the interval. The Environment's active-Session limit neither prevents the read nor gains a Session from it.

**The newest run consumes the latest end in the Workspace.** A failed read or a notice keeps the Workspace, and the check is not retried at every tick. Another turn can earn another check; a daemon restart knows no old turn ends, so the interval decides. The check creates no Session that could bring another block forward. All of ADR 0283's tracker, answer, activity, ownership, git and archive guards remain in force.

History gains an ordinary interval run with the archive-check explanation. It takes one of the block's 50 retained runs; the newest run is retained, so pruning old runs cannot rearm the check. The block's last-fired and next-due times stay put, while its latest run and report show the check. Archive is decided at the following tick, normally within two ticks plus the tracker's answer; a Project already running waits for that run.

## Considered options

- Bring the whole pickup forward: newly marked issues would make another Workspace early and move the block's interval.
- Ask each finished Workspace's tracker separately: this duplicates the run's read and report and would need a separate record to consume the check.

## Limits

A report names at most 50 held issues, and one that leaves some out keeps the Workspace. No new message, store migration or setting is needed: the code goes in the run's existing reason. Concierge has no Issue pickup.
