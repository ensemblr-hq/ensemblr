# Integrations

Ensemblr works with GitHub, Linear and Infisical, and it lets Concierge drive it on the same computer. This page covers each one: how to connect it, what it adds to the window, and what happens when it is missing or fails.

Credentials stay on the computer they were entered on, unless you copy a sign-in to another Environment with **Copy Sign-in to…**, which sends it over your connection to that Machine (see [Environments](environments.md)). Ensemblr keeps them in the system keyring (see [Secret storage](#secret-storage)) and never writes one to `.ensemblr/settings.toml`.

## GitHub through `gh`

Ensemblr talks to GitHub only through the GitHub CLI, `gh`, and git. It does not ask for a GitHub token of its own. Whatever account `gh` is signed in to is the account Ensemblr uses.

Two setup checks cover it: **GitHub CLI** (is `gh` installed) and **GitHub sign-in**. When one fails, the Setup screen offers the matching fix: install `gh` (through Homebrew, or by downloading it from GitHub's releases and checking its signature) or open `gh`'s sign-in in your browser. See [Settings](settings.md) for the Fix, Install and Sign-in buttons. You can also sign in yourself with `gh auth login` in a terminal.

What `gh` powers:

- **Cloning and publishing.** **Open GitHub Project…** lists your repositories to clone, or takes a URL. A new Project can be published to GitHub as a repository. If `gh` is missing or signed out, the Project stays on this computer and a notice says why.
- **Pull requests and checks.** Creating, reading and merging pull requests, and their checks, all run through `gh`. A repository with no GitHub remote has no pull requests in Ensemblr. [Review](review.md) covers the pull request flow.
- **Issues.** GitHub issues appear in the Board's Backlog and in the New Workspace dialog (see [Tracker issues](#tracker-issues)). Merging a pull request closes the GitHub issue its Workspace was created from, with `gh issue close --reason completed`. An issue that is already closed is left alone.
- **Forks.** In a fork, the repository's **Upstream issues** setting (under **Push and issues**) makes issues come from the repository it was forked from.

When `gh` fails, the pull request or issue surface says so: GitHub's CLI isn't signed in, GitHub is limiting requests, or `gh` failed and Ensemblr's log says why. Issues you already fetched stay on screen, marked as the last ones fetched.

## Linear

Linear gives Ensemblr issues to read, edit and start Workspaces from. It is optional. Without it, Workspaces don't link to Linear issues.

### Connect Linear

You can connect Linear from the setup wizard (**Connect Linear**, which you may skip and do later), or from **Settings**, **Integrations**, **Linear**. **Integrations…** in the app menu opens that pane, and so does **Settings: Integrations** in the command palette.

1. Choose a secret store first (see [Secret storage](#secret-storage)). Linear's tokens need one, and the button says **Choose a secret store above first** until you do.
2. Click **Connect Linear**. Ensemblr opens Linear's sign-in in your browser and waits for it on a local callback port.
3. Approve access in the browser. Ensemblr asks for read and write access.

Each Linear organization is its own account, and the section lists the organizations connected on this computer. Connect Linear again to add another organization. An account shows **Signed in as** your name with a state: **Connected**, or **Reconnect required** when Linear no longer accepts the token. **Reconnect** signs in again, and **Disconnect** is next to it. **Cancel sign-in** stops a sign-in in progress.

**Disconnect** asks for confirmation and then removes the account's token and cached issues from this computer. Ensemblr also asks Linear to revoke the token. If Linear doesn't confirm that, a notice says the account was removed here but not confirmed revoked there.

Sign-in failures are named: timed out, denied, canceled, or no free local callback port. If the build has no Linear app configured, the section says **This build has no Linear app to sign in with** and points to the `app.linear.clientId` setting in `config.json`.

### The Issues view

Once an account is connected, a **Linear** row appears in the sidebar. The view lists issues on the left and the open issue on the right.

- **Search title or number** searches Linear itself. **Clear search** and **Reset filters** undo your narrowing.
- The toolbar filters by **Organization**, **Team**, **State** (**Triage**, **Backlog**, **Unstarted**, **Started**, **Completed**, **Canceled**, **Open**) and **Assignee** (**Assigned to me**, **Unassigned**, or a person).
- **Reload issues from Linear** refreshes the list. Ensemblr fetches when something asks, and doesn't poll.
- Pick an issue to read its **Description**, **Priority** and **Comments**, with the pictures uploaded to them. **Open in Linear** opens its page.
- **Edit issue** edits the title and description in place. While editing, **State**, **Assignee** and **Priority** (**Urgent**, **High**, **Medium**, **Low**, **No priority**) are pickers, and **Save** writes what changed.

If one organization can't be read, the view shows the issues it loaded before and says so, with **Retry**. A read that touches several organizations narrows to the ones that answered.

![The Issues view with a banner saying one organization couldn't be loaded, the issue list on the left and the open issue on the right](images/integrations-linear-view.png)

### Linked issues

When you create a Workspace from an issue (see [Tracker issues](#tracker-issues) and [Workspaces](workspaces.md)), the Workspace keeps a link to it, and its header shows the issue. Three things follow from the link.

- **Open Linked Issue** in the command palette opens the issue in the Issues view when it is a Linear issue, and in your browser when the link points to a web issue from another tracker. In a Workspace not created from an issue it is unavailable: **This Workspace wasn't created from an issue.**
- The agent knows the issue. Ensemblr adds the linked issue to the instructions each turn carries, and the agent can read it with the control layer's Linear tools: `ensemblr_linear_list_issues`, `ensemblr_linear_get_issue`, `ensemblr_linear_get_metadata`, `ensemblr_linear_create_comment`, `ensemblr_linear_create_issue` and `ensemblr_linear_update_issue`. See [Orchestration](orchestration.md) for the control layer.
- Merging the Workspace's pull request closes the issue out. Ensemblr moves it to its team's completed state, **Done** when the team has one. An issue already completed or canceled is left alone. The move runs as your decision to merge, not as an agent call. If the issue's organization isn't connected on this computer, nothing moves and a notice says so; in the merge dialog, **Its Linear issue closes once Linear is connected**.

### Which issues belong to which repository

Linear issues aren't tied to a repository, so at first every connected account's issues show next to every repository. To choose which ones belong to a repository:

1. Open **Settings**, pick the repository under **Repository**, and choose **Issues**.
2. Beside **Linear**, choose **Add**.
3. Search for a Linear project or team, then press `Enter` or double-click it. Add as many as you need.

An issue belongs to the repository when its Linear project or its team is in the list. The New Workspace dialog then lists only those issues for that repository, and an issue that no repository takes is left off the Board's Backlog. A repository with an empty list still takes every issue. If you link a Linear project alone, issues that are in no Linear project don't show; add their team as well to see them.

**Remove** takes an entry out. An entry that none of your connected accounts can find stays in the list, takes no issues and says so.

What you pick works at once and writes no file. In a Fleet, every Machine uses the same list for the same repository. See [What the Fleet shares](environments.md#what-the-fleet-shares).

An open pane follows changes from your other Machines. **Add** and **Remove** change only the entry you chose, so they never undo a change made elsewhere.

If you choose issues before the repository has a git remote, only that clone uses the list, and the pane says so once there is a remote. Choose **Share** to use it for every clone and, in a Fleet, on every Machine. Any other change to the list shares it too. Removing the Project before that loses the list.

If the pane says that what was chosen can't be read, the repository takes no issues from that tracker on this computer. **Use settings.toml** clears the choice, and you can pick again.

#### A default for the team

To give everyone who clones the repository the same start, list its teams or its Linear projects in `.ensemblr/settings.toml`:

```toml
[linear]
teams = ["ENG", "design-team-id"]
projects = ["Website"]
```

Name a team by its key or its id, and a Linear project by its name or its id. Upper and lower case don't matter. When two connected organizations use the same key or name, use the id. With both lists, an issue belongs to the repository when it is in one of the projects and in one of the teams, and the pane shows which teams each project is limited to. Leave `projects` out to take every issue of the teams, or `teams` out to take the projects' issues from any team. [Terminals](terminals.md) has the full `settings.toml` reference.

The **Issues** pane shows the file's list until you change it. From then on your own list is used instead, and the two are never combined. **Use settings.toml** drops yours and goes back to the file's, on every Machine in your Fleet. If `teams` or `projects` in the file has a mistake that keeps Ensemblr from reading it, you can't change the file's list in the pane until you correct the file.

#### Issue pickup uses the same list

An automation that picks up ready issues takes Linear and Kaneo issues from the list in effect here: yours if you changed it, the file's otherwise. The repository's **Scripts** pane names the teams and projects it takes issues from and says when your list is used in place of the file's. `ensemblr automation enable` prints the same, and the dialog that chooses the Machine to run automations names the teams and projects in effect on that Machine. Turning the automation on also approves your list. When the list changes, the automation stops starting Sessions until you check the list and turn it on again. If you change the list back to the one you approved, the automation carries on by itself. A change made on another Machine in your Fleet counts once it reaches the Machine that runs your automations. Until then, that Machine keeps using the list you approved.

For pickup, the file's list counts once it is merged into the base branch, so an edit in a Workspace changes nothing yet. With an empty list, pickup takes no Linear or Kaneo issues at all, because it would start an agent on each one.

#### One Session for all ready issues

An issue pickup normally opens a Workspace and starts a Session for each ready issue. For work that looks at issues side by side, such as triage, turn on the batch switch in the pickup's form, or add `batch = true` to its block in `.ensemblr/settings.toml`. A run then opens one Workspace and gives all the ready issues to one Session, up to 20 at a time.

Issues that become ready while that Session works wait until it is done, and the next run takes them together. They stay in the Backlog the whole time. Merging the Workspace's pull request completes none of them, so tell the Session in the prompt how to move them. To have the pickup start an issue again, archive the batch's Workspace while the issue is still marked ready.

#### When one pickup hands an issue to another

One block can triage an issue and another can build it. When a Session started by one block stops working, the Project's blocks with another ready marker run at once instead of waiting for their interval. A Session that failed doesn't do this; its issue is handed on at the interval.

#### When Ensemblr archives a pickup's Workspace

After a Session is done, the next run of its pickup reads the trackers again. If none of the Workspace's issues is still marked ready for that pickup, Ensemblr archives the Workspace. A triage Workspace goes once every one of its issues has left the triage status, whether it was handed on, parked or closed. What the triage said is on the issue and in History. A batch with one issue still marked stays whole.

The Workspace also stays if:

- something in it is still running, or it holds uncommitted files, commits or a pull request
- any of its Sessions was sent a second message
- you have used it: pinned it, left it open, added a chat or restored it from the archive
- another pickup had already made a Workspace for one of its issues, as when a build block takes over from triage
- its Session failed, was stopped or ended without an answer
- the run failed, or couldn't read everything it should have, for example because a tracker isn't connected or no tracker has the marker

### Work on issue from Linear

Linear's desktop app can run a command of your choice from an issue's **Work on issue** menu. Ensemblr supplies that command, so **Work on issue → Custom script** opens the issue here: a new Workspace, selected, with the window in front and the issue in a draft. Nothing is sent to an agent. You pick the model and press Send. Linear's own prompt is ignored, because the draft already attaches the issue.

Linear doesn't ship a Linux app. A Linux port of it that reads `~/.linear/coding-tools.json` and runs the same command works the same way, and everything below applies on macOS and Linux alike.

#### Set it up

1. Write Linear's file in one of two ways: click **Set up** in **Settings**, **Integrations**, **Linear**, **Work on issue from Linear**, or run `ensemblr linear setup-script` (see [the command line](cli.md#integrations)).
2. In Linear, turn on **Custom script** in its [coding tools settings](https://linear.app/settings/account/code-and-reviews/coding-tools). Ensemblr can't do this part. Linear keeps that switch itself.

Ensemblr writes one entry, `openIssue`, in `~/.linear/coding-tools.json`:

```json
{
  "openIssue": {
    "path": "/Applications/Ensemblr.app/Contents/MacOS/ensemblr-cli",
    "args": ["linear", "open"],
    "env": ["LINEAR_ISSUE_IDENTIFIER", "LINEAR_WORK_DIR"]
  }
}
```

`path` is this install's `ensemblr` command, the one beside the daemon. In the Linux AppImage it is the AppImage file itself, and `args` start with `"cli"`: `["cli", "linear", "open"]`. An AppImage running unpacked, on a computer without FUSE, gets `/usr/bin/env` as `path` and `["APPIMAGE_EXTRACT_AND_RUN=1", "NO_CLEANUP=1", "<the AppImage>", "cli", "linear", "open"]` as `args`. `NO_CLEANUP=1` keeps the command from deleting the unpacked files of an Ensemblr window that is already open. An entry an earlier version wrote with `--appimage-extract-and-run` shows **Update**.

Writing keeps every other key in the file and the order Linear wrote them in. It creates `~/.linear/` when that folder is missing. Ensemblr copies the file to `coding-tools.json.bak` only when it replaces another program's command, and writes nothing when the entry is already this install's. A file that isn't valid JSON is refused and left as it is.

Replacing another program's command always asks first. The question names that command's path and the backup. `ensemblr linear setup-script` refuses to replace it unless you give `--replace`.

If you set up Work on issue before the macOS CLI was renamed to
`ensemblr-cli`, use **Update** to refresh the saved path.

The row shows what the file holds now:

| The file | The row says | Button |
| --- | --- | --- |
| Has no `openIssue` entry, or doesn't exist | Set up Linear's Custom script to open issues here | **Set up** |
| Runs this install's command | Custom script opens issues here | **Set up again** |
| Runs an Ensemblr at another path, such as a moved app or a developer build | Custom script runs an Ensemblr at that path | **Update** |
| Runs another program's command | Custom script runs that command, named by its path | **Replace**, after a question that names the command and the `coding-tools.json.bak` copy |
| Isn't valid JSON, or `openIssue` isn't an object | The file at its path can't be read, and Ensemblr leaves it alone | None |

Where a path matters, the row names it in its text.

#### What happens when you pick it

Linear runs `ensemblr linear open` with the issue's identifier and the folder you picked in Linear. The command sends one request to this computer's daemon and brings the app forward. If the app isn't running, it starts it: with `open -a` on macOS, and on Linux with the AppImage or the `ensemblr-app` beside the command. On Linux a running app raises its own window. A compositor that refuses focus to a window that didn't ask for it may only mark the window as wanting attention.

The daemon then:

1. Finds the issue by its identifier in every connected Linear account.
2. Opens the Workspace that was already created from that issue, if one is live. It makes no second Workspace and adds no new draft.
3. Otherwise picks the Project, creates the Workspace the way dragging the issue out of the Backlog does (same branch, name, check that the repository takes the issue, and link to it), and puts the issue in a draft.

#### How the Project is chosen

The folder Linear passes decides first. It matches the Project whose checkout contains the folder, or whose Workspaces' worktrees do. Without a match, the Project is the single one whose Linear list has the issue's team or Linear project (see [Which issues belong to which repository](#which-issues-belong-to-which-repository)). A Project with an empty list doesn't count in this step.

A Project with a list still takes only the issues in it when the folder picked the Project. Any other issue is refused.

#### When it is refused

Linear shows nothing a script prints, so the app shows the reason itself, in a toast over the window it brings forward. `ensemblr linear open` also exits 1 with the same reason on standard error. The reasons:

- Linear isn't connected, or no connected organization has the issue.
- More than one connected organization has the issue. Open it from the Issues view instead.
- No Project fits: the folder isn't in a Project and no Project's list has the issue's team or Linear project.
- Several Projects fit. The toast names them. Choose a folder inside one of them in Linear.
- The Project doesn't take the issue.

If the app isn't connected to the daemon when a refusal happens, the daemon holds the last one for 60 seconds and hands it to the next app that connects.

Linear also passes the issue's branch name, its project name, a pull request comment id and the tool command. Ensemblr ignores all four. Every Workspace follows `git.branchPrefix`, and a pull request comment id has nowhere to go yet.

## Infisical

Infisical supplies a repository's secrets to the terminals and scripts Ensemblr starts. You set it up in three parts: a place to keep credentials, a Machine Identity per Infisical instance, and a Secrets link per repository.

![The Integrations pane of Settings with the Dictation, Secret storage, Infisical and Linear sections](images/integrations-settings-pane.png)

### Secret storage

**Settings**, **Integrations** has a **Secret storage** section, which says that credentials and Secret rows stay on this computer. **Stored in** shows where they go:

| Value | Meaning |
| --- | --- |
| **System keyring** | The operating system's keyring. The default. |
| **Encrypted file (weaker)** | A file under Ensemblr's data folder. |
| **Memory only** | Nothing is kept past this run. |
| **Unavailable** | No store answered. |

When no keyring answers, saving a secret is refused until you choose **Use encrypted file** and confirm. The warning is exact: the file is encrypted, but its key is stored beside it, so anyone who can read both files can recover the secrets. While it is in use, a notice reminds you it is weaker than the system keyring. Nothing is stored this way without your confirmation.

### Machine identities

The **Infisical** section lists the identities on this computer. Each is local to the computer and reads only the Infisical projects it was granted. To add one:

1. Click **Add machine identity**.
2. Fill in **Name** (for example `production`), **Instance**, **Client ID** and **Client secret**. The instance address must start with `https://`, except for an instance on this computer. The hint lists the US and EU cloud addresses.
3. Click **Add**. Ensemblr logs in with the credentials to check them first. The client secret is sent once and never shown again.

Each identity shows its state: **Connected**, **Client credentials refused**, **Instance unreachable**, **Keyring unavailable, so its client secret couldn't be read**, or **Client secret missing: add the Machine Identity again**. **Check again** retests it. **Remove** drops the identity; projects linked through it stop getting their secrets until you add it again.

### The Secrets link

A Secrets link names an Infisical project, an environment and a path. It is set per repository, under the repository's **Secrets** pane in Settings (also reachable with **Repository Secrets…** in the command palette).

- **Project**, **Environment** and **Path** pick what to read. A path of `/` reads the environment's root folder.
- **Save link** writes the choice to `.ensemblr/settings.toml` as an `[infisical]` block (`project_id`, `environment`, and optionally `path`, `recursive` and `site_url`). The block holds no credential, so a teammate who clones the repository is already pointed at the right secrets. While the repository has no Workspace to write to, **Save link** is off, and so is **Add** for a Secret row of the Workspace scope.
- A repository that already has a `.infisical.json` shows its link as **Detected from .infisical.json**. Ensemblr never writes it back. **Save** commits the selection to `.ensemblr/settings.toml`, or **Dismiss** hides the detected link. A saved link reads **Saved in .ensemblr/settings.toml**.
- Ensemblr picks the Machine Identity whose instance matches the link. When several match, the pane says **More than one identity matches this instance** and **Choose identity** lets you decide.

![The Secrets pane of a repository showing a link detected from .infisical.json, the resolved names and the Secret rows](images/integrations-secrets-link.png)

Values are resolved only when something starts: every terminal, setup script and run script asks Infisical as it launches, and a compute-queue job when it is queued. Starting a Session never does. If Infisical doesn't answer, the launch uses the last values it returned and a notice says so. If Infisical refuses the Machine Identity, the launch gets none of its values, and the kept ones are deleted. If it has none, the process starts without its variables. If no identity on this computer can read the link, the launch gets none of its secrets, and a notice in the Workspace offers **Open Secrets settings** or hiding the notice until Ensemblr restarts.

### Secret rows

A Secret row is a name and a value you type in yourself, for secrets Infisical doesn't hold. A row has a scope:

| Scope | Reaches |
| --- | --- |
| **App** | Every Project and Workspace on this computer. |
| **Repository** | Every Workspace in this Project. |
| **Workspace** | Only the selected Workspace. |

Values are write-only. Ensemblr lists names and a **New value** field, never a stored value, and shows **Stored on this computer. The value stays hidden.** Using an existing name replaces its value. Names look like `API_KEY`; names starting with `ENSEMBLR_` are reserved. **Delete** removes a row and its value for good.

When a process gets the same name from more than one place, the later source wins: Infisical, then plain environment variables, then Secret rows (App, then Repository, then Workspace). Ensemblr's own `ENSEMBLR_` variables come last. Every value resolved for a process of four or more bytes is also redacted from terminal output Ensemblr reads.

## Tracker issues

Tracker issues are the issues Ensemblr pulls in from GitHub and Linear, so you can start a Workspace from one. They show in two places: the Board's **Backlog** column and the **New Workspace from issue** dialog.

The Backlog holds:

- each Project's repository's open GitHub issues that nobody is assigned to, and
- the unstarted issues of every connected Linear account,

minus any you dismissed and any issue a live Workspace was created from. A Linear issue appears for each repository that takes it. A repository takes every issue until you choose which ones belong to it (see [Which issues belong to which repository](#which-issues-belong-to-which-repository)).

The Backlog toolbar filters by **Source** (**All issues**, **Linear**, **GitHub**), **Assignee** (**Anyone**, **Me**, **Unassigned**) and, when Linear issues of several teams are present, by team. **Sort by** is **Priority** or **Last updated**. **Refresh issues** reloads every source at once and shows when the data was last updated. A source older than five minutes refreshes as the Board opens. When a source fails (`gh` missing or signed out, GitHub rate limited, Linear not answering), a banner names it and the Backlog keeps the last issues it fetched.

![The Board's Backlog column holding three GitHub issues, each with its priority and assignee](images/integrations-backlog-issues.png)

On a card:

1. **Open in Linear** or **Open in GitHub** opens the issue's page.
2. **Create Workspace from Issue…** creates a Workspace for it. If several repositories take the issue, Ensemblr asks **Which repository is this for?**
3. **Dismiss from Backlog** hides it on this computer only. The issue itself isn't touched.

The **New Workspace from issue** dialog has the same issues in a searchable list with a **Repository** picker, and **Create Workspace** starts the Workspace. A Workspace created from an issue starts with the issue linked (see [Linked issues](#linked-issues)).

## Other trackers

Ensemblr supports GitHub and Linear as issue trackers and no others. There is no Jira, GitLab or other tracker integration. A repository with no GitHub remote shows only its Linear issues.

## Ensemblr Bridge and Concierge

The Ensemblr Bridge lets a Concierge Task supervise repository work in Ensemblr on the same computer. Concierge, the other app in this repository, owns the controls that turn it on; this section describes what Ensemblr does with them. The Bridge works only with the released Ensemblr (the Release channel) and only between two programs on one computer.

### How the two apps meet

When Ensemblr's daemon starts, it writes a control file, `control.json`, with owner-only permissions (`0600`). It sits beside Ensemblr's socket: under `$XDG_RUNTIME_DIR/ensemblr/` on Linux and `~/Library/Application Support/Ensemblr/` on macOS. The file holds the address of Ensemblr's control server, which listens on this computer's loopback only, and a **Bridge token**. Only Concierge's daemon reads the file. Concierge never depends on Ensemblr's code; the two talk over loopback HTTP and this one file.

The Bridge token lets Concierge:

- list your Projects so you can link them,
- mint, renew and release a token for each Concierge Task, which is what a Task's agent uses to drive Ensemblr,
- permit one exact app-settings change you approved in Concierge, and
- collect messages Ensemblr's agents send to Concierge.

### Linked Ensemblr Projects

You choose which Ensemblr Projects a Concierge Task can reach, in Concierge: you link an Ensemblr Project to a Concierge Project or to a single Task. These are Linked Ensemblr Projects, and a Task reaches the union of its Project's links and its own. See the Concierge guide's [Connectors](../concierge/connectors.md) page for the Ensemblr Connector and where the links are set.

On Ensemblr's side the limit is enforced by the token: a Concierge Task's token reaches only its linked Projects, and Ensemblr's own `ensemblr_list_projects` and `ensemblr_list_workspaces` show it only those. The Concierge has no Workspace of its own, so each call that acts on a Workspace names one. Several tools are withheld from it, among them writing to a terminal and the compute-queue tools. See [Orchestration](orchestration.md) for the control layer and `apps/ensemblr/docs/control-tools.md` for the full tool reference.

A Task token is a 120-second lease. Concierge renews it while the Task's agent process lives, and releases it when the process stops. An expired or released token is refused and must be minted again. If Ensemblr has none of the Projects a Task links, nothing is minted.

### Changing settings from Concierge

A Concierge Task can read and change Ensemblr's app settings, including a **Concierge** section of settings. Concierge asks you first. After you approve, the Bridge token grants a permit for that one change, which expires after 120 seconds and works once, for exactly the change you approved. Ensemblr then applies it without opening its own prompt.

### Messages from Ensemblr's agents to Concierge

An agent in Ensemblr can send Concierge a message with `ensemblr_message_concierge`, with a reason: `need_decision`, `blocked`, `brief_wrong`, `progress` or `done`. The Session's timeline shows **Messaging Concierge** and then **Messaged Concierge**. A message reaches the Concierge Task that started the agent's tree. If none did, it reaches the Bridge Task you picked in Concierge's settings, and waits while that Task is busy.

Ensemblr keeps a message only while Concierge is listening. With no Concierge listening, the call fails with `not-found`, nothing is stored, and the agent puts what it meant to say in its final message instead. A Session may send 10 messages, and 3 a minute, each at most 4000 characters.

If Concierge isn't running or the Bridge isn't turned on in Concierge, nothing here applies, and Ensemblr works as usual.

## See also

- [Settings](settings.md): Integrations, Secrets and setup checks, the Fix, Install and Sign-in buttons
- [Workspaces](workspaces.md): creating a Workspace from an issue, the Board and its Backlog
- [Review](review.md): pull requests, checks and merging through `gh`
- [Orchestration](orchestration.md): the control layer that Linear tools and the Bridge use
- [Terminals](terminals.md): scripts that receive secrets, and the `settings.toml` reference
- [Environments](environments.md): **Copy Sign-in to…**, which copies a sign-in to another Environment

## Kaneo

[Connect a Kaneo account](kaneo.md) with an API key or a browser sign-in, and choose
which Kaneo projects a repository takes issues from.
