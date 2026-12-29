# Phase 35: GitHub and GitLab issues in the Issues view

- Linear: [PS-514](https://linear.app/soldunov-dev/issue/PS-514)
- Depends on: [phase 28](phase-28-gitlab.md), [phase 29](phase-29-tracker-seam.md)
- ADRs: 0314, which amends 0253, 0263 and 0238; 0271
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-daemon`, `ensemblr-app`
- Protocol: version 103. `EVENT_FORMAT` and the store's `user_version`: unchanged.

## Goal

The Issues view lists the open issues of every Project's GitHub or GitLab repository, assigned or not, beside Linear's and Kaneo's. The user can search them, closed ones included, open one, edit its title, description, state and assignees, and start a Workspace from it. No Linear or Kaneo account is needed.

## What each part does

- **The contract.** `ForgeIssues`, `SearchForgeIssues`, `ForgeIssue` and `UpdateForgeIssue`. Forge rows have no account. `SourceRequest::Issue.assigned_ok`, the issue's page and id on `WorkspaceSummary`, and `BlobPlace::ForgeAsset` for pictures.
- **Listing and search.** One source per repository, resolved as Issue pickup resolves it, so two clones are read once. The list holds 100 open issues a repository and 8,000 in all, newest update first. Search covers every state, and `42` or `#42` finds the issue with that number.
- **One issue.** Comments are shown, up to 500. The assignee menu holds the repository's first 100 people, the viewer and the assignees. Pictures come only from uploads of the issue's own repository.
- **Editing.** The daemon reads the issue fresh, compares, then writes once, and says which fields the forge dropped or changed under the user.
- **New Workspace.** The view may take an assigned issue. When a live Workspace for the issue exists, the button opens it, also after the repository was renamed.
- **The app.** Results per Environment, merged by the forge's id. A first menu for the source and a second for the team or repository, both saved in new optional fields of the layout file. Open sorts with Todo.
- **The view and the ways in.** The rows, detail and editor, the sidebar row, the empty state, the title band and issue chips in chat, with every string in eleven languages.

## Where it stands

Built: the contract, the daemon side, New Workspace, the app's model and state, the view and the ways in, the snapshot scenes, the design pass and the guide pages. Four rounds of review ran.

## Test strategy

- The daemon against fake `gh` and `glab`: two `#42` issues in different repositories, a renamed repository, an edit conflict, a dropped assignee change, an address outside the Projects, and the Board's Backlog unchanged.
- The app: a Machine that disconnects during an edit, and `#[gpui::test]`s that go from a filter to an open issue, an edit and a new Workspace by keyboard.
- Snapshot scenes of every new state, light and dark at each width, with German and Greek for the filter strip.

Read from the real CLIs while building, on public repositories only: the GitHub detail query, `gh issue list` with the view's fields, `search/issues`, the missing and pull request number shapes, and GitLab's issue list, project, comment paging and member status.

Open:

- **A live check on private repositories**, one on GitHub and one on GitLab that the user owns. Every write has run against fakes only, and so have private pictures, signed-out, rate limit and SSO output, a renamed repository and a self-managed GitLab.
- `just bench` on Linux.
- `just check` on macOS as a whole. On Linux it ran in full through `just linux-check` on `aeb67bf88`: all 13,515 tests passed, and clippy, rust-doctor and the other gates were clean.
- The Linux and macOS signoffs. They run in another Workspace after the merge and have not run yet.

## Known limits

- A change made on GitHub or GitLab shows within about five minutes, or on Refresh.
- Two people saving in the same second can still overwrite each other.
- GitHub search lags, finds a renamed repository only after a list has shown its new name, and silently skips a repository the user can't read.
- The daemon learns of a rename only from what a forge answered since it started.
- The view's GitLab calls count against the daemon's 75 requests a minute per host, so merge request probes slow down while the view reads many projects.
- A GitLab description line such as `/close` is expected to run as a quick action, as on the web. This is from GitLab's documentation and was not tried.

## Out of scope

Writing comments, creating issues, editing labels, GitHub Projects statuses, "not planned" as a way to close, new agent tools, new settings and GitHub Enterprise. The Board's Backlog, Issue pickup, the agents' tools and the CLI behave as before. Concierge has no Issues view, so it gets nothing.

## Done when

The tests above pass, the live check has run, and then `just check`, `just bench` on Linux and both signoffs pass.
