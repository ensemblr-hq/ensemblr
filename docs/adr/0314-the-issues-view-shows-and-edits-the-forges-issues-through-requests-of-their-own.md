# The Issues view shows and edits the forges' issues through requests of their own

Amends [ADR 0253](0253-linear-and-kaneo-are-tracker-accounts-behind-one-seam.md): GitHub and GitLab stay outside the seam, and the Issues view now shows their issues too. Amends [ADR 0263](0263-a-workspace-can-be-made-on-any-machine-of-the-fleet.md): the Issues view may make a Workspace from an assigned GitHub or GitLab issue. Amends [ADR 0238](0238-refresh-linear-while-it-is-visible.md): the view's refresh covers those issues.

The Issues view listed the issues of Tracker accounts only. ADR 0253 left the forges out on purpose: Linear and Kaneo are accounts the user connects, while a forge is reached per Project through `gh` or `glab`. Their issues showed only in the Board's Backlog, which lists the unassigned ones with their titles. The user wants them in the view, with the editing Linear issues have there.

## Decision

**The Issues view lists the open issues of every Project's GitHub or GitLab repository, assigned or not.** The user can search them, closed ones included, open one, edit its title, description, state and assignees, and start a Workspace from it.

**Forge issues have requests of their own.** `ForgeIssues`, `SearchForgeIssues`, `ForgeIssue` and `UpdateForgeIssue` sit beside the account requests, and their rows have no account, as in the Backlog. A picture is a `BlobPlace::ForgeAsset` and needs no request of its own, since blob requests already carry bytes from any daemon.

**GitHub means github.com.** GitHub Enterprise repositories are left out of the view.

**A source is one repository.** It is resolved as Issue pickup resolves it (the configured remote, `git.forge`, an SSH alias, a fork's upstream) and grouped by host and path, so two clones are read once. One repository that fails keeps its last rows and hides no other. A repository is read again once its rows are five minutes old while the view shows, or on Refresh.

**A slow source holds no other back.** Naming a repository, asking who is signed in and reading a list are separate tasks, and no lock is held while `git`, `gh` or `glab` runs. A list answers within a couple of seconds with what it has and marks the rest `refreshing`. Each answer carries the lists' revision. The app follows one that is still `refreshing` with that revision, and the daemon answers as soon as the lists differ from it, or after half a minute with `unchanged` and no rows. So the app can ask again at once, a slow source costs no repeated copies of the others' rows, and a follow-up that arrives after the last read ended starts nothing anew. It holds nothing an update or idle restart waits for, and ends when its client goes away or the daemon stops.

**A search has one deadline.** Each host is searched as soon as its sign-in check answers, and the whole answer is due in 15 seconds: it has the hits that are in and names every other source as failed. A signed-out host, or one whose check didn't answer in time, is not searched. A check that fails quickly in passing searches as the user last seen.

**A link doesn't wait for every Project.** Reading a page that no named repository holds waits for the unresolved namings no longer than a list does, then says the forge couldn't be read, never that the repository is nobody's. Edits, pictures and Workspaces wait for the naming itself.

**What a failure keeps.** If a repository can't be named for a while and its settings and remote haven't changed, it keeps its rows, shows the failure and is tried again on the next request. After a change, or when nothing says which forge the remote is on, nothing is written to it and no picture is fetched from it. A signed-out or switched account clears its rows at once, and a switch found while lists are being read reads them again as the new user. A sign-in check that fails for another reason keeps them, and the source's failure says which of the two happened.

**The daemon acts only on the repositories of its own Projects.** A page from anywhere else is refused, for reads, writes and pictures. Pictures are fetched with the user's sign-in, so only an upload of the issue's own repository is.

**An issue is its forge's own id** (ADR 0271). A row carries it and an edit sends it back. A request for a Workspace may send it too, and then a different issue under the same number is refused. The Workspace's summary names the page and id of the issue it was made from.

**An edit reads, compares, then writes.** The daemon reads the issue fresh and refuses another id, a pull request, or a GitLab task or incident. An edit also says who was signed in when the issue was opened, and the daemon refuses it if someone else is signed in now. If the title or description changed since the user opened it, nothing is written and the draft stays. It writes once, then says which fields the forge silently dropped. Assignees are ticks, so adding one person removes nobody. What the user may edit is read with the issue, on GitLab from their membership level in the project, and only that is offered. Closing means completed.

**Only the Issues view takes an assigned issue.** The Board, agents and the CLI still refuse one. A closed issue is refused everywhere.

**Across Machines, rows are merged by the forge's id.** Where two list the same issue, the assignee's own listing wins, as in ADR 0263. An open issue stays with the Machine and sign-in that listed it, as they were when the user selected it. A save changes the issue's content in every Machine's copy, never who listed that copy or for which Projects.

**A Machine shows only what its list still vouches for.** Held rows, search hits and a save's late answer all pass one check, per repository and signed-in user. A confirmed sign-out, another user or a removed repository ends it at once. While who is signed in isn't known yet, what was read stays. A Project whose repository has no name yet keeps only rows that are its own. A search that names another user, or a sign-out, has the list read at once, and the list decides what goes.

**An open belongs to the action that started it.** Another open, Edit and every write end it, so a late answer can't replace what the user is typing. A click on a chip or the title band shows that the issue is loading, and it is dropped if the user moves to another view or Workspace first. A link no Machine has listed goes to the next one when a Machine can't yet tell whose page it is, and to the browser when none serves it.

## Considered options

- **A forge as a Tracker account.** The view's account code would serve it, but places that take any account would read it as Linear, and an account filter saved in the layout file would reset the whole window layout on a rollback to an older release.
- **A forge filter on the account requests.** Fewer requests, but their answers name accounts and their failures, and a slow `gh` would hold back Linear's rows.

## Consequences

- A change made on GitHub or GitLab shows within about five minutes, or on Refresh.
- A list holds each repository's 100 most recently updated open issues, and at most 8,000 in all, or fewer when the text would not fit one message. A search has the same limit. Both say which repositories have more.
- A search runs in the background lanes, so it can't delay opening or saving an issue. The time it waits there counts against its deadline: with very many repositories on one host, a search typed while their lists are still being read can run out of time, and it says so.
- Two people saving in the same second can still overwrite each other. Comparing first narrows that gap and can't close it.
- Only the Projects' repositories are shown, and comments are read, not written.
- The protocol version is 103. `EVENT_FORMAT` and the store's `user_version` don't change, so a rollback still works.
