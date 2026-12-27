# A repository's Issue links are picked in the app and shared with the Fleet

Amends [ADR 0254](0254-kaneo-is-reached-through-its-rest-api-with-an-api-key-or-a-browser-sign-in.md), ADR 0259 and ADR 0275.

Which Linear or Kaneo issues belong to a repository could only be said in `.ensemblr/settings.toml`, by a key or an id typed by hand, and only by team for Linear. The app offered nothing. The user asked for a picker, and wants every Machine of a Fleet to show the same issues.

## Decision

**A repository's Linear and Kaneo links can be picked in the app.** Settings → Repository → Issues lists them per tracker. A pick wins over `[linear]` and `[kaneo]` in `settings.toml`, which the app still only reads, so ADR 0107 stands. It works at once.

**In a Fleet a pick is a shared item**, named by the repository's normalised `origin` and the tracker, ordered and deleted as an account is (ADR 0259). A repository with no `origin` keeps its pick on its Machine, under the Project's id. Removing a Project keeps the pick of its `origin`.

**A pick never moves.** When a repository gets an `origin`, the clone the pick was made in goes on using it until that `origin` has a choice of its own. The pane says that only this clone uses the links and offers **Share**. Share, or any other change in the pane, files the list under the `origin` and removes the Project's own in the same transaction. Removing the Project before that loses it. A repository that changes from one `origin` to another uses what was picked for the new one, or its file. The old pick stays under the old `origin` and returns with it.

**One item is a whole list.** Two lists changed apart are never merged: the one with the higher revision wins on every Machine, then the later one.

**An empty pick isn't the same as no pick.** An empty one takes every issue even when the file has a list. No pick follows the file. **Use settings.toml** is offered whenever there is a pick, whether or not a file names something. It is a choice as well: it is stored and shared like a list, with no list in it. An older pick can't come back behind it, and Issue links need no tombstone. Between a Machine that joins and the Fleet the later choice counts, whether it names links or follows the file.

**A link names a container or a project.** A container is a Linear team or a Kaneo project, as in the file. A Linear project is named by a pick's id, or by a name or an id in the file's `[linear] projects`. A link keeps the tracker's id and the name last seen, so a Machine without the account can still show it. An issue belongs to the repository when any link matches it.

**The file's `projects` are links too.** ADR 0275 added them for issue pickup, to narrow `teams`. Each becomes a link to that project that takes only those teams' issues, and the teams alone are links only when the file names no project. A pick made over the file copies the link with its teams, so it takes the same issues as before. The narrowing now holds for the Backlog and New Workspace as well, and `projects` without `teams` takes those projects' issues from any team. The app adds a project without teams; only the file can narrow one.

**Issue pickup goes by the links in effect** (ADR 0275), over the file as last verified on the Base branch. When nothing is linked, the Backlog shows every issue and pickup starts none. The pickup's part of Settings and `ensemblr automation enable` say when a pick counts in place of the file. Settings knows of a pick before the repository has any pickup, and the ready marker's menu offers the statuses of what the links in effect take.

**Turning a pickup on approves the pick with it** (ADR 0275). The approval, on the automations Machine, holds the picks of the repository that were shown, or the fact that there were none. The pickup runs only while those picks are the ones in effect on that Machine. With any difference, a pick added, changed, removed or replaced by the file, it starts nothing and Settings says that its Issue links changed. It is a comparison, made wherever the state is shown or used, and nothing is stored when a pick changes: once the approved picks are in effect again, the pickup runs again. A pick changed on another Machine counts when it arrives, and until then the approved links still count. Nothing waits for the Fleet's picks. A run searches by the picks its approval covers.

**The links in effect are listed by name wherever a pickup is turned on**: in the pickup's part of Settings, for the chosen Machine in the dialog that selects it, and by `ensemblr automation enable`. The daemon names them from what its accounts have cached, by the code that names the rows of the Issues pane. The repository the forge issues come from is listed and approved with them ([ADR 0280](0280-a-pickups-repository-is-approved-and-a-missing-name-is-said.md)), and a link no account knows is named.

**A Machine that lacks the account keeps the pick**, and it applies once the account is there. The upkeep that drops the stamps of forgotten accounts leaves the stamps of picks alone. A Machine that leaves the Fleet forgets the shared picks and keeps the ones it never shared.

**A change is one step, not a list.** The app sends what the user did: add, remove, follow the file or share. The daemon applies it to what is in effect at that moment, so a pane that is out of date can't overwrite what another Machine changed. What a settings file names is copied as written, so a key keeps meaning what it meant there. Nothing is copied from a list the file has a mistake in: `teams` without the `projects` that narrow them would link whole teams. The change is refused and the refusal names the file and the key. A pick that stands by itself can still be changed.

**A pick that can't be read isn't taken for no pick.** The repository takes no issues of that tracker, New Workspace refuses them, and the pane says so. Adding and removing are refused, and a member's version, even a newer one, is left out of the exchange. Only **Use settings.toml** on that Machine replaces the row, and it then takes part again. Other repositories' picks are unaffected.

**The daemon has one reader of links.** The Backlog, New Workspace, Work on issue, the base picker and the Setup check all ask it, so what the Board shows and what Create accepts can't differ. It also judges them. Settings gets each link and each choice with its state, worked out from the caches the Backlog uses, and the app only draws them. An account that takes longer than three seconds is shown as not reached, and the pane is told when its answer comes. The answer also says where the settings file stands, so the pane shows one answer of one daemon. It asks for it each time it is opened and follows changes only while it shows. A read that leaves an account as it was announces nothing, or the pane would answer it with another read.

**Setup's Kaneo check follows the Backlog.** Both come from the links, the accounts and what the accounts have cached, so each time the Backlog is worked out again the check is too, and Setup hears of it when the result differs.

**Every connected Environment is asked which of its repositories take an issue** when a Workspace is made from a Kaneo issue's detail. One that doesn't answer within three seconds is left out, and so is one with no account that could read the issue, by the rule New Workspace itself uses. Another clone of the same repository is then offered instead.

## Consequences

- The store's schema goes to 27, with a table for the picks and a project id on cached Linear issues. An earlier release can't open it. The tables of ADR 0275 and 0276 are made without a schema number, so a store from before or after them reaches 27 the same way.
- `PROTOCOL_VERSION` goes to 92. `AutomationList.links` holds the links in effect as the user is shown them, `links_shown` their fingerprint, which `Shown::Pickup` sends back, `AutomationState::LinksChanged`, `PickupNotice::LinksUnreadable` and `IntegrationsFailure::IssueLinksFileUnread` are new, and `LinkRow.teams` holds the teams a project is narrowed to.
- A cached issue has no project id until the next full sync reads it, so a link to a Linear project alone can miss it until then.
- A Linear issue in no Linear project isn't in a repository linked only to a project. Linking its team as well adds it.
- Linear gives at most 250 projects at once. The dialog says so, and a link isn't called missing while the list is cut short.
- A Machine outside the Fleet, reached only over SSH, keeps its own picks.
- A second clone of a repository whose pick was made before it had an `origin` follows its file until the pick is shared.
- A checkout with no live Workspace isn't watched. When its `origin` changes, an open Backlog or pane follows at the next sync, while New Workspace reads it fresh.
- **Work on issue** in Linear still looks only at the repositories of the Machine it runs on.

## Considered options

- **Write `settings.toml`, as for Infisical.** Rejected: the link would work only after a merge and a pull on each Machine, and it needs a new file writer. An Infisical link is committed because it points at credentials (ADR 0175). A tracker link spends none.
- **A personal setting of the Project.** Rejected: those stay on one Environment (ADR 0113, 0189), so two Machines would show different issues.
- **Merge the two lists.** Rejected: a link removed on one Machine would come back from the other.
- **An "Only on this Machine" mark, as Secret rows have.** Rejected: it allows the very difference this is meant to end.
- **Move a pick to the `origin` once there is one.** Built and removed: every reader, the watcher and the removal of a Project had to take part, and each one that didn't lost or misplaced a pick.
- **Let a member's newer version replace a pick that can't be read.** Rejected: the row may be from a later release or be damaged, and nobody on that Machine would learn that it was replaced.
- **Let a changed pick count at once, with the pickup left on.** Built and removed: each start then had to know that no Machine held a newer pick, which took waits after a start and a wake, exchanges without a keyring and Fleet locks around git, and still left gaps.
