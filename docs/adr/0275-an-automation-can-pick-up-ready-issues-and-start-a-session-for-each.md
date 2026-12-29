# An automation can pick up ready issues and start a Session for each

Amended by [ADR 0316](0316-a-repository-can-have-an-automations-machine-of-its-own.md): a default Automations Machine with repository choices and shared-issue checks.

Applies to Ensemblr. Extends ADR 0250 and 0251. Amends ADR 0111: `getLinkedIssue` becomes a tool. ADR 0276 says which Machine of a Fleet runs automations. Amended by [ADR 0290](0290-a-pickups-workspace-gets-a-name-of-its-own.md): the factory's agent names an issue's Workspace. Amended by [ADR 0315](0315-automations-have-pages-of-their-own-and-issue-links-one-editor.md): automations have their own Settings pages, the app adds and edits commands too, and it no longer writes the `[linear]` and `[kaneo]` lists.

A repository that wants an agent on every ready issue has to bring its own program for it: a command automation that reads the tracker with its own key, remembers what it started and calls the Control layer (ADR 0250, 0251). The daemon already has the tracker accounts, the Workspaces and the interval. This ADR gives an automation a second action, issue pickup, which does that work in the daemon. When no issue is ready, it runs no command and spends no tokens.

## Decision

### The second action

**An automation has one action: a command, or issue pickup.**

```toml
[automations.implement]
every = "15m"
issues = "Ready for agent"
prompt = "/ensemblr-factory:maintain implement"
max_active = 2

[linear]
teams = ["WEB"]
projects = ["Website"]
```

- `issues` is the ready marker: the name of a workflow status on Linear and Kaneo, or of a label on GitHub and GitLab. It is compared without regard to case.
- `prompt` is what the Session is told.
- `max_active` is 1 to 10, and 2 when unset.
- A block that mixes the two actions, or has neither, is skipped with a diagnostic. So is one whose `max_active` is out of range. Falling back to 2 would start agents for someone who wrote `0`.
- `prompt` can't be a `/goal` command, which only the user may send. Such a block is skipped with a diagnostic too.

A Project may declare several pickup blocks, usually one for each status. With `batch = true`, a block hands all its ready issues to one Session in one Workspace ([ADR 0281](0281-a-pickup-can-hand-all-its-ready-issues-to-one-session.md)).

**A pickup calls the daemon's own functions.** It has no Control token, is not a Compute queue job and holds no slot. Its run takes the Project's one place for a run, as a command's does, so interval, catch-up, skipped ticks, Run now and retention stay as ADR 0250 has them. When several automations are due at the same tick, the one whose last run is oldest goes first. Going by name, the second of two blocks with the same `every` would be skipped at every tick and never run.

**One run works in this order:**

1. Find the open issues that carry the ready marker. It asks the trackers and not the Backlog's cache, which leaves out assigned issues and some statuses, and which nothing refreshes while no app is open.
2. Keep the issues in the Project's scope.
3. Drop each issue a live Workspace of this Environment came from, whoever created that Workspace.
4. Sort by priority, 1 to 4 and then 0, and then by the oldest update.
5. While the Project has a free place, create a Workspace from the issue and start a root Orchestrator in it with AFK on. The approval, the free place and step 3 are checked again right before each creation. The approval and the limit are checked once more right before the Workspace is recorded and right before its Session is opened, so a limit lowered or an approval lost while git was at work counts. The picks are compared a last time in the store transaction that records the Session, so no pick can change in between.

**Step 3 counts live Workspaces of this Environment only.** Moving a Workspace to another Machine archives the copy here, so while its issue is still ready a later run can pick it up again.

**One block can hand an issue to another.** A Workspace that another pickup block of the same Project created stops counting in step 3 once its Session is idle with no continuation armed. An issue that a triage block moved to the build block's status is then built. Since [ADR 0280](0280-a-pickups-repository-is-approved-and-a-missing-name-is-said.md), only a block with another ready marker counts as another. Since [ADR 0283](0283-a-hand-over-starts-the-next-pickup-at-once-and-a-finished-pickups-workspace-is-archived.md), that block no longer waits for its interval unless the Session failed, and a pickup's Workspace is archived once its block finds none of its issues marked.

**Active** means a Session that a pickup of this Project started and that is starting, running or waiting for something. A wait for a usage limit to reset counts while Continue at reset is armed, although the turn that hit the limit failed: the Session keeps its place and its issue until it resumes or is disarmed. The count reads Sessions' lineage, because run records are pruned after 50 runs. A Session that finished, or failed with nothing armed, frees its place. Its Workspace stays and still blocks its issue for the block that started it, until it is archived, by the user or, once its issues are no longer marked, by Ensemblr (ADR 0283).

### The scope is required for Linear and Kaneo

GitHub and GitLab issues belong to the Project whose repository holds them. That is the repository of the remote the Project uses. With `git.show_upstream_issues` another repository can stand in for it. On GitHub that is the one the `upstream` remote names, else the one `gh repo set-default` chose, else the repository itself. On GitLab it is the project the repository was forked from, when there is one. Settings lists the labels of the same repository. When the repository can't be named, the run fails and says so. When `git.forge` is `auto` and nothing tells which forge the remote's host is, the notice names no forge, and Linear and Kaneo issues still start. `git.forge = "none"` stops the asking. A Linear or Kaneo issue names no repository, and the Backlog shows one to every Project that names no team. That suits a list a person reads. Pickup would start an agent in each of those repositories on the same issue.

- The scope is the repository's Issue links in effect (ADR 0278): what the user picked in Settings, else what the verified settings name. Pickup applies the same rule to them as the Backlog and New Workspace.
- By the file, a Linear issue is picked up when `linear.teams` names its team and `linear.projects` its project. If one of the two lists is unset or empty, the other decides alone. One of them has to name something.
- A Kaneo issue is picked up only when `kaneo.projects`, or a pick, names its project.
- A connected tracker without a scope is skipped. The automation and its run say so when the repository names nothing on the other tracker either ([ADR 0282](0282-a-tracker-a-repository-does-not-use-is-not-reported-by-its-pickups.md)). That fails nothing. An empty pick is no scope either, although the Backlog then shows every issue. With a pick that can't be read, no issue of that tracker is picked up.
- A key or a name that matches a team or a project of two organizations is skipped with a notice. An id names the right one. While one account of a tracker can't be read, none is known to be unambiguous, so none of that tracker's issues start.
- A `linear.teams` or `linear.projects` that can't be read doesn't count as unset. No Linear issue is picked up, and the automation and its run say so.

The file's scope comes from the same verified settings as the declaration (ADR 0250, rule 3), so an unmerged edit to it changes nothing. A pick isn't reviewed by a merge, so the approval below covers it. From the verified settings also come the remote and the base branch of a picked-up Workspace, with the user's own settings over them as for any Workspace.

### What the user approves

**The approval covers `issues`, `prompt` and the Issue links the user picked for the repository** (ADR 0278), or the fact that there are none. A change to the marker or the prompt turns the automation off until the user enables it again. For the picks the rule is a comparison and nothing else: a pickup runs while the pick in effect is the approved one. Another pick stops it, nothing is stored about that, and it runs again once the approved pick is back, since the user approved exactly those links. The order of the links and the names they were last seen under don't count. A change to `every`, `max_active`, the file's scope or a Machine's limit leaves it on: the merge reviewed the file.

**The user sees what they approve.** The pickup's part of Settings, the dialog that chooses the automations Machine and `ensemblr automation enable` list every Issue link in effect there by name, a Linear project with the teams that narrow it, and say when a tracker takes no issue. More than six fold to their count, which opens. `enable` carries the marker, the prompt and the fingerprint of the links that were listed, the file's included. It is refused when any of them is something else by then, and the new ones are shown.

The approval and the picks it is compared with are those of the automations Machine. A pick changed on another Machine stops the pickup when it arrives there, and until then the approved links still count.

**Every approval given before this stays valid.** A command's fingerprint is still the SHA-256 of its text. A pickup's is the SHA-256 over three hashes: a fixed word, the marker and the prompt. No command text has a pickup's fingerprint, and text can't move from the marker to the prompt unnoticed. A block that changes its action therefore loses its approval. The picks have a fingerprint of their own in a table beside the approvals, so Settings can say which of the two changed.

[ADR 0280](0280-a-pickups-repository-is-approved-and-a-missing-name-is-said.md) adds the repository the forge issues come from to what is approved, and says when a marker or a link names nothing.

### No retry

**A failed run isn't tried again.** Its Workspace stays on the Board and blocks the issue. The user retries by archiving that Workspace while the issue is still ready. A retry by itself would spend tokens on the same failure at every interval.

- A tracker that can't be read fails the run. The other trackers' issues start first.
- A run also fails when it leaves a Workspace without its Session, or can't read the store or the limit.
- Before anything is created, the run looks for a model to start. It fails there when the daemon already knows that the Harness is missing or signed out.
- Each attempt uses up a place in its run, a failed one too, so a full disk doesn't work through the whole list.

**Pickup writes nothing to a tracker.** The Session moves the issue with the tools it has. Assignees and Backlog dismissals don't matter: the ready marker decides.

### Who holds which value

| Value | Belongs to | Kept in |
| --- | --- | --- |
| `issues`, `prompt`, `every`, `max_active`, `linear.teams`, `linear.projects`, `kaneo.projects` | the repository | `.ensemblr/settings.toml`; it counts once merged |
| which Machine runs automations | the Fleet | the Fleet's list (ADR 0276) |
| on or off with its approval, and the limit | one Environment | that Environment's store |

**An Environment has one limit, 1 to 10, or none.** It replaces `max_active` for every Project there, and each Project is still counted by itself. A server can work on six issues of a repository while a laptop works on one. The limit describes a computer, so it is not kept for each repository, and it never goes into the repository's file.

Settings writes the repository's keys to the file in a live Workspace the user picks. The daemon checks under the write's lock that the file still says what the user saw, and saves nothing that the parser would read differently. It refuses a change it can't make without losing something written there, such as a list the parser didn't read. Clearing a list is the exception: it removes the whole key and the comments inside it, including a note after the `[` or one set apart from an entry by a blank line. Only a note on its own lines below the last entry makes Settings rebuild the array, empty, around it.

An editor doesn't take that lock. The daemon therefore compares the file again right before it replaces it, and refuses the write when it has changed. A save that lands between that comparison and the rename is still lost, because no file system here replaces a file only if it is unchanged.

### No migration

The run records, the limit, the approved picks and ADR 0276's selection go into tables and values that are made when the store opens, unless they are there. `user_version` and `EVENT_FORMAT` stay as they are. A new `user_version` would stop the previous release from opening the store and would cost this release its rollback (ADR 0271). After a rollback the previous release drops a pickup block, because it has no `command`, and starts nothing from it.

A run's outcome keeps to the words the store already has, since the previous release can't read a list with an unknown one. What a pickup did stands in a report beside the run: the issues it started, the ones it left out and why, and a notice for each tracker that was skipped or couldn't be read. The report names an issue by its identifier and link. Titles and bodies are in neither the report nor a log.

### The first message

**The first message is `prompt`, a space and the issue's link.** The title is cut from a Linear link. The issue is also attached, as for any Workspace made from an issue. The Workspace and its branch are first named after the issue's identifier alone (`ENG-1`, or `42` for a forge issue). The Session runs in the app's default Permission mode with the default model. A default of the frontier tier isn't used: the Session starts the standard model of the same Harness, and no frontier model is picked in its place. When that Harness offers only frontier models, the run fails and says so.

**A first message that starts with `/` goes to the Harness ahead of everything Ensemblr adds.** Ensemblr puts its context block, `prompts.general` and the attachments before a message, and a Harness finds a command only at the start of its text. For such a message they follow the command. This holds for the first message of every Session, also one the user typed. What becomes of the part that follows depends on the Harness:

| Harness | What follows the command |
| --- | --- |
| Claude Code, Codex | reaches the agent as the command's arguments |
| Pi, a skill | reaches the agent |
| Pi, a prompt template | only the arguments the template names reach the agent |
| Pi, an extension command | the command keeps the whole message to itself |

With the last two, a pickup's agent may see neither the attachment nor the general prompt. The link stands in the prompt's own line, so a template that passes on its arguments passes it on.

**`prompts.general` is sent with the first message of every new chat tab.** Settings and the schema had promised this, and nothing sent it.

**A pickup's Session gets a shorter directive.** A Session whose Workspace came from a Linear or Kaneo issue is told about that issue on every turn. For a pickup, that text leaves out the title, which anyone who can file an issue can write, and the steps that comment on the issue and take the assignee slot. The issue, its state and the steps that move it stay. The prompt says the rest.

### `getLinkedIssue` is a tool for four trackers

An agent could not ask which issue its Workspace came from: the op was served over `/invoke` alone and knew Linear only. It is now `ensemblr_get_linked_issue`, a read. It gives the tracker, identifier, title and link of a Linear, Kaneo, GitHub or GitLab issue, and for Linear and Kaneo the account and organization to pass to that tracker's tools. When Linear can't be read, it gives what the Workspace recorded.

### A stop in the middle of a creation

The run chooses the ids of the Workspace and the Session and stores both before it creates either. At the next start the daemon looks for them:

| Found at start | Recorded as | The issue |
| --- | --- | --- |
| no Workspace with that id | left out, interrupted | is picked up at the next tick |
| a Workspace and no Session, or a Session that was sent nothing | not started, interrupted | stays blocked by the Workspace |
| a Session with its first message | started | stays blocked by the Workspace |

The Project's gate is held from the last check until the Session has its first message, so whoever takes the gate knows that no start is half done. The Fleet's lock isn't held (ADR 0276). Each creation also holds an update's admission (ADR 0269). Two Projects with one scope, or a user who creates a Workspace by hand at that moment, meet at the point where a Workspace is recorded. Only pickup gives way there: a pickup that finds the issue recorded reports it as taken. A Workspace the user creates after a pickup's is allowed, and no second automated Session starts.

### Kaneo's order

Kaneo's API gives no update time for the tasks of a board. Its issues are ordered by their creation time instead.

## Considered options

- **Leave it to a command automation.** It works today. Every repository needs a program with its own tracker key and its own record of what it started, and the daemon keeps both already.
- **Create through the Control layer's sources.** That path refuses an assigned issue when a repository is named, and reads the scope from the user's checkout, where an unmerged edit counts.
- **Read the Backlog's cache.** It costs no request. It misses assigned issues, issues past its row limit and statuses such as Linear's `started` type.
- **Let an unscoped Project take every issue, as the Backlog does.** Two repositories would each start an agent on one issue.
- **Pause a block after several failures.** It would save tokens when a Harness fails at once. It adds a state and a counter, and the user has to learn how to leave it. The check before the first creation covers the failures the daemon knows of.
- **A limit for each repository on each Machine.** It is more exact. A user with twenty repositories would set twenty numbers to say that a laptop is small.
- **Escape a slash command in `prompt`.** The first consumer's prompt is a command, so it has to run.

## Consequences

- `Automation` now means both actions, and every place that showed a command shows an action.
- A repository on GitHub that picks up Linear issues only still asks GitHub. On a headless Machine without a `gh` sign-in, its runs are recorded as failed until the user signs in. The notice names the sign-in. So are the runs for a repository on a host that no forge is known for, since only `gh` can tell whether it is GitHub. Their notice names no sign-in and points to `git.forge = "none"`.
- An empty run is recorded as well, so at `15m` the 50 kept runs cover half a day.
- A slash command typed as the first message now runs in Plan Mode, with AFK on and in a Workspace made from an issue. The added context used to hide it.
- Concierge needs no counterpart. Its Automations run prompts already, and it has no repositories to pick issues for.
- `PROTOCOL_VERSION` goes from 90 to 91, one raise for this ADR and ADR 0276. This ADR adds:
  - `AutomationRequest::Enable` carries `shown`, a command or a marker and a prompt, in place of `command`.
  - `AutomationRequest::Overview` answers every Project's automations from the last good fetch, and `ForgeLabels` the labels of a Project's repository.
  - `AutomationView` has `action` in place of `command` and `timeout`, and `pickup` with the scope, the limit in force and the notices.
  - `AutomationList.active_pickups` and `AutomationRunView.pickup`, the report.
  - `AutomationFailure::Updating`.
  - `Request::WritePickup` and `RepoSettingsView.pickup`, which carry the pickup blocks and the scope of a settings file, and `Failure::SettingsChanged`, which refuses a write over a file that has changed.
  - `RepoSettings.linear_projects`.
  - `AutomationRef.pickup`, which marks a pickup's Session in its lineage. It is left out when false, so older events keep their bytes.

## Limits

- A run reads at most 1,000 ready issues of each tracker, counted over all its accounts and projects, and says when there were more. It doesn't page past them, so when live Workspaces hold all 1,000 it starts nothing.
- An issue's status isn't read again between the search and the start.
- A Session that fails at once for a reason the daemon didn't know beforehand still uses up its issue. The next tick takes the next issue, until none is left or the user turns the automation off.
- A root Session that is idle while its sub-agents work counts as finished.
