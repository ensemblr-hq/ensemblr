# Automations

An automation is work a repository starts on an interval: a shell command, or an issue pickup that starts agents on issues that are ready. The repository declares it in `.ensemblr/settings.toml`, and it runs only after you turn it on.

- [Set up automations in a repository](#set-up-automations-in-a-repository)
- [Set up the factory](#set-up-the-factory)
- [Run one repository on one Machine and another on another](#run-one-repository-on-one-machine-and-another-on-another)
- [Where the Linear or Kaneo project comes from](#where-the-linear-or-kaneo-project-comes-from)

## Set up automations in a repository

Add the automation on the repository's **Automations** page, merge it into the Base branch, then turn it on there.

1. Open **Settings**, pick the repository in the sidebar's **Repository** group, and open **Automations**.
2. Choose **Add**, then **Issue Pickup…** or **Scheduled Command…**. An empty page has **Add issue pickup** and **Add scheduled command**.
3. Fill in the dialog and choose **Add**.
4. For a pickup that takes Linear or Kaneo issues, add the team or project under **Settings → Repository → Issues**, if none is linked. The row's **Link issues** button opens that page. GitHub and GitLab need no link.
5. Commit and merge the branch of the Workspace the dialog wrote to, and push it.
6. In a Fleet, choose a Machine under **Runs on**, if none is chosen.
7. Turn the row's switch on.

The daemon runs automations, so they run with no app window open. No agent can turn one on, run one or choose the Machine: only the app and the CLI can. You can also write the block in `settings.toml` yourself and start at step 5 ([Declare one](#declare-one)).

### Turn one on

![The Scheduled commands section with a command automation that is off](images/automations-commands.png)

There is no confirmation dialog, because the row shows everything you approve. The first run comes one full `every` later.

Pickups are listed under **Issue pickups** and commands under **Scheduled commands**. Each row has a line that says how it is doing or what stands in its way, with a button that fixes it where there is one. A block that exists only in a Workspace can't be turned on. A merge made in Ensemblr shows on the page at once. One made elsewhere shows once the Base branch is fetched, whether by Ensemblr, by an agent or by you in a terminal, and at the latest with the next run or visit to the page. Turning on is refused, and the new text shown, if one of these changed in the meantime: the command, or a pickup's marker, prompt, Issue links or repository. A change to `every`, `timeout`, `max_active` or `batch` doesn't stop it, so check those in the file. A pickup also needs its repository to be identifiable.

Turning one off lets a running command finish and cancels one still waiting in the Compute queue. Sessions already started keep going, and a pickup run under way makes no further Workspace.

The command line does the same:

| Command | What it does |
| --- | --- |
| `ensemblr automation list --project <p>` | Fetches unless the Project is busy, then lists name, kind, state, interval, next and latest run. `--json` for scripts. |
| `ensemblr automation enable --project <p> <name>` | Prints what you approve and turns it on without asking. |
| `ensemblr automation disable --project <p> <name>` | Turns it off, also when the file no longer declares it. |
| `ensemblr automation run-now --project <p> <name>` | Runs it now. |
| `ensemblr automation log --project <p> <name>` | Shows the latest run, or `--run <id>` a named one. |
| `ensemblr automation limit [1-10 \| default]` | Shows or sets this Machine's limit. |
| `ensemblr automation machine show` | Shows the chosen Machine and who it waits for. |
| `ensemblr automation machine set <member>` | Chooses the default Machine, after asking. With `--project <p>`, repeatable, chooses it for those repositories only. It turns nothing on. |
| `ensemblr automation machine follow --project <p>` | Makes repositories use the default again, after asking. |
| `ensemblr automation machine give-up <member>` | Stops waiting for a Machine, after asking. |

`--project` takes a name, an id or the start of an id. CLI times are in UTC.

### What your approval covers

| Changed after you turned it on | What happens |
| --- | --- |
| `command`, `issues` or `prompt` | It stops until you turn it on again, even if the text is changed back. |
| The repository its forge issues come from | The same. |
| The Issue links picked under **Issues** | It stops, and carries on by itself if you pick the approved links again. |
| `every`, `timeout`, `max_active`, `batch` | It stays on. The merge was the review. |
| The `[linear]` and `[kaneo]` lists in the file | It stays on. The merge was the review. |

The row then says what changed, for example **Its command changed**. A change of picks made on another Machine counts once it reaches the Machine that runs your automations; until then that Machine uses the list you approved. Approvals are kept on each Machine. Leaving a Fleet turns every automation on that Machine off, and removing the Project deletes its automation records.

### Add or edit in the app

To change an automation, open its row's **⋯** menu and choose **Edit…**. Both dialogs write to a Workspace's `settings.toml`. **Save in** lists your live Workspaces and **New Workspace**, which is preselected, except for a block that is already waiting in a Workspace. Until the merge, a new row reads **Not merged**, with a button that opens the Workspace.

A scheduled command asks for a **Name** (only when adding), the **Command**, **Every** and **Stops after**.

A pickup's dialog names where its issues come from under the title, or says **No issues are linked yet.** with **Link issues**. It asks for a **Name** (only when adding), **Take issues with this status**, **label** or **status or label** with a **Choose** menu, the **Prompt**, **Every** (starts at `15m`), **At most** and **One Session for all ready issues**. **Choose** lists open statuses only: no completed, canceled or duplicate Linear status and no final Kaneo column. Labels are listed as before. A saved marker that names a closed status keeps its text, and a line under the field says so, as in **Linear has no open status with this name.**

![The Edit dialog of an issue pickup](images/automations-edit-pickup.png)

![The Choose menu of the ready marker, with Linear statuses and GitHub labels](images/automations-marker-menu.png)

Changing the marker or prompt of a pickup, or the command of a scheduled command, turns it off when merged. The row shows what changes under **After {branch} merges:**.

![A pickup row showing the values it will have after its branch merges](images/automations-pickup-unmerged.png)

The row's **⋯** menu has **Remove…**, and **Keep It** after a removal that isn't merged. A removed automation runs until the removal is merged.

![A pickup row's menu with Remove](images/automations-row-menu-remove.png)

![The menu of a removed scheduled command with Keep It](images/automations-row-menu-keep.png)

![The confirmation to remove a pickup](images/automations-remove-pickup.png)

## Set up the factory

Run `/factory:adopt` from the repository's **Automations** page, merge the pull request it opens, then turn on its two pickups, `explore` and `implement`.

Before you start, `git status` must be clean, the repository needs an `origin`, and `gh` or `glab` must be signed in.

1. Open the repository's **Automations** page and choose **Set up** on the **Set up the factory** card. With automations already there, choose **Add**, then **Set Up the Factory**.
2. Send the message. It is typed into a chat in a new Workspace: `/factory:adopt`.
3. Answer its one round of questions: the pack, the trackers and their scope, the two ready markers (it proposes `Needs triage` and `Ready for agent`) and the gates.
4. Do what the pull request lists under "Do this by hand", such as creating missing Linear or Kaneo statuses.
5. Merge the pull request.
6. In a Fleet, choose a Machine under **Runs on**, if none is chosen.
7. Turn on `explore` and `implement`.

Anyone who can set a marker can start an agent on your Machine, so think about that in a public repository.

## Run one repository on one Machine and another on another

Put both Machines in one [Fleet](environments.md), choose a default Machine, then give one repository a Machine of its own under **Runs on**. Here `website` stays on `studio` and `api` moves to `build-box`.

1. Make a Workspace of `api` on `build-box`, so the repository is cloned there.
2. On `build-box`, connect the trackers its pickups read and sign in to `gh` or `glab`.
3. Open **Settings → You → Automations**, choose `studio` in the **Default Machine** card, then choose **Run on studio** in the dialog.
4. Open the Automations page of `api` and choose `build-box` under **Runs on**.
5. In **Run api on build-box?**, tick the automations to run, then choose **Run on build-box**.

The line under the picker then reads **Chosen for this repository only. Your default is studio.** To move `api` back, choose **Use the default (studio)** in the same menu.

From the command line:

```sh
ensemblr automation machine set studio
ensemblr automation machine set build-box --project api
ensemblr automation enable triage --project api    # on build-box
ensemblr automation machine follow --project api   # back to the default
```

Repositories that can take the same issue have to share a Machine ([Which Machine runs them](#which-machine-runs-them)).

## Where the Linear or Kaneo project comes from

A list you picked in the app under **Settings → Repository → Issues** is used; for a tracker you picked nothing for, the `[linear]` or `[kaneo]` list in `.ensemblr/settings.toml` is used.

1. Open **Settings**, pick the repository under **Repository**, and choose **Issues**.
2. Read the line over each tracker's list:
   - **From `settings.toml`, shared with everyone who uses this repository.** The file's list is in effect.
   - **Your own list, on all your Machines.** (or **on this Machine**, or **for this clone only**) Yours is in effect and the file isn't used.
3. To change it for yourself, use **Add** and **Remove**. The app never writes the file.
4. To change it for everyone, edit the file, commit, merge and push.
5. To drop your own list, choose **Use settings.toml**.

The app and the pickups read different copies of the file. The **Issues** page, the Backlog and New Workspace read the one in the repository's own folder. Pickups read the one at the tip of the Base branch on the remote. After a merge, update the folder to see the same list in both places. **Issues from**, on a repository's Automations page, shows what the pickups take and ends in **from `settings.toml`** or **your own list**.

## Declare one

```toml
[automations.nightly-audit]
every = "24h"
command = "cargo deny check advisories"
timeout = "30m"

[automations.triage]
every = "15m"
issues = "Needs triage"
prompt = "/factory:maintain explore"
batch = true

[automations.implement]
every = "15m"
issues = "Ready for agent"
prompt = "/factory:maintain implement"
max_active = 2

[linear]
teams = ["WEB"]
projects = ["Website"]

[kaneo]
projects = ["SHOP"]
```

| Key | In | Default | Rule |
| --- | --- | --- | --- |
| `every` | both | required | A span of at least `1m`. |
| `command` | command | required | Not blank. |
| `timeout` | command | `10m` | A span above zero. A value that can't be read gives a warning and counts as `10m`. |
| `issues` | pickup | required | The ready marker: a status or a label. |
| `prompt` | pickup | required | What the agent is told. It can't be a `/goal` command. |
| `max_active` | pickup | `2` | 1 to 10. |
| `batch` | pickup | `false` | `true` gives all ready issues to one Session. |

A span is a whole number followed directly by `s`, `m` or `h`, as in `90s`, `15m` or `2h`. Days, decimals, spaces and combinations aren't accepted.

A name is 1 to 64 ASCII letters, digits and hyphens. A block is skipped, without affecting the others, when its name is bad, when it mixes command and pickup keys, when it lacks a valid `every` or its whole action, or when `max_active` or `batch` can't be used. The **Issue pickups** section lists skipped blocks with the reason. An unknown key is reported, and the block still counts.

### Where the file is read from

Ensemblr reads automations from the tip of the Base branch on the remote, never from a working tree. An edit in a Workspace, or a merge you haven't pushed, changes nothing. The Base branch is `git.branch_from` from the settings, else the remote's HEAD, else `main`, else `master`.

The branch is fetched right before every run, so a merged change to an automation that is on counts by its next run. The fetch can't ask for a password and has 60 seconds. A failed fetch is recorded as a run, **Fetch failed**, and runs nothing. The file must be a regular UTF-8 TOML file of at most 1 MiB.

## Which Machine runs them

Outside a Fleet, a Machine runs what you turned on there. In a Fleet, each repository's automations run on one Machine, pickups and commands together: the default Machine, or one chosen for that repository. With none chosen, or with the chosen one off, nothing runs there, and nothing moves to another Machine by itself. If two Machines that can't reach each other were each given a different choice, both can run automations until they meet. A Machine you reach over SSH only, outside the Fleet, runs what is turned on there.

The **Runs on** picker at the top of a repository's Automations page names its Machine. The menu offers **Use the default**, every Machine of the Fleet, and **Change the Default…**, which leads to **Settings → You → Automations**. A Machine marked **Not cloned there** can be picked; nothing runs on it until you make a Workspace of the repository there. A Machine that can't be reached or needs an update is greyed out. If no Machine is chosen, the picker reads **Choose a Machine**, and choosing one there chooses the default.

![The Runs on menu of website, with Use the default (studio) ticked, ci-mac, build-box marked Not cloned there, studio and Change the Default](images/automations-repository-menu.png)

The line under the picker says whether the repository follows the default or has a Machine of its own, which Machine is still finishing its work, or what stands in the way. A repository without a git remote always uses the default, so its picker is off, and it runs only if the default Machine holds it.

On **Settings → You → Automations**, the **Default Machine** card holds the choice for every repository without a Machine of its own. Under it, **Except** names each repository that has one, and clicking a name opens its page. Changing the default leaves those repositories where they are, and the dialog says so.

Two repositories that can take the same issue have to run on one Machine: Linear teams or projects that overlap, the same Kaneo project, or the same forge repository. A choice that would split them is refused before you confirm it. The dialog names both repositories and what they share, offers **Run both on** the chosen Machine (**Run all on** for more than two), and links to each one's Issues page. If two such repositories end up apart anyway, because their Issue links changed, neither starts new work until they are back on one. The Runs on line then offers **Run both on** a Machine and **Issues of** the other repository.

![The dialog Run website on build-box?, saying website and api share a Linear team, with Run both on build-box](images/automations-choose-refused.png)

![The Default Machine card set to studio, above the Repositories list and each Machine's Issues at once choice](images/automations-where-run.png)

![The Runs on card with no Machine chosen and a Choose a Machine button](images/automations-no-machine.png)

![The Default Machine card with Limits of this choice open](images/automations-runs-on.png)

![The Default Machine menu, with ci-mac, build-box and studio](images/automations-runs-on-menu.png)

Choosing a default opens **Run automations on {machine}?**, and choosing one for a repository opens **Run {repository} on {machine}?**. Either lists what that Machine can run of the repositories the choice moves, by repository, with its command or prompt, interval, marker, Issue links and repository. What is on there already, or runs unchanged in the same form on the Machine chosen now, is ticked. **Run on {machine}** turns the ticked ones on there and the others off, then chooses the Machine. If one is refused, nothing is chosen, although switches before it have already been turned.

![The dialog Run automations on build-box, listing automations by repository with checkboxes](images/automations-choose-machine.png)

The old Machine finishes the work it already started, and the new one starts nothing until then. If the old Machine can't be reached or needs an update, **Stop waiting** ends the wait after a confirmation. A Machine you gave up on can still start automations until it reaches your Fleet again.

![The Default Machine card waiting for build-box to stop, with Stop waiting](images/automations-runs-on-waiting.png)

![The confirmation to stop waiting for build-box](images/automations-give-up.png)

Removing the chosen Machine from the Fleet stops automations until you choose another one. A repository that had it as its own Machine stays stopped until you choose another one on that repository's page. **Except** names it, and changing the default doesn't start it again.

![The dialog that removes studio from the Fleet, saying automations stop until you choose another Machine](images/automations-fleet-remove.png)

## Every repository at once

**Settings → You → Automations** has a **Repositories** list with every repository that declares an automation, on every connected Machine. Each one has its name and what it does now: **Can't run** with the reason, that its Machine can't be reached or is connecting, **Failing**, how many are at work, **Turned off** or **Idle**. Under it are the Machine that runs it and what its latest run did. The list has no switches. Open a repository to reach its Automations page, where you change its Machine and see what you approve. With no repository to list, a button opens the Automations page of the selected one, such as **Open website's Automations**.

A repository whose Machine can't be reached stays in the list with what was last heard. A line under the list names the Machines that can't be reached, because repositories that are only there are missing.

![The Repositories list: api can't run, design-system is turned off, docs is failing and website has one at work](images/automations-repositories.png)

## Intervals and Run now

The daemon checks every 30 seconds, so a run can start up to half a minute late. The interval counts from the last start, not from the end of the run. Runs missed while the daemon was stopped or the Machine asleep are made up by one run.

A Project has one run at a time, across all its automations. One that falls due during another run of the Project is skipped and waits a full interval. When several are due together, the one that ran longest ago goes first.

**Run now** is on the row, or in its **⋯** menu when the row's button is a fix. It works on an automation that is on and unchanged, on the Machine that runs automations, while no run holds the Project. It fetches first and restarts the interval.

## When Ensemblr tells you

The app sends a notice in three cases, once for each change and never for each run:

| Notice | When |
| --- | --- |
| **{name} can't run in {repository}** | Something has stood in the way of an automation that is on for five minutes, such as a missing sign-in or a marker no tracker has. The notice gives the reason. |
| **{name} is failing in {repository}** | A run failed. When git couldn't fetch, the notice says that nothing runs, and it comes only after a second run in a row couldn't. |
| **{name} is ready to turn on in {repository}** | A new automation was merged and isn't on anywhere. Those a repository already has when Ensemblr first reads it cause no notice. |

While the Ensemblr window is the one you're in, the notice appears inside it with **Review**. Otherwise it is a desktop notification, under **Notify me when an agent needs me** in **Settings → You → General**. Both open the repository's Automations page. On the macOS lock screen the notification names no automation or repository.

![The notice that implement can't run in website because build-box isn't signed in to Linear, with a Review button](images/automations-notice.png)

A Machine that is asleep, can't be reached or is still connecting causes no notice, so one that sleeps every night stays quiet. The same notice comes again only after the automation has worked in between. What stops several automations at once, such as a missing sign-in on their Machine or missing links in their repository, is one notice. Each app decides for itself, so two computers can each show one.

## Command automations

The command runs in a checkout Ensemblr keeps for the Project's automations, at the Base branch's remote tip, not in one of your Workspaces. Tracked files are reset before each run; files git doesn't track can stay from earlier runs, but the checkout overwrites one whose path the Base branch now tracks. Keep anything you need somewhere else.

It waits in the [Compute queue](orchestration.md#the-compute-queue) like any heavy command, in a lane of its own for the Project. It gets the Project's variables and Secrets, plus `ENSEMBLR_PROJECT_ID`, `ENSEMBLR_AUTOMATION`, `ENSEMBLR_CONTROL_URL` and `ENSEMBLR_CONTROL_TOKEN`, a token that reaches only this Project and ends with the run. After `timeout` it is stopped and the run is **Timed out**. Exit code 0 is **Succeeded**. Ensemblr also removes Secret values from the log, but only literal values of four bytes or more. A shorter or transformed value stays, so don't print secrets.

![The Compute queue with two automation jobs and one ordinary job](images/automations-queue.png)

![The card of an automation's job: Queued by Automation, Belongs to, its last run and usage](images/automations-queue-card.png)

## Issue pickup

![The Runs on card with Issues from, and two issue pickups below it](images/automations-pickups.png)

On each run, a pickup asks the trackers for open issues with its marker, skips those that a live Workspace on this Machine already holds, and orders the rest by priority (urgent first, none last), then by oldest update. While there is a free place it makes a Workspace for an issue and starts one Session there. A run reads at most 1000 issues per tracker. With no issue ready it starts no agent and spends no tokens. The pickup writes nothing to a tracker: the agent moves the issue.

The Session is a root Orchestrator with AFK on and Plan Mode off, in the Permission mode set for the repository on that Machine, else the app's default; a mode picked in one Workspace doesn't carry over. It runs on your default model, or, if that is a frontier model, a standard model of the same Harness. Its first message is the prompt followed by the issue as a chip; in a slash command the Harness gets the issue's URL. The Workspace is named after the issue's identifier, its setup script runs, and the chat tab's tooltip says **Started by automation** and the pickup's name. A Session that fails isn't tried again, since its Workspace holds the issue. To retry, archive the Workspace while the issue is still marked. If Ensemblr stopped after making the Workspace and before starting its agent, the issue is picked up again.

### Ready markers

One marker serves every tracker the repository uses. Case and surrounding spaces don't matter.

| Tracker | `issues` names | Details |
| --- | --- | --- |
| Linear | a workflow status | Never one that is completed, canceled or duplicate. |
| Kaneo | a column, by name or slug | Never a final column or an archived task. `planned` means tasks on no column yet. |
| GitHub | a label | Open issues of the repository, read with `gh`. |
| GitLab | a label | Open issues of the project, read with `glab`. |

Assigned issues are picked up too. If no searched tracker has the marker and no issue was found, the run says there is no label or open status of that name.

### Which issues it takes

Linear and Kaneo need a scope, and with an empty one pickup takes no issue there, although the Backlog then shows every issue. The scope is the [list in effect](#where-the-linear-or-kaneo-project-comes-from). `linear.teams` takes keys or ids, `linear.projects` names or ids, `kaneo.projects` keys or ids. With both Linear lists an issue must match both.

**Edit in Issues**, beside **Issues from**, opens the page where you change the Linear and Kaneo lists. The Automations page has no controls for them.

`ensemblr automation enable` prints the scope too, as does the dialog that chooses the Machine. Turning a pickup on approves your pick.

GitHub and GitLab need no scope: issues come from the repository's own remote, or from the upstream with `git.show_upstream_issues`. `git.forge = "none"` stops asking the forge. If the forge can't be identified, Linear and Kaneo issues still start but the run fails. A key or name found in two Linear organizations is skipped with a notice, so use the id. If one connected account of a tracker can't be read, none of that tracker's issues start in that run.

The Machine that runs automations needs the tracker accounts and a signed-in `gh` or `glab`. When one is missing, the row says so and, where the app can, offers the fix. When the pickup has another source that works, it goes on with that one and the row says which issues are skipped.

### One Session for all ready issues

For work that looks at issues side by side, such as triage, set `batch = true`, or turn on **One Session for all ready issues** in the pickup's dialog. A run then opens one Workspace and gives all free ready issues to one Session, up to 20 at a time. The rest are listed as **Over the limit** and a later run takes them.

While that Session works the block starts no other, and issues that become ready wait and are taken together. A batch takes one place of the limit. Its issues stay in the Backlog and merging its pull request completes none of them, so say in the prompt how to move them. A failed batch holds its issues until its Workspace is archived.

### When one pickup hands an issue to another

One block can triage an issue and another can build it. The other block must have another name and another ready marker. When a Session started by one block stops working, the Project's other blocks that are on run at the daemon's next look, about 30 seconds, instead of waiting for their interval. A Session that failed doesn't do this; its issue is handed on at the interval. After a daemon restart the interval decides.

### When a pickup's Workspace is archived

About 30 seconds after a Session is done, its pickup reads the trackers once more, without starting an agent. The row then says **checked for archive**. If none of the Workspace's issues is still marked ready for that pickup, Ensemblr archives the Workspace, which deletes the files git ignores, except `.context/` and those that **Files to copy** covers. Handed on, parked and closed all count as no longer marked. A batch with one issue still marked stays whole.

The Workspace stays if:

- something in it is still running or waiting, including a queued message, an open plan, an unfinished goal or an armed **Continue at reset**
- it holds uncommitted files, commits the Base branch lacks, or has had a pull or merge request
- a message started another turn in any of its Sessions, a sub-agent's included: one you sent after the answer, a queued one that became its own turn, or a follow-up to a finished sub-agent. A message sent into a running turn keeps the Workspace only if that Session didn't end with an answer
- you used it: pinned it, left it open, added a chat, restored it from the archive, or it has a live Child worktree
- another pickup had already made a Workspace for one of its issues, as when a build block takes over from triage
- its Session failed, was stopped or ended without an answer
- the run failed or couldn't read everything, for example because a tracker isn't connected or none has the marker

The block also has to be on and unchanged, on the Machine that runs automations.

If a Workspace stays and you can't tell why, run `ensemblr daemon logs` on that Machine and look for **kept a pickup's Workspace**. The line names the Workspace and what kept it. Each reason is logged once, until the daemon restarts.

## Limits

`max_active` is the most pickup Sessions of one Project at work at once, counted over all its pickups (default 2). A Session is at work while it starts, runs, waits for you or for a plan review, or waits out a usage limit with **Continue at reset** armed. A finished or failed Session frees its place, and its Workspace still holds the issue.

Each Machine can have its own limit, 1 to 10, that replaces `max_active` for every repository there, each still counted by itself. Set it under **Settings → You → Automations**, in **Issues at once** (**Use each pickup's limit** keeps the number in each repository's `settings.toml`), or with `ensemblr automation limit`. No single limit covers all repositories together.

![The Issues at once menu of a Machine, with Use each pickup's limit ticked above 1 to 10](images/automations-at-once.png)

A batch holds at most 20 issues. Ensemblr keeps 50 runs per automation and shows the last 256 KiB of a log.

## What stops a start

Ensemblr checks before every run, and before each Workspace and Session of a pickup, that:

- this Machine may run automations: it is chosen, nothing holds it back, and it isn't leaving the Fleet or waiting for another Machine to stop
- the Project still exists and the automation is on
- what is declared and picked matches what you approved
- no earlier daemon left a process that can't be told apart from a run

A run also waits while another run of the Project goes, and stops if the fetch fails, the block is gone or an update is installing. A pickup also stops if no model can start, the repository changed, there is no free place, or its batch Session is still working. An issue that a Workspace already holds is left out, and the run goes on with the rest.

## Runs and results

A row shows the interval, the next run and the latest one. An outcome is Queued, Running, Succeeded, Failed, Timed out, Cancelled or Fetch failed. **Failing** stays on the row until a run succeeds, and the automation keeps running on its interval.

A row's **⋯** menu has **Runs…**, which opens **Runs of {name}**. A failing row has **Show run** for the same dialog. It lists the runs Ensemblr keeps, newest first and grouped by day, so you can read what happened overnight. Two or more pickup runs in a row that found no ready issue are one line with their times. A command's run shows its outcome and how long it took; **Show log** opens its log, and a long log shows its end.

![The runs of a command, with the log of the latest one](images/automations-command-log.png)

A pickup's run lists the issues it started (**Started 1 of 2** when an agent didn't start), each with its link and the Workspace that got it, and keeps the ones it left out behind a line such as **13 issues skipped**, by reason. It names issues by identifier, never by title. An archived Workspace is named but can't be opened. A run that a stopped daemon left behind is **Cancelled**, and a pickup run that left a Workspace without a working agent is **Failed**. A pickup run also fails if a tracker couldn't be read, while the other trackers' issues still start.

![The runs of a pickup, with issues started and a night of empty runs folded](images/automations-run-record.png)

## The built-in factory

Three commands ship with Ensemblr and work on Claude Code, Codex, Pi and Muse Code. Only you or a pickup starts them, never a model on its own. They never merge a pull request, except `build` when you grant it. They are instructions to agents rather than checks in code, so your review before the merge is the last check.

Each command merges the Base branch into its own branch before it opens the pull request, and looks again once CI has finished. If the Base branch has moved by then, the run merges it in, resolves any conflicts, runs the gates, has its conflict resolutions reviewed, pushes and waits for CI again. After two of these rounds it leaves a Base branch that only moved alone and says so in its report. It still resolves a conflict. The report names each merge of the Base branch and how each conflict was resolved. The commands never rebase and never force a push.

### `/factory:adopt`

Prepares an existing repository as one pull request and changes no app code. It writes `AGENTS.md`, `.ensemblr-factory/verify.md` and `.ensemblr/settings.toml`, including the pickups and the `[linear]` or `[kaneo]` lists, and creates missing GitHub and GitLab labels. If the repository has no CI file and you agree, it writes one for the app too. [Set up the factory](#set-up-the-factory) has the steps.

### `/factory:maintain`

`/factory:maintain <implement|explore> [issue URL…]` works on issues, from a pickup or typed in a chat with URLs or issues attached with `#`.

- `explore` triages one issue or a batch and writes no code. Each issue gets one comment and a verdict: ready (with acceptance criteria), needs a person, nothing left to do, duplicate or out of scope. Ready issues move to the `implement` marker. An untouched issue with nothing left to do or out of scope moves to Canceled, and a duplicate moves to Duplicate with a link to the original. On GitHub and GitLab, it closes these untouched issues, including duplicates. The rest are parked. It never completes an issue. On a Kaneo board without a Canceled column, it parks instead of closing. Two or more ready issues for the same place go under one master issue, "Triage batch: …", so one pull request builds them. On GitHub and GitLab, an issue by someone who can't write to the repository is never marked ready: you set the marker.
- `implement` turns one issue, or a master with its sub-issues, into a pull request, runs the gates, verifies, reviews, comments and moves the issue to In Review. The pull request stays a draft while something is open. It never changes CI files, `.ensemblr/`, `AGENTS.md` or `CLAUDE.md`. When blocked it comments why and gives the issue its marker back.

### `/factory:build`

`/factory:build [--pack <id>] [--fast] [--merge] <spec | issue | figma-url | site-url [source-repo]>` turns one source into a whole app in this repository, as one pull request. Start it in a chat of your own, with delegation on, after creating the remote repository. The repository must be empty (at most a README, license and `.gitignore`), or adopted with the `generic` pack and a scaffold command, with one commit on its default branch. It asks its questions once, after the plan, then works without you. `--fast` uses fewer agents and review rounds. It needs 10 GB of free disk space (20 GB for `gpui-desktop`) and refuses to run in Read only.

### Packs

A pack is a stack definition: scaffold, gates, visual checks and scripts. `adopt` proposes the one it detects, and `build` takes `--pack`, else the one `AGENTS.md` names, else one that fits the source. You can't add your own.

| Pack | For |
| --- | --- |
| `generic` | An existing repository on any stack. |
| `next-app` | Next.js App Router on Bun with TypeScript and Tailwind v4, no CMS. |
| `gpui-desktop` | A Rust desktop app on GPUI Kit with a Nix dev shell. |

## See also

- [Orchestration](orchestration.md): sub-agents, Child worktrees and the Compute queue.
- [Integrations](integrations.md): Linear, Kaneo and which issues belong to a repository.
- [Environments](environments.md): the Fleet.
- [Terminals](terminals.md): run scripts and `.ensemblr/settings.toml`.
