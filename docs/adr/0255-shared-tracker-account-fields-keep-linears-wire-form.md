# Shared Tracker account fields keep Linear's wire form

Amends [ADR 0253](0253-linear-and-kaneo-are-tracker-accounts-behind-one-seam.md).

The second implementation needs to carry a Kaneo account through the same issue
rows, failures, filters and metadata as Linear. Phase 29 neutralized their names,
but several account fields still carry `LinearAccountId`. The metadata aliases
alone cannot represent both trackers.

## Decision

Every shared account field uses `TrackerAccountRef`, including
`TrackerIssue.account`, `AccountFailure.account`, `TrackerFilter.account` and
`IssueMetadata.account`. `IssueAccountId` names that neutral selector. The
numbering container id is opaque text, shared by Linear teams and Kaneo projects.

A Linear account remains a UUID string on the wire, byte for byte. A Kaneo
account uses `{"tracker":"kaneo","account":"<uuid>"}`. Decoding also accepts
a tagged Linear selector. Existing Linear request, response, update and Workspace
event fixtures remain frozen. No credential appears in a selector or synced event.
A synced Kaneo issue names its organization, issue, issue key and project;
it never names the Machine's account.

The protocol version rises from 78 to 79, and the Kaneo additions below (the problem cases, labels, the Setup problems and the due date) all ship in that one step. Kaneo-specific problem cases extend
`TrackerProblem`; Linear's existing variants and their wire tags stay unchanged.

`KaneoConnect` also accepts defaulted credential kind and expiry fields. A normal
key connect uses `api_key` and no expiry; importing `SignInExport::Kaneo` retains
`session` and its expiry instead of treating a copied browser token as an API key.

The pre-Kaneo store decoder rejects a Workspace event with a `kaneo` Tracker tag.
The store skips the unreadable event and removes its folded Workspace. The test
`the_pre_kaneo_decoder_refuses_a_kaneo_workspace_event`, committed before the
variant in `0e0f3927`, passed against the unchanged decoder. Therefore
`EVENT_FORMAT` rises from 3 to 4 with the new variant. An older daemon must refuse
to open the newer store rather than lose that Workspace.

## Consequences

Consumers match on the account's tracker before reaching its implementation.
Linear-only credential and OAuth fields continue to use `LinearAccountId`.
The frozen Linear wire remains compatible; an older peer never receives Kaneo
variants unless it requests them. A release carrying Kaneo events cannot roll
back to a daemon that only reads event format 3.

Release-note text: Kaneo Workspace events raise the event format to 4; older
daemons cannot reopen this store.

## Shared tracker failures

The daemon implementation adds `IntegrationsFailure::Tracker`, carrying the
shared `TrackerProblem`. Instance-address refusal, asset-origin refusal, a paced
sync pause, not-found and invalid-input cases extend that shared enum. Existing
Linear failures and their serialized tags stay unchanged. A spec refusal uses
`TrackerProblem::SpecRefused`; its subscription notice and account health retain
the missing operations and supported floor. This additive path is part of protocol 79 and its recorded fingerprint.

The local Kaneo tables append migration 25, after the store's 24 migrations from phases 21 and 31. A daemon that only understands schema
24 refuses the newer database. Together with event format 4, this prevents rolling
back to a pre-Kaneo daemon after the store has been opened by this release.

## Issue label associations

Protocol 79 adds defaulted issue-detail labels. Empty labels are omitted, keeping
all frozen Linear detail fixtures byte-identical. Kaneo retains associations in
its local metadata cache and returns current labels for detail reads. No new seam
method or local schema migration is required.

Protocol 79 adds the advisory Setup problems `KaneoReconnect` and
`KaneoSpecRefused`. Existing Linear messages and their frozen bytes are unchanged.

## Kaneo due dates in the Issues view

Protocol 79 adds an optional `IssueDetail.due_date`. Kaneo supplies its due date;
Linear leaves it absent. The field defaults to `None` and is omitted when absent,
so every frozen Linear detail remains byte-identical. Deferred descriptions still
load in the daemon's detail read before the app receives its Markdown.
