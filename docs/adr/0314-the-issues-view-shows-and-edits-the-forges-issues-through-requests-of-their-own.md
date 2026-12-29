# The Issues view shows and edits the forges' issues through requests of their own

Amends [ADR 0253](0253-linear-and-kaneo-are-tracker-accounts-behind-one-seam.md): GitHub and GitLab stay outside the seam, and the Issues view now shows their issues too. Amends [ADR 0263](0263-a-workspace-can-be-made-on-any-machine-of-the-fleet.md): the Issues view may make a Workspace from an assigned GitHub or GitLab issue. Amends [ADR 0238](0238-refresh-linear-while-it-is-visible.md): the view's refresh covers those issues.

The Issues view listed the issues of Tracker accounts only. ADR 0253 left the forges out on purpose: Linear and Kaneo are accounts the user connects, while a forge is reached per Project through `gh` or `glab`. Their issues showed only in the Board's Backlog, which lists the unassigned ones with their titles. The user wants them in the view, with the editing Linear issues have there.

## Decision

**The Issues view lists the open issues of every Project's GitHub or GitLab repository, assigned or not.** The user can search them, closed ones included, open one, edit its title, description, state and assignees, and start a Workspace from it.

**Forge issues have requests of their own.** `ForgeIssues`, `SearchForgeIssues`, `ForgeIssue` and `UpdateForgeIssue` sit beside the account requests, and their rows have no account, as in the Backlog. A picture is a `BlobPlace::ForgeAsset` and needs no request of its own, since blob requests already carry bytes from any daemon.

**GitHub means github.com.** GitHub Enterprise repositories are left out of the view.

**A source is one repository.** It is resolved as Issue pickup resolves it (the configured remote, `git.forge`, an SSH alias, a fork's upstream) and grouped by host and path, so two clones are read once. One repository that fails keeps its last rows and hides no other. A repository is read again once its rows are five minutes old while the view shows, or on Refresh.

**The daemon acts only on the repositories of its own Projects.** A page from anywhere else is refused, for reads, writes and pictures. Pictures are fetched with the user's sign-in, so only an upload of the issue's own repository is.

**An issue is its forge's own id** (ADR 0271). A row carries it and an edit sends it back. A request for a Workspace may send it too, and then a different issue under the same number is refused. The Workspace's summary names the page and id of the issue it was made from.

**An edit reads, compares, then writes.** The daemon reads the issue fresh and refuses another id, a pull request, or a GitLab task or incident. An edit also says who was signed in when the issue was opened, and the daemon refuses it if someone else is signed in now. If the title or description changed since the user opened it, nothing is written and the draft stays. It writes once, then says which fields the forge silently dropped. Assignees are ticks, so adding one person removes nobody. What the user may edit is read with the issue, on GitLab from their membership level in the project, and only that is offered. Closing means completed.

**Only the Issues view takes an assigned issue.** The Board, agents and the CLI still refuse one. A closed issue is refused everywhere.

**Across Machines, rows are merged by the forge's id.** Where two list the same issue, the assignee's own listing wins, as in ADR 0263. An open issue stays with the Machine and sign-in that listed it.

## Considered options

- **A forge as a Tracker account.** The view's account code would serve it, but places that take any account would read it as Linear, and an account filter saved in the layout file would reset the whole window layout on a rollback to an older release.
- **A forge filter on the account requests.** Fewer requests, but their answers name accounts and their failures, and a slow `gh` would hold back Linear's rows.

## Consequences

- A change made on GitHub or GitLab shows within about five minutes, or on Refresh.
- A list holds each repository's 100 most recently updated open issues, and 8,000 in all. It says when there are more, and search finds them.
- Two people saving in the same second can still overwrite each other. Comparing first narrows that gap and can't close it.
- Only the Projects' repositories are shown, and comments are read, not written.
- The protocol version is 103. `EVENT_FORMAT` and the store's `user_version` don't change, so a rollback still works.
