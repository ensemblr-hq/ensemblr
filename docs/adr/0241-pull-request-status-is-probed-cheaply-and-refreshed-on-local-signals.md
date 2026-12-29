# Pull request status is probed cheaply and refreshed on local signals

Amends [ADR 0150](0150-the-changes-and-checks-tabs-follow-ensemblr-0-2s-look.md) and [ADR 0155](0155-a-busy-workspace-shows-it-and-the-pr-band-sits-in-the-title-band.md) on what a followed Checks feed fetches.

The daemon learns a pull request's state only by polling. A refresh runs every 30 seconds while checks run and every 120 seconds otherwise, rounded up to 5 seconds, with two `gh` processes for the whole daemon, each held through a refresh of two to six calls. The user named four delays:

- On an idle pull request, a CI run that finishes or a merge on the web shows up to about two minutes later.
- After the app or the daemon restarts, the status is stale. The daemon doesn't refresh at start, and the first refresh comes one tier later.
- When the base branch moves, a conflict shows late. A moving base triggers nothing, and the forge works out mergeability lazily.
- After a failed CI run, a fix that is pushed keeps showing the failed checks for up to 35 seconds. A push to a branch with an open pull request adds no extra refreshes, and the first refresh after the push still sees the old head.

Making the full refresh faster would spend the rate limit. GitHub allows 5,000 requests an hour, and fifty Workspaces at three calls each every 120 seconds already use most of it. gitlab.com allows less.

## Decision

**Cheap probes run between refreshes, and a full refresh runs only when a probe sees a change.**

- A repository probe asks for the repository's pull requests, most recently updated first, every 15 seconds while any of its Workspaces has a tier. On GitHub it is a conditional request (`If-None-Match` with the last ETag). An unchanged answer (304) doesn't count against GitHub's primary rate limit. On GitLab it asks for merge requests updated since the last probe, which is normally an empty list. A pull request that changed, appeared, merged or closed pokes the Workspace whose branch it is, even one with no remote-tracking ref.
- A checks probe asks about the head commit's checks (GitHub's check suites and combined status, conditionally; GitLab's merge request, whose head pipeline it includes) every 10 seconds while checks run or while the forge still shows the head from before a push.
- The Workspace an active app window shows is probed every 5 seconds.
- Each forge host has a probe budget: 300 requests a minute on GitHub and 75 on a GitLab host. It was 120 on GitLab until 2026-12-29, more than the 100 a minute gitlab.com's Free plan allows. The Issues view's GitLab calls ([ADR 0314](0314-the-issues-view-shows-and-edits-the-forges-issues-through-requests-of-their-own.md)) count against it too, and are never held back. When the probes would pass it, their intervals stretch to fit. When the forge's remaining rate limit falls under 10%, probes pause until its reset.
- The tier refreshes stay as a safety net: 30 seconds while checking, 120 seconds otherwise.

**Local signals refresh at once.**

- A push to a branch with an open pull request marks the Workspace as waiting for its new head. Until the forge reports that head, the pill shows Checking and the previous head's checks are marked as the previous run. The daemon refreshes 3, 8, 15 and 30 seconds after the push.
- When the base branch's remote-tracking ref moves, or a probe sees another pull request merge into it, every open pull request on that base in the Project is refreshed at once and again 5, 15 and 30 seconds later, while the forge recomputes mergeability.
- An agent's pull request command is recognised with any flags before its subcommand, through the forge's API and through MCP tools whose names say so. The refresh follows the command's end (2, 10 and 30 seconds after it), not its start.

**The daemon refreshes after a restart, and a new app connection refreshes what is stale.** At start the daemon refreshes every Workspace that has a tier, 400 ms apart. A newly connected app refreshes every Workspace whose snapshot is more than 60 seconds old, also 400 ms apart.

**Refreshes don't wait behind each other.** Each forge host has four background lanes and two interactive ones. The interactive lanes serve the Workspace on screen, the Refresh button, the merge flow and Mark ready. A lane is held for one CLI call, not a whole refresh, and the calls after `pr view` run side by side. A read call is killed after 45 seconds. A write keeps two minutes.

**The PR band and the Checks tab ask for different things.** The band, which sits in the title band (ADR 0155), needs the snapshot and its checks. Review threads are fetched only while the Checks tab or the review surface is open, and deployments only while the Checks tab is. A client that says nothing about what it wants, such as an older Fleet peer, gets everything as before. The app tells the daemon which Workspace it shows and whether its window is active, and the daemon forgets that when the client disconnects.

These are the targets, for one Workspace with a free lane, as measured from the forge's change:

| What changed | Before | Target |
| --- | --- | --- |
| A check finished | 35 s | 12 s; 7 s on screen |
| Merged or closed on the web, idle pull request | 125 s | 17 s; 7 s on screen |
| A pull request opened by an agent the daemon didn't recognise | 125 s, or never without an upstream | 17 s |
| Status after a daemon restart | 30 to 125 s | 2 s plus 400 ms for each Workspace ahead of it |
| A push after failed checks | the old failure, up to 35 s | Checking at once; new checks 3 to 8 s after the forge has them |
| A conflict after the base moves | up to 125 s | the forge's own recompute plus at most 5 s |

## Considered options

- **Webhooks.** They need an address the forge can reach, which a desktop doesn't have.
- **A shorter tier interval with full refreshes.** At 20 seconds, fifty Workspaces would pass GitHub's hourly limit within the hour.
- **One GraphQL query for every pull request of a repository.** It would make a full refresh cheaper too, but it needs a query of its own per forge and a parser that splits the answer. The probes reach the targets above without it. It stays a follow-up.

## Consequences

- A fresh daemon spends its first refreshes in one burst, spread over the stagger and the lanes.
- ETags live in memory, so the first probe after a restart counts against the rate limit.
- `gh api` has to return a 304 without treating it as an error; the builder pins its behaviour with the fake `gh` and the live test.
- The pill can show Checking for a push the forge never reports. It falls back after `CHECKS_EXPECTED_MS` (3 minutes), as an empty check list does today.
