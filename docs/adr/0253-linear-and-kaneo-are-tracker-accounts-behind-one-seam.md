# Linear and Kaneo are Tracker accounts behind one seam

Amended by [ADR 0255](0255-shared-tracker-account-fields-keep-linears-wire-form.md) for shared account fields and wire compatibility. Amended by [ADR 0300](0300-a-merge-closes-the-issues-its-closing-lines-name.md): the seam also finds the issues a closing line names. Amended by [ADR 0308](0308-triage-closes-an-issue-that-needs-no-work.md): triage may cancel an untouched issue. Amended by [ADR 0313](0313-the-issues-view-shows-and-edits-the-forges-issues-through-requests-of-their-own.md): the Issues view shows the forges' issues too.

Amends [ADR 0111](0111-the-control-layer-moves-into-the-daemon-and-keeps-its-tools-origins-and-guardrails.md) for the agent tools and [ADR 0238](0238-refresh-linear-while-it-is-visible.md) for the view it refreshes.

The user wants Kaneo at parity with Linear: accounts, the Backlog, Workspaces created from an issue, close-out, `#` links, the agent tools and their directive, Setup, the wizard, the CLI and the in-app view. ADR 0254 says how Kaneo is reached. Linear today runs through every layer as its own path, about 12k lines without tests across `ensemblr-linear`, the daemon, the protocol, the client, the CLI and the app. Only two seams are traits: close-out's `LinkedIssueCloser`, and the control port's `Backend`, which speaks Linear's words (organizations, teams, workflow-state types). GitHub and GitLab issues reach the Backlog through shared enums and their forge's CLI, and have no accounts, cache, view, tools or directive.

## Decision

**Linear and Kaneo are Tracker accounts behind one seam in the daemon.** The seam covers what a Tracker account has and a forge doesn't: accounts per Environment and their credentials, the cache and its sync, issue reads and search, metadata (the teams or Kaneo projects that number issues, states, labels, people), comments, create and update, close-out, the agent directive and the Setup check. It speaks Ensemblr's words. An issue's state is one of core's issue states, which the Board's marks already share (ADR 0148). The team or Kaneo project that numbers an issue is its container, and the Linear organization or Kaneo organization is its owner. Each tracker's client crate (`ensemblr-linear`, and a new `ensemblr-kaneo`) stays a mechanism (ADR 0104), and the rules live once in the daemon.

**Phase 29 moves Linear onto the seam before Kaneo exists.** Linear behaves as before; only the view changes, as below. Linear's fake server and its tests guard the move, so a regression shows up before Kaneo lands. Phase 30 adds Kaneo as the seam's second implementation.

**The Linear view becomes the Issues view.** One view shows the issues of every Tracker account, filtered by account the way the Board's toolbar filters by source. A filter a tracker can't serve is hidden for its accounts: Kaneo's issue list, for one, can't filter by label.

**Agent tools keep one set of names per tracker.** The `ensemblr_linear_*` tools keep 0.2's names (ADR 0111). Kaneo gets six `ensemblr_kaneo_*` tools with the same verbs and guardrails: list before create, never move an issue to a completed or canceled state, no writes in Plan Mode, only reads and comments at depth 2. Both sets call the seam, so each guardrail is written once.

**The forges stay outside the seam.** GitHub and GitLab issues keep coming through `gh` and `glab` (ADR 0239). They share the Backlog's enums with Tracker accounts, not the seam.

## Considered options

- **Copy Linear's path for Kaneo.** The fastest start, and Linear stays untouched, but it adds about 12k lines that drift apart, every fix has to land twice, and a third tracker would copy it again.
- **Share the daemon seam, keep a Kaneo view beside the Linear view.** Linear's UI would stay as it is. The cost is a second place to look and two views to keep in step.
- **One tracker-neutral tool set (`ensemblr_issues_*`).** Fewer tools in an agent's context, but it changes the tool contract Linear has had since 0.2.

## Consequences

- Another tracker (Jira, Plane) is an implementation of the seam plus its enum variants.
- Close-out dispatches by tracker through the seam. Today `closer()` in `apps/ensemblr/crates/ensemblr-daemon/src/review/merge.rs` hands everything that isn't GitHub or GitLab to Linear's closer, which ignores what isn't a Linear issue.
- The Issues view's entry point and title replace the Linear view's, in all eleven languages (ADR 0212).
