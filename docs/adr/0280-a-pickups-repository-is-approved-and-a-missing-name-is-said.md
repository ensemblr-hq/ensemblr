# A pickup's repository is approved with it, and a name that matches nothing is said

Amends [ADR 0275](0275-an-automation-can-pick-up-ready-issues-and-start-a-session-for-each.md) and [ADR 0278](0278-a-repositorys-issue-links-are-picked-in-the-app-and-shared-with-the-fleet.md). Amended by [ADR 0317](0317-the-app-says-when-an-automation-needs-the-user.md): `Overview` names a repository only from what the Machine has already read.

Two faults in issue pickup were found before its first release. A mistyped status, label, team or project gave a run that succeeded and said that no issue was ready. And with `git.show_upstream_issues` or another `git.remote_origin`, issues came from a repository that Settings and `ensemblr automation enable` didn't show: both printed the Project's own. That repository comes from the clone's remotes or from `gh repo set-default`. Every worktree shares them, so an agent can change them, and whoever writes the issues of the repository it names writes what an AFK Session is started on.

## Decision

**The repository is part of what the user approves.** The daemon names the repository a pickup's forge issues come from, as `host/path`. It uses the finder's own code and the settings verified on the Base branch. `gh` is given the host with the repository, so `GH_HOST` can't send the read to another one. On GitLab with upstream on, that is the project the clone's was forked from. No repository, because the forge is off or the remote is nowhere, is a value of its own and is approved as one. Turning a pickup on sends back the repository that was shown. It is refused when the repository is another one by then, and refused with the reason when it can't be told.

**A run compares before it searches.** It reads the repository once, compares it with the approved one and searches exactly what it read. It does so only while the approval the run started under is still in force. A run that finds another one, because the pickup was turned off or on again meanwhile, stops and writes nothing. With another repository, no issue of any tracker starts. The pickup turns off and stays off until the user turns it on again, also when the remote is changed back, and its state names both repositories. A repository that can't be told is no change: the run fails with its notice as before, the other trackers are searched, and the approval stands.

**The repository is worked out when the automations are asked for, and kept.** A pushed list carries what was last worked out and runs neither git nor `gh`, and a request that works out another repository pushes the list again. The overview of every Project names all the repositories at once, within 3 s. A lookup that isn't done by then leaves what the daemon read before, the reason it couldn't read one included, and calls a repository it has never looked up unknown. The one check every start asks still reads local state only.

**The approved repository is kept by name**, in a table of its own that is made when the store opens, as ADR 0275's are. `user_version` stays. A command's approval is untouched. A pickup's approval recorded without a repository no longer holds; no release has had pickups.

**A name that matches nothing is said.** A Linear or Kaneo link that no connected account knows (a team, a project, or a team a project is narrowed to) gives a notice with the tracker and the name the link carries. The other links are still read. A ready marker that no searched tracker has gives one notice with the marker and those trackers. A tracker has it when a linked team or project there has a status of that name which the finder would accept, or the repository has the label. Names are compared as the finder compares them.

**The marker is asked about only when the whole search found nothing**, since an issue that was found proves it. Nothing is said about the marker when a tracker couldn't be read, when none of its links resolved, when links name a tracker that has no account, or when a pick can't be read. A connected tracker with nothing linked isn't searched and doesn't count.

**The automation's state goes by its last run's report** for both notices, so they clear once a run finds the name.

**A block is told apart by its ready marker as well as its name.** Another block's Workspace stops counting only when that block's marker is another one, so a renamed block doesn't start its failed issues again. The marker is the one in the report of the run that made the Workspace, while that is kept, and the one that block declares now.

`PROTOCOL_VERSION` goes to 93, one raise for this ADR and ADR 0279.

## Limits

- A changed remote counts at the next run. Until then Settings shows the new repository while the pickup still says On. The run that sees it starts nothing.
- A remote changed and changed back between two runs goes unnoticed. Nothing was read from it.
- A merged change of `git.forge` or `git.remote_origin` that changes the repository turns the pickup off too.
- Asking for the automations asks GitLab for a fork's upstream, or `gh` for the default repository, once for each Project.
- An overview row whose lookup is late can show a repository that has changed since. Turning the pickup on checks afresh and refuses it then.
- A repository the daemon has never read, whose lookup takes longer than 3 s, shows as unknown. Turning the pickup on is refused that once, and the name it read is there for the next try.
- A notice about a name stands until the next run, also after the name was corrected.
- A repository with 1,000 labels or more says nothing about a marker that isn't among the first 1,000, and only a Linear project's first 50 teams are asked about its statuses.
- A renamed block whose old name a new block takes with another marker hands on the Workspaces of the old runs whose reports are gone.

## Considered options

- **Compare in the check every start asks.** Rejected: it reads local state only, and the repository could change between that comparison and the search.
- **Watch the clone's configuration.** Rejected: `gh repo set-default`, SSH aliases and included files would each need a watch. A comparison where the value is used can't miss one.
- **Approve the remote's URL.** Rejected: `gh repo set-default` and an SSH alias change the repository and leave the URL alone.
- **Run again once the remote is changed back, as for picked links.** Rejected: agents can write a remote, so the user should learn that it changed.
- **Keep a hash of the repository.** Rejected: the state couldn't name both.
- **Ask on every run whether the marker exists.** Rejected: a request for each tracker at every interval, to learn what a found issue already proves.
- **One notice for each tracker that lacks the marker.** Rejected: one marker serves all of them, and a repository picked up by a Linear status would hear on every run that GitHub lacks the label.
- **Tell blocks apart by the report's marker alone.** Rejected: a report is dropped after 50 runs, and a triage block could then no longer hand an issue to a build block.
