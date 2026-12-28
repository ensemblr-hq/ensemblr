# Triage closes an issue that needs no work

Applies to Ensemblr. Amends ADR 0284, ADR 0111 and ADR 0253. Concierge has no factory or Issue pickup.

## Decision

`/factory:maintain explore` may close an untouched issue as canceled or duplicate when triage finds nothing left to build, a rejected request or an issue that already covers it. It comments first with the evidence. It never completes an issue; `implement` closes nothing.

The tracker port permits this exception only for a root Session opened by the user or by an Issue pickup, whose latest `/factory:maintain` prompt selects `explore`. It reads the prompt from the timeline, so a restart preserves the decision. Peers, reviews, sub-agents, terminal callers, Concierge and command automations receive no exception. An agent cannot send the explore command to an existing root to grant that root closing rights. The current issue must still be backlog, triage or unstarted. Unknown states fail closed, and completed states remain refused.

A duplicate names its original with `duplicateOf`, by id or key in the same account. The original can't be the issue itself, a canceled issue or another duplicate. The relation is written before the state. If the move fails after linking, the reply says which part succeeded. A retry reuses an existing relation.

Linear uses a duplicate relation and the team's duplicate state, falling back to canceled when there is no duplicate state. Kaneo uses a related relation and a Duplicate or Canceled column. Its canceled, cancelled and duplicate slugs count as canceled even when marked final; merge completion skips them. Without a suitable column, triage parks the issue instead. It never archives an issue. A custom Kaneo column whose slug has the word `triage` (`Needs triage`, say) counts as untouched, and work never starts in it.

GitHub and GitLab closing remains an instruction in the skill, using their own CLIs. There is no new shell restriction. Closing approves no code, so an outside author's issue may close too.

## Alternatives

A daemon cache recording whether a Session commented first would forget on restart and force another comment. The skill already requires a comment; the daemon enforces the tracker port restrictions without that cache.

Leaving every obsolete issue parked makes the same work return to triage. Allowing every agent to close issues would let implementation discard work somebody has started.

## Consequences

The user reopens an incorrectly closed issue and sets the explore marker to triage it again. No store version or Bridge field changes. Live tracker behaviour is checked manually on scratch issues: automated tests use fakes only.
