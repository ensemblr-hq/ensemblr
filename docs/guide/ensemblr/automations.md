# Automations

This page covers a Project's automations: how the repository declares them, how you turn them on, which Machine runs them, commands and issue pickup, and the built-in factory commands.

## What an automation is

An automation is one `[automations.<name>]` block in a repository's `.ensemblr/settings.toml`. It does one thing on an interval once you have turned it on. It is either a command (a shell command) or an issue pickup (it starts agents on issues that are ready).

The daemon runs automations, so they run with no app window open. Nothing runs until you turn it on. No agent can turn one on, run one or choose the Machine: only the app and the CLI can.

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

A name is 1 to 64 ASCII letters, digits and hyphens. A block is skipped, without affecting the others, when its name is bad, when it mixes command and pickup keys, when it lacks a valid `every` or its whole action, or when `max_active` or `batch` can't be used. The **Issue pickup** section lists skipped blocks with the reason. An unknown key is reported, and the block still counts.

### Where the file is read from

Ensemblr reads automations from the tip of the Base branch on the remote, never from a working tree. An edit in a Workspace, or a merge you haven't pushed, changes nothing. The Base branch is `git.branch_from` from the settings, else the remote's HEAD, else `main`, else `master`.

The branch is fetched right before every run, so a merged change to an automation that is on counts by its next run. The fetch can't ask for a password and has 60 seconds. A failed fetch is recorded as a run, **Fetch failed**, and runs nothing. The file must be a regular UTF-8 TOML file of at most 1 MiB.

## Turn one on

1. Open **Settings**, pick the repository in the sidebar's **Repository** group, and open **Scripts**.
2. Find the row: pickups are under **Issue pickup**, commands under **Automations**.
3. Turn the row's switch on.

![The Automations section of the Scripts pane with a command automation off and another on](images/automations-commands.png)

There is no confirmation dialog, because the row shows everything you approve. The first run comes one full `every` later. A block that exists only in a Workspace shows **Not merged** and can't be turned on. Turning on is refused, and the new text shown, if one of these changed in the meantime: the command, or a pickup's marker, prompt, Issue links or repository. A change to `every`, `timeout`, `max_active` or `batch` doesn't stop it, so check those in the file. A pickup also needs its repository to be identifiable.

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
| `ensemblr automation machine set <member>` | Chooses a Machine, after asking. It turns nothing on. |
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

The row then shows **Changed** and the reason. A change of picks made on another Machine counts once it reaches the Machine that runs your automations; until then that Machine uses the list you approved. Approvals are kept on each Machine. Leaving a Fleet turns every automation on that Machine off, and removing the Project deletes its automation records.

## Which Machine runs them

Outside a Fleet, a Machine runs what you turned on there. In a Fleet, exactly one Machine you choose runs automations, for every repository and both kinds. With none chosen, or with the chosen one off, nothing runs, and nothing moves to another Machine by itself. If two Machines that can't reach each other were each given a different choice, both can run automations until they meet. A Machine you reach over SSH only, outside the Fleet, runs what is turned on there.

**Where automations run**, in the repository's Scripts pane, names the Machine. **Change** or **Choose a Machine** leads to **Settings → Environments → Fleet → Automations run on**.

![Where automations run: studio is chosen, with each Machine's At once choice](images/automations-where-run.png)

![Where automations run with no Machine chosen and a Choose a Machine button](images/automations-no-machine.png)

![The Automations run on card with Limits of this choice open](images/automations-runs-on.png)

![The Machine menu of Automations run on, with ci-mac, build-box and studio](images/automations-runs-on-menu.png)

Choosing a Machine opens **Run automations on {machine}?**. It lists every automation that Machine can run, by repository, with its command or prompt, interval, marker, Issue links and repository. What is on there already, or runs unchanged in the same form on the Machine chosen now, is ticked. **Run on {machine}** turns the ticked ones on there and the others off, then chooses the Machine. If one is refused, nothing is chosen, although switches before it have already been turned.

![The dialog Run automations on studio, listing automations by repository with checkboxes](images/automations-choose-machine.png)

The old Machine stops first, and work it already started runs to its end. The new one starts nothing until then. If the old Machine can't be reached or needs an update, **It won't come back** stops the wait after a confirmation. A Machine you gave up on can still start automations until it reaches your Fleet again.

![Automations run on, waiting for build-box to stop, with It won't come back](images/automations-runs-on-waiting.png)

![The confirmation to stop waiting for build-box](images/automations-give-up.png)

Removing the chosen Machine from the Fleet stops automations until you choose another one.

![The dialog that removes studio from the Fleet, saying automations stop until you choose another Machine](images/automations-fleet-remove.png)

After an upgrade from a version where every Machine could run them, a notice says that your automations have stopped, with **Choose a Machine**.

![The notice that automations have stopped, with a Choose a Machine button](images/automations-notice.png)

## Intervals and Run now

The daemon checks every 30 seconds, so a run can start up to half a minute late. The interval counts from the last start, not from the end of the run. Runs missed while the daemon was stopped or the Machine asleep are made up by one run.

A Project has one run at a time, across all its automations. One that falls due during another run of the Project is skipped and waits a full interval. When several are due together, the one that ran longest ago goes first.

**Run now** works on an automation that is on and unchanged, on the Machine that runs automations, while no run holds the Project. It fetches first and restarts the interval.

## Command automations

The command runs in a checkout Ensemblr keeps for the Project's automations, at the Base branch's remote tip, not in one of your Workspaces. Tracked files are reset before each run; files git doesn't track can stay from earlier runs, but the checkout overwrites one whose path the Base branch now tracks. Keep anything you need somewhere else.

It waits in the [Compute queue](orchestration.md#the-compute-queue) like any heavy command, in a lane of its own for the Project. It gets the Project's variables and Secrets, plus `ENSEMBLR_PROJECT_ID`, `ENSEMBLR_AUTOMATION`, `ENSEMBLR_CONTROL_URL` and `ENSEMBLR_CONTROL_TOKEN`, a token that reaches only this Project and ends with the run. After `timeout` it is stopped and the run is **Timed out**. Exit code 0 is **Succeeded**. Ensemblr also removes Secret values from the log, but only literal values of four bytes or more. A shorter or transformed value stays, so don't print secrets.

![The Compute queue with two automation jobs and one ordinary job](images/automations-queue.png)

![The card of an automation's job: Queued by Automation, Belongs to, its last run and usage](images/automations-queue-card.png)

## Issue pickup

![The Issue pickup section: the lists it takes issues from, and two pickups](images/automations-pickups.png)

On each run, a pickup asks the trackers for open issues with its marker, skips those that a live Workspace on this Machine already holds, and orders the rest by priority (urgent first, none last), then by oldest update. While there is a free place it makes a Workspace for an issue and starts one Session there. A run reads at most 1000 issues per tracker. With no issue ready it starts no agent and spends no tokens. The pickup writes nothing to a tracker: the agent moves the issue.

The Session is a root Orchestrator with AFK on and Plan Mode off, in the Permission mode set for the repository on that Machine, else the app's default; a mode picked in one Workspace doesn't carry over. It runs on your default model, or, if that is a frontier model, a standard model of the same Harness. Its first message is the prompt followed by the issue as a chip; in a slash command the Harness gets the issue's URL. The Workspace is named after the issue's identifier, its setup script runs, and the chat tab's tooltip says **Started by automation** and the pickup's name. A Session that fails isn't tried again, since its Workspace holds the issue. To retry, archive the Workspace while the issue is still marked.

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

Linear and Kaneo need a scope, and with an empty one pickup takes no issue there, although the Backlog then shows every issue. The scope is the list in effect under [**Settings → Repository → Issues**](integrations.md#which-issues-belong-to-which-repository): your pick if you made one, else the file's `[linear]` and `[kaneo]`, tracker by tracker. A change to the file counts once it is merged into the Base branch and pushed. `linear.teams` takes keys or ids, `linear.projects` names or ids, `kaneo.projects` keys or ids. With both Linear lists an issue must match both.

The **Issues from** card shows the teams and projects in effect and says when your pick is used in place of the file's. **Add team**, **Add Linear project** and **Add Kaneo project** edit the file's lists.

![The Add team menu with one team left to add](images/automations-add-team.png)

![The Add Linear project menu with two projects](images/automations-add-linear-project.png)

![The Add Kaneo project menu with two projects](images/automations-add-kaneo-project.png)

`ensemblr automation enable` prints the scope too, as does the dialog that chooses the Machine. Turning a pickup on approves your pick.

![Issues from with a pick made under Issues: the picked team and project, and the file's list marked as not used](images/automations-pickups-picked.png)

GitHub and GitLab need no scope: issues come from the repository's own remote, or from the upstream with `git.show_upstream_issues`. `git.forge = "none"` stops asking the forge. If the forge can't be identified, Linear and Kaneo issues still start but the run fails. A key or name found in two Linear organizations is skipped with a notice, so use the id. If one connected account of a tracker can't be read, none of that tracker's issues start in that run.

The Machine that runs automations needs the tracker accounts and a signed-in `gh` or `glab`. **Where automations run** says what a Machine lacks.

### One Session for all ready issues

For work that looks at issues side by side, such as triage, set `batch = true`, or turn on **Take ready issues together** in the pickup's form. A run then opens one Workspace and gives all free ready issues to one Session, up to 20 at a time. The rest are listed as **Over the limit** and a later run takes them.

While that Session works the block starts no other, and issues that become ready wait and are taken together. A batch takes one place of the limit. Its issues stay in the Backlog and merging its pull request completes none of them, so say in the prompt how to move them. A failed batch holds its issues until its Workspace is archived.

### When one pickup hands an issue to another

One block can triage an issue and another can build it. The other block must have another name and another ready marker. When a Session started by one block stops working, the Project's other blocks that are on run at the daemon's next look, about 30 seconds, instead of waiting for their interval. A Session that failed doesn't do this; its issue is handed on at the interval. After a daemon restart the interval decides.

### When a pickup's Workspace is archived

About 30 seconds after a Session is done, its pickup reads the trackers once more, without starting an agent. The row then says **checked for archive**. If none of the Workspace's issues is still marked ready for that pickup, Ensemblr archives the Workspace, which deletes the files git ignores, except `.context/` and those that **Files to copy** covers. Handed on, parked and closed all count as no longer marked. A batch with one issue still marked stays whole.

The Workspace stays if:

- something in it is still running or waiting, including a queued message, an open plan, an unfinished goal or an armed **Continue at reset**
- it holds uncommitted files, commits the Base branch lacks, or has had a pull or merge request
- any Session in it was sent a second message
- you used it: pinned it, left it open, added a chat, restored it from the archive, or it has a live Child worktree
- another pickup had already made a Workspace for one of its issues, as when a build block takes over from triage
- its Session failed, was stopped or ended without an answer
- the run failed or couldn't read everything, for example because a tracker isn't connected or none has the marker

The block also has to be on and unchanged, on the Machine that runs automations.

### Add or edit a pickup in the app

**Add pickup** and **Edit** write to the `settings.toml` of the Workspace the Scripts pane writes to, so the change counts once that branch is merged. They are missing when there is no such Workspace or the file doesn't parse. Command automations have no form; write them in the file.

![The Add an issue pickup dialog](images/automations-add-pickup.png)

The dialog asks for a **Name** (only when adding), the **Ready status**, **Ready label** or **Ready status or label** with a **Choose** menu, the **Prompt**, **Every** (starts at `15m`), **At most** and **Take ready issues together**. **Choose** lists open statuses only: no completed, canceled or duplicate Linear status and no final Kaneo column. Labels are listed as before. A saved marker that names a closed status keeps its text, and a line under the field says so, as in **Linear has no open status with this name.**

![The Edit dialog of a pickup with Take ready issues together on](images/automations-edit-pickup.png)

![The Choose menu of the ready marker, with Linear statuses and GitHub labels](images/automations-marker-menu.png)

Changing the marker or prompt of a pickup that is on turns it off when merged. The row shows what changes under **After {branch} merges:**.

![A pickup row showing the values it will have after its branch merges](images/automations-pickup-unmerged.png)

The row's **⋯** menu has **Remove…**, and **Keep It** after a removal that isn't merged. A removed pickup runs until the removal is merged.

![A pickup row's menu with Remove](images/automations-row-menu-remove.png)

![The menu of a removed pickup with Keep It](images/automations-row-menu-keep.png)

![The confirmation to remove a pickup](images/automations-remove-pickup.png)

## Limits

`max_active` is the most pickup Sessions of one Project at work at once, counted over all its pickups (default 2). A Session is at work while it starts, runs, waits for you or for a plan review, or waits out a usage limit with **Continue at reset** armed. A finished or failed Session frees its place, and its Workspace still holds the issue.

Each Machine can have its own limit, 1 to 10, that replaces `max_active` for every repository there, each still counted by itself. Set it under **Where automations run**, in **At once** (**As set** means what each repository says), or with `ensemblr automation limit`. No single limit covers all repositories together.

![The At once menu under Where automations run, with As set and 1 to 10, and 6 ticked](images/automations-at-once.png)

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

A command's **Show log** opens **Latest run of {name}**; a long log shows its end.

![The latest run of a command, showing the end of its log](images/automations-command-log.png)

A pickup's **Show run** lists what it **Started** (issue and Workspace) and what it **Left out**, by reason. It names issues by identifier, never by title. The app shows only the latest run; use `ensemblr automation log <name> --project <p> --run <id>` for older ones. A run that a stopped daemon left behind is **Cancelled**, and a pickup run that left a Workspace without a working agent is **Failed**. A pickup run also fails if a tracker couldn't be read, while the other trackers' issues still start.

![The latest run of a pickup, with issues started and left out](images/automations-run-record.png)

## The built-in factory

Three commands ship with Ensemblr and work on Claude Code, Codex and Pi. Only you or a pickup starts them, never a model on its own. They never merge a pull request, except `build` when you grant it. They are instructions to agents rather than checks in code, so your review before the merge is the last check.

### `/factory:adopt`

Prepares an existing repository as one pull request and changes no app code. It asks once about the pack, the trackers and their scope, the two ready markers (it proposes `Needs triage` and `Ready for agent`) and the gates. It writes `AGENTS.md`, `.ensemblr-factory/verify.md` and `.ensemblr/settings.toml`, including the pickups `explore` and `implement`, and creates missing GitHub and GitLab labels. If the repository has no CI file and you agree, it writes one for the app too. Missing Linear or Kaneo statuses you create yourself. It needs a clean `git status`, an `origin` and a signed-in `gh` or `glab`. Afterwards: create any missing statuses, merge, choose the Machine and turn on `explore` and `implement`.

Anyone who can set a marker can start an agent on your Machine, so think about that in a public repository.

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
