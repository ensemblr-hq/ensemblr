# Integrations

Ensemblr works with GitHub, GitLab, Linear, Kaneo and Infisical, and it lets Concierge drive it on the same computer. This page covers each one: how to connect it, what it adds to the window, and what happens when it is missing or fails.

Outside a Fleet, credentials stay on the computer they were entered on unless you use **Copy Sign-in to…** (see [Environments](environments.md)). In a Fleet, every Machine shares your Linear, Kaneo and Infisical accounts, and your App and Repository Secret rows except those marked **Only on this Machine**. Ensemblr keeps them in the system keyring (see [Secret storage](#secret-storage)) and never writes one to `.ensemblr/settings.toml`.

![The Copy sign-in dialog, listing the sign-ins on this computer and the computer to give one to](images/integrations-copy-sign-in.png)

## GitHub through `gh`

Ensemblr talks to GitHub only through the GitHub CLI, `gh`, and git. It does not ask for a GitHub token of its own. Whatever account `gh` is signed in to is the account Ensemblr uses. GitLab works the same way through its CLI, `glab`; see [GitLab](gitlab.md).

Two setup checks cover it: **GitHub CLI** (is `gh` installed) and **GitHub sign-in**. When one fails, the Setup screen offers the matching fix: install `gh` (through Homebrew, or by downloading it from GitHub's releases and checking its signature) or open `gh`'s sign-in in your browser. See [Settings](settings.md) for the Fix, Install and Sign-in buttons. You can also sign in yourself with `gh auth login` in a terminal.

What `gh` powers:

- **Cloning and publishing.** **Open Repository…** lists your repositories to clone, or takes a URL. **Quick Start…** can publish a new Project to GitHub or GitLab. With no forge signed in, the dialog says the Project **Stays on this computer** and why. If publishing fails, the local Project is kept and a notice says so.
- **Pull requests and checks.** Creating, reading and merging pull requests, and their checks, all run through `gh`. A repository with no GitHub remote has no pull requests in Ensemblr. [Review](review.md) covers the pull request flow.
- **Issues.** The [Issues view](#the-issues-view) lists the open issues of each repository, and you can edit them there. Open GitHub issues that nobody is assigned to, up to the 100 most recently updated in each repository, appear in the Board's Backlog and in the **New Workspace from issue** dialog (see [Tracker issues](#tracker-issues)). Merging a pull request closes the GitHub issue its Workspace was created from, with `gh issue close --reason completed`. An issue that is already closed is left alone.
- **Forks.** In a fork, the repository's **Upstream issues** setting (under **Push and issues**) makes issues come from the repository it was forked from.

When `gh` fails, the pull request or issue surface says so: GitHub's CLI isn't signed in, GitHub is limiting requests, or `gh` failed and Ensemblr's log says why. Issues you already fetched stay on screen, marked as the last ones fetched.

## Linear

Linear gives Ensemblr issues to read, edit and start Workspaces from. It is optional. Without it, Workspaces don't link to Linear issues.

### Connect Linear

You can connect Linear from the setup wizard's optional **Trackers** step (**Connect Linear**), or from **Settings**, **Integrations**, **Linear**. **Integrations…** in the app menu opens that pane, and so does **Settings: Integrations** in the command palette.

![The setup wizard's Trackers step, with Connect Linear and Connect Kaneo](images/integrations-trackers-step.png)

1. Choose a secret store first (see [Secret storage](#secret-storage)). Linear's tokens need one, and the button says **Choose a secret store above first** until you do.
2. Click **Connect Linear**. Ensemblr opens Linear's sign-in in your browser and waits for it on a local callback port.
3. Approve access in the browser. Ensemblr asks for read and write access.

Each Linear organization is its own account, and the section lists the organizations connected on this computer. Connect Linear again to add another organization. An account shows **Signed in as** your name with a state: **Connected**, or **Reconnect required** when Linear no longer accepts the token. **Disconnect** is always there; **Reconnect** appears beside it when the account needs it. In a Fleet an account can also say **Waiting for the Fleet**, when Linear refused the sign-in and another Machine may have a newer one. **Connect again** signs in without waiting. **Cancel sign-in** stops a sign-in in progress.

![The Linear section of Settings with two organizations, one of them needing to reconnect, and the Work on issue from Linear row](images/integrations-linear-accounts.png)

**Disconnect** asks for confirmation and then removes the account's token and cached issues from this computer, or from every Machine if you have a Fleet. Ensemblr also asks Linear to revoke the token. If Linear doesn't confirm that, a notice says the account was removed here but not confirmed revoked there.

![The question Disconnect asks before it removes a Linear organization](images/integrations-linear-disconnect.png)

Sign-in failures are named: timed out, denied, canceled, or no free local callback port. If the build has no Linear app configured, the section says **This build has no Linear app to sign in with** and points to the `app.linear.clientId` setting in `config.json`.

### The Issues view

The **Issues** row appears in the sidebar while a Linear or Kaneo account is connected, or while one of your Projects has a GitHub or GitLab repository. **Go to Issues** (`⌘⇧L` on macOS, `Ctrl+Shift+L` on Linux) opens it. The view lists issues on the left and the open issue on the right.

It holds your accounts' issues and the open issues of every Project's repository on github.com or GitLab, assigned or not. Two clones of one repository are read once, and a fork follows its **Upstream issues** setting. GitHub Enterprise repositories are left out. A list holds each repository's 100 most recently updated open issues, and at most 8,000 in all. When a repository has more, a line under the list says so.

![The Issues view listing Linear, GitHub and GitLab issues together](images/integrations-issues-mixed.png)

- **Search title or number** searches the trackers themselves. On GitHub and GitLab it covers closed issues too, and `42` or `#42` finds the issue with that number. A search waits at most 15 seconds, then shows what it has and names the repositories that didn't answer. **Clear search** and **Reset filters** undo your narrowing.
- The first menu picks a source: **All issues**, a Linear organization, a Kaneo account, **GitHub** or **GitLab**. With no GitHub or GitLab repository it reads **All organizations**. The menu shows once there is more than one source to choose.
- The second menu narrows to a team or a repository (**All teams**, **All repositories** or **All teams and repositories**).
- The other menus filter by which issues are loaded (**Recent**, **Started** or **Unstarted**, for Linear and Kaneo), state (**All states**, or a state the listed issues are in) and assignee (**Any assignee**, **Assigned to me** or **Unassigned**).
- **Reload issues** refreshes the list. While the Issues view or the Board is on screen in an active window, Ensemblr also checks Linear and Kaneo for changes every minute. It reads a GitHub or GitLab repository again once its list is five minutes old, so a change made there can take that long to show.
- Pick an issue to read its **Description** and **Comments**, with the pictures uploaded to them. **Open in Linear**, **Open in Kaneo**, **Open in GitHub** or **Open in GitLab** opens its page, and **New Workspace** starts work on it (**Open Workspace** when one already holds it). The same goes for an issue that a [batch pickup](automations.md#one-session-for-all-ready-issues) gave to an agent. While that Workspace's Machine is away, the view only names it, as in **In Workspace warm-otter**.
- **Edit issue** edits the title and description in place. On a Linear issue, **State**, **Assignee** and **Priority** (**Urgent**, **High**, **Medium**, **Low**, **No priority**) are pickers that apply as soon as you choose. **Save** writes the title and description.

If one organization or repository can't be read, the view shows what it has from the others and says why, with **Retry**, or with **Open integrations** when an account has to be reconnected.

![The Issues view with a banner saying one organization couldn't be loaded, the issue list on the left and the open issue on the right](images/integrations-linear-view.png)

![The Issues view with the state filter open, listing All states, In Progress, In Review, Backlog, Todo and Done](images/integrations-issues-state-filter.png)

When no issue passes the filters, the list says **No issues match these filters.**

![The Issues view with an empty list](images/integrations-issues-empty.png)

![An issue being edited, with State, Assignee and Priority pickers above its description and Cancel and Save below it](images/integrations-linear-edit.png)

![The State picker open on an issue](images/integrations-pick-issue-state.png)

![The Assignee picker open on an issue](images/integrations-pick-issue-person.png)

![The Priority picker open on an issue](images/integrations-pick-issue-priority.png)

#### GitHub and GitLab issues

These come through `gh` and `glab`, with whatever account each is signed in to. Without the tool, or signed out, the view says **gh isn't installed** or **gh isn't signed in** (or the same for `glab`). Signing out or switching accounts takes that account's issues off the list.

![A GitHub issue open in the view, with its state, assignees, labels, description and comments](images/integrations-github-issue.png)

You can change the title, description, state and assignees, as far as the forge lets your account; otherwise the issue says **You can't change this issue.** State and assignees apply as soon as you choose, and closing an issue marks it completed. The **Assignee** menu ticks each person, so adding one removes nobody. Labels and comments are read-only, and you can't create an issue here.

Ensemblr reads the issue again before it saves. If someone else changed the title or description since you opened it, nothing is written. Your draft stays, their version is shown, and saving again replaces it. Two people saving within the same second can still overwrite each other.

![The editor of a GitHub issue after someone else changed it, with their title and description shown beside the draft](images/integrations-issues-conflict.png)

**New Workspace** also works on an issue someone is assigned to. The Board, agents and the command line still take only unassigned ones. A closed issue has no **New Workspace**.

With several Machines, the list merges their repositories, so an issue two of them can see is listed once.

### Linked issues

When you create a Workspace from an issue (see [Tracker issues](#tracker-issues) and [Workspaces](workspaces.md)), the Workspace keeps a link to it, and its header shows the issue. Three things follow from the link.

- **Open Linked Issue** in the command palette opens a Linear issue in the Issues view when its organization is connected here, and a GitHub or GitLab issue there too when one of your Machines lists its repository. The issue chip in the title bar does the same. Every other issue, Kaneo's included, opens in your browser. In a Workspace not created from an issue it is unavailable: **This Workspace wasn't created from an issue.**
- The agent knows the issue. Ensemblr adds the linked issue to the instructions each turn carries, and the agent can read it with the control layer's Linear tools: `ensemblr_linear_list_issues`, `ensemblr_linear_get_issue`, `ensemblr_linear_get_metadata`, `ensemblr_linear_create_comment`, `ensemblr_linear_create_issue` and `ensemblr_linear_update_issue`. Kaneo has the same six tools under `ensemblr_kaneo_`, and `ensemblr_get_linked_issue` returns the linked issue. See [Orchestration](orchestration.md) for the control layer.
- Merging the Workspace's pull request closes the issue out. Ensemblr moves it to its team's completed state, **Done** when the team has one. An issue already completed or canceled is left alone. A Kaneo issue moves to its project's first final column that isn't Canceled or Duplicate, and a GitHub or GitLab issue is closed. The move runs as your decision to merge, not as an agent call. If the issue's organization isn't connected on this computer, or needs reconnecting, nothing moves. A notice says so, and the message after the merge reads **Its Linear issue stayed open: no Linear account is connected for it.** A Kaneo issue that no single connected account matches stays open too, with **Its Kaneo issue stayed open: no single connected Kaneo account matches it.** Connecting an account later doesn't close the issue. After any other failure it says **Its issue couldn't be closed; Ensemblr's log says why.** Close it yourself. A merge also completes the issues that the pull request's [closing lines](review.md#closing-lines) name.

![A Workspace's title bar, with its linked issue TSC-312 at the right](images/integrations-linked-issue.png)

### Which issues belong to which repository

Linear issues aren't tied to a repository, so at first every connected account's issues show next to every repository. To choose which ones belong to a repository:

1. Open **Settings**, pick the repository under **Repository**, and choose **Issues**.
2. Beside **Linear**, choose **Add**.
3. Search for a Linear project or team, then press `Enter` or double-click it. Add as many as you need.

![The search that Add opens, listing Linear projects and teams, with a check by those already added](images/integrations-issues-add.png)

An issue belongs to the repository when its Linear project or its team is in the list. The New Workspace dialog then lists only those issues for that repository, and an issue that no repository takes is left off the Board's Backlog. A repository with an empty list still takes every issue. If you link a Linear project alone, issues that are in no Linear project don't show; add their team as well to see them.

**Remove** takes an entry out. If it is the last Linear entry, Ensemblr asks first, because the Backlog will then show every Linear issue and pickups will take none from Linear. An entry that none of your connected accounts can find stays in the list, takes no issues and says so.

![A repository's Issues pane with its Linear project and team, its Kaneo project, and Use settings.toml above each list](images/integrations-issues-pane.png)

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

This pane is the only place in the app that edits these links, and it never writes the file. The **Issues** pane shows the list from the file in the repository's own folder until you change it, while pickups read the file [on the Base branch](automations.md#where-the-linear-or-kaneo-project-comes-from). From then on your own list is used instead, and the two are never combined. **Use settings.toml** drops yours and goes back to the file's, on every Machine in your Fleet. If `teams` or `projects` in the file has a mistake that keeps Ensemblr from reading it, you can't change the file's list in the pane until you correct the file.

#### Issue pickup uses the same list

An automation that picks up ready issues takes Linear and Kaneo issues from the list in effect here: yours if you changed it, the file's otherwise. With an empty list it takes none from that tracker. If you change the links of a pickup that is on, it stops, and the pane says so with **Open Automations**, where you can turn it on again. [Issue pickup](automations.md#issue-pickup) has the rest.

### Work on issue from Linear

Linear's desktop app can run a command of your choice from an issue's **Work on issue** menu. Ensemblr supplies that command, so **Work on issue → Custom script** opens the issue here: a new Workspace, selected, with the window in front and the issue in a draft. Nothing is sent to an agent. You pick the model and press Send. Linear's own prompt is ignored, because the draft already attaches the issue.

Linear doesn't ship a Linux app. A Linux port of it that reads `~/.linear/coding-tools.json` and runs the same command works the same way, and everything below applies on macOS and Linux alike.

#### Set it up

1. Write Linear's file in one of two ways: click **Set up** in **Settings**, **Integrations**, **Linear**, **Work on issue from Linear**, or run `ensemblr linear setup-script` (see [the command line](cli.md#integrations)).
2. In Linear, turn on **Custom script** in its [coding tools settings](https://linear.app/settings/account/code-and-reviews/coding-tools). Ensemblr can't do this part. Linear keeps that switch itself. The row's **Open Linear's settings** link opens that page.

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
| Runs this install's command | **Script installed.** | None |
| Runs an Ensemblr at another path, such as a moved app or a developer build | Custom script runs an Ensemblr at that path | **Update** |
| Runs another program's command | Custom script runs that command, named by its path | **Replace**, after a question that names the command and the `coding-tools.json.bak` copy |
| Isn't valid JSON, or `openIssue` isn't an object | The file at its path can't be read, and Ensemblr leaves it alone | None |

Where a path matters, the row names it in its text.

![The question Replace asks, naming the other program's command and the backup file](images/integrations-script-replace.png)

#### What happens when you pick it

Linear runs `ensemblr linear open` with the issue's identifier and the folder you picked in Linear. The command sends one request to this computer's daemon and brings the app forward. If the app isn't running, it starts it: with `open -a` on macOS, and on Linux with the AppImage or the `ensemblr-app` beside the command. On Linux a running app raises its own window. A compositor that refuses focus to a window that didn't ask for it may only mark the window as wanting attention.

The daemon then:

1. Finds the issue by its identifier in every connected Linear account.
2. Opens the live Workspace that was already created from that issue, or whose batch pickup holds it, if there is one. It makes no second Workspace and adds no new draft. A Workspace whose pickup was stopped before a Session started doesn't count while it still has none.
3. Otherwise picks the Project, creates the Workspace the way dragging the issue out of the Backlog does (same branch, name, check that the repository takes the issue, and link to it), and puts the issue in a draft.

#### How the Project is chosen

The folder Linear passes decides first. It matches the Project whose checkout contains the folder, or whose Workspaces' worktrees do. Without a match, the Project is the single one whose Linear list has the issue's team or Linear project (see [Which issues belong to which repository](#which-issues-belong-to-which-repository)). If no Project's list has them, Ensemblr looks at the Projects without a list, and uses one when it is the only one.

A Project with a list still takes only the issues in it when the folder picked the Project. Any other issue is refused.

#### When it is refused

Linear shows nothing a script prints, so the app shows the reason itself, in a toast over the window it brings forward. `ensemblr linear open` also exits 1 with the same reason on standard error. The reasons:

- Linear isn't connected, or no connected organization has the issue.
- More than one connected organization has the issue. Open it from the Issues view instead.
- No Project fits: the folder isn't in a Project, no Project's list has the issue's team or Linear project, and every Project has a list.
- Several Projects fit, by their lists or because more than one has none. The toast names them. Choose a folder inside one of them in Linear.
- The Project doesn't take the issue.

If the app isn't connected to the daemon when a refusal happens, the daemon holds the last one for 60 seconds and hands it to the next app that connects.

Linear also passes the issue's branch name, its project name, a pull request comment id and the tool command. Ensemblr ignores all four. Every Workspace follows `git.branchPrefix`, and a pull request comment id has nowhere to go yet.

## Kaneo

[Connect a Kaneo account](kaneo.md) with an API key or a browser sign-in, and choose which Kaneo projects a repository takes issues from. Kaneo issues appear in the Backlog, the Issues view and the composer's `#` popup, agents have the same tools for them as for Linear, and merging a pull request closes the linked one.

## Infisical

Infisical supplies a repository's secrets to the terminals and scripts Ensemblr starts. You set it up in three parts: a place to keep credentials, a Machine Identity per Infisical instance, and a Secrets link per repository.

![The Integrations pane of Settings with the Dictation, Secret storage and Infisical sections](images/integrations-settings-pane.png)

### Secret storage

**Settings**, **Integrations** has a **Secret storage** section, which says where this computer keeps credentials and Secret rows. **Stored in** shows where they go:

| Value | Meaning |
| --- | --- |
| **System keyring** | The operating system's keyring. The default. |
| **Encrypted file (weaker)** | A file under Ensemblr's data folder. |
| **Memory only** | Nothing is kept past this run. |
| **Unavailable** | No store answered. |

When no keyring answers, saving a secret is refused until you choose **Use encrypted file** and confirm. The warning is exact: the file is encrypted, but its key is stored beside it, so anyone who can read both files can recover the secrets. While it is in use, a notice reminds you it is weaker than the system keyring. Nothing is stored this way without your confirmation.

![The question Use encrypted file asks, saying the key is stored beside the file](images/integrations-encrypted-file.png)

### Machine identities

The **Infisical** section lists the identities on this computer. Each reads only the Infisical projects it was granted. In a Fleet, every Machine has the same identities. To add one:

1. Click **Add machine identity**.
2. Fill in **Name** (for example `production`), **Instance**, **Client ID** and **Client secret**. The instance address must start with `https://`, except for an instance on this computer. The hint lists the US and EU cloud addresses.
3. Click **Add**. Ensemblr logs in with the credentials to check them first. The client secret is sent once and never shown again.

![The Add machine identity dialog with Name, Instance, Client ID and Client secret](images/integrations-add-identity.png)

Each identity shows its state: **Connected**, **Client credentials refused**, **Instance unreachable**, **Keyring unavailable, so its client secret couldn't be read**, or **Client secret missing: add the Machine Identity again**. **Check again** retests it. **Remove** drops the identity, from every Machine if you have a Fleet; projects linked through it stop getting their secrets until you add it again.

![The question before removing the Platform EU Machine Identity](images/integrations-identity-remove.png)

### The Secrets link

A Secrets link names an Infisical project, an environment and a path. It is set per repository, under the repository's **Secrets** pane in Settings (also reachable with **Repository Secrets…** in the command palette).

- **Project**, **Environment** and **Path** pick what to read. A path of `/` reads the environment's root folder.
- **Save link** writes the choice to `.ensemblr/settings.toml` as an `[infisical]` block (`project_id`, `environment`, and optionally `path`, `recursive` and `site_url`). The block holds no credential, so a teammate who clones the repository is already pointed at the right secrets. Ensemblr uses a link from a Workspace's file only when the Project's checkout links the same Infisical project or you saved the link in Ensemblr. Otherwise it uses the checkout's link. While the repository has no Workspace to write to, **Save link** is off, and so is **Add** for a Secret row of the Workspace scope.
- A repository that already has a `.infisical.json` shows its link as **Detected from .infisical.json**. Ensemblr never writes it back. **Save link** writes the selection to `.ensemblr/settings.toml`, or **Dismiss** hides the detected link. A saved link reads **Saved in .ensemblr/settings.toml**.
- Ensemblr picks the Machine Identity whose instance matches the link. When several match, the pane says **More than one identity matches this instance** and **Choose identity** lets you decide.

![The Secrets pane of a repository showing a link detected from .infisical.json, the resolved names and the Secret rows](images/integrations-secrets-link.png)

![The Project picker of a Secrets link](images/settings-pick-secrets-project.png)

![The Environment picker of a Secrets link](images/settings-pick-secrets-environment.png)

![The Write through Workspace picker](images/settings-pick-secrets-workspace.png)

![The Choose identity picker, for a link two identities can read](images/settings-pick-secrets-account.png)

Values are resolved only when something starts: every terminal, setup script and run script asks Infisical as it launches, and a compute-queue job when it is queued. Starting a Session never does. If Infisical doesn't answer, the launch uses the last values it returned and a notice says so. If Infisical refuses the Machine Identity, the launch gets none of its values, and the kept ones are deleted. If it has none, the process starts without its variables. If no identity on this computer can read the link, the launch gets none of its secrets, and a notice in the Workspace offers **Open Secrets settings** or hiding the notice until Ensemblr restarts.

![The notice above the composer saying the Secrets link has no matching Machine Identity, with Open Secrets settings](images/integrations-secrets-notice.png)

### Secret rows

A Secret row is a name and a value you type in yourself, for secrets Infisical doesn't hold. A row has a scope:

| Scope | Reaches |
| --- | --- |
| **App** | Every Project and Workspace on this computer. |
| **Repository** | Every Workspace in this Project. |
| **Workspace** | Only the selected Workspace. |

In a Fleet, App and Repository rows are shared with every Machine. Turn on **Only on this Machine** to keep a row here. A Workspace row always stays. When you turn it off for a name the Fleet already has, Ensemblr asks **Share … with your Fleet?**, because your value replaces the Fleet's.

![The question asking whether to share NPM_TOKEN with your Fleet, saying its value replaces the Fleet row on every Machine](images/integrations-secret-share.png)

Values are write-only. Ensemblr lists names and a **New value** field, never a stored value. Under each name it says **Stored on this computer. The value stays hidden.**, or in a Fleet **Shared with your Fleet. The value stays hidden.** or **Only on this Machine. The value stays hidden.** Using an existing name replaces its value. Names look like `API_KEY`; names starting with `ENSEMBLR_` are reserved. **Delete** removes a row and its value for good, from every Machine if the row is shared.

![The question Delete asks before it removes the shared GITHUB_TOKEN row from every Machine](images/integrations-secret-delete.png)

When a terminal, script or Compute queue job gets the same name from more than one place, the later source wins: Infisical, then plain environment variables, then Secret rows (App, then Repository, then Workspace). Ensemblr's own `ENSEMBLR_` variables come last. Infisical values and Secret rows never reach an agent Session, Muse Code included. A Muse Code Session ignores names starting with `MUSE_` or `TBH_` from plain variables, because a repository could use them to change how Muse is checked. Set other `MUSE_` and `TBH_` variables in your shell profile. The one exception is `MUSE_CONTRIBUTOR_MODE=0`, which opts out of Contributor mode. Set it in your shell profile or in a plain variable of any settings layer, and it holds for the Session and for its title, whatever a repository sets. Ensemblr tries to redact the values of Infisical secrets and Secret rows from terminal output, if they have four bytes or more. Plain environment variables stay visible. See [Secrets in output](terminals.md#secrets-in-output).

![Secret rows in a Fleet: one shared, one with Only on this Machine turned on, and the Add row](images/integrations-secret-rows.png)

![The Scope picker of the Secret rows](images/settings-pick-secrets-scope.png)

## Tracker issues

Tracker issues are the issues Ensemblr pulls in from GitHub, GitLab, Linear and Kaneo, so you can start a Workspace from one. They show in the Board's **Backlog** column, the **New Workspace from issue** dialog (`⌥⌘N` on macOS, `Ctrl+Alt+N` on Linux), the **Issues** tab when you create a Workspace from something, and the composer's `#` popup. The [Issues view](#the-issues-view) lists them too, including GitHub and GitLab issues someone is assigned to.

The Backlog holds:

- each Project's repository's open GitHub or GitLab issues that nobody is assigned to,
- the backlog and unstarted issues of every connected Linear account, and
- every Kaneo issue that isn't archived, completed or canceled,

minus any you dismissed and any issue a live Workspace was created from. A Linear or Kaneo issue appears for each repository that takes it. A repository takes every issue until you choose which ones belong to it (see [Which issues belong to which repository](#which-issues-belong-to-which-repository)).

The Backlog toolbar filters by **Source** (**All issues**, then **Linear**, **Kaneo**, **GitHub** and **GitLab**, whichever you have), **Assignee** (**Anyone**, **Me**, **Unassigned** or a person) and, when issues of several teams are present, by team. **Sort by** is **Priority** or **Last updated**. **Refresh issues** reloads every source at once and shows when the data was last updated. A source older than five minutes refreshes as the Board opens, and with Linear or Kaneo connected the open Board checks again every minute. When a source fails (`gh` or `glab` missing or signed out, GitHub or GitLab limiting requests, Linear not answering), a banner names it and the Backlog keeps the last issues it fetched.

![The Board's Backlog column holding three unassigned GitHub issues](images/integrations-backlog-issues.png)

![The Backlog's issue view menu with Source, Assignee and Sort by](images/integrations-backlog-view-menu.png)

On a card:

1. **Open in Linear**, **Open in Kaneo**, **Open in GitHub** or **Open in GitLab** opens the issue's page.
2. **Create Workspace from Issue…** creates a Workspace for it. If several repositories take the issue, Ensemblr asks **Which repository is this for?**
3. **Dismiss from Backlog** hides it on this computer only. The issue itself isn't touched.

Double-clicking a card, or dragging it to **In progress**, creates the Workspace too, and dragging it to **Canceled** dismisses it.

![The menu of a Backlog card with Open in GitHub, Create Workspace from Issue… and Dismiss from Backlog](images/integrations-backlog-card-menu.png)

A notice with **Undo** confirms that the issue is hidden.

![The Issue hidden from this computer’s Backlog notice with Undo](images/integrations-issue-hidden-toast.png)

![The dialog asking which repository an issue is for](images/integrations-choose-repository.png)

The **New Workspace from issue** dialog has the same issues in a searchable list with a repository picker and an assignee filter, plus a Machine picker when there is a choice. **Create** starts the Workspace. A Workspace created from an issue starts with the issue linked (see [Linked issues](#linked-issues)).

![The New Workspace from issue dialog with a repository picker, an assignee filter and a list of issues](images/integrations-new-workspace-from-issue.png)

![The repository picker open in the New Workspace from issue dialog](images/integrations-pick-new-project.png)

![The assignee filter open in the New Workspace from issue dialog](images/integrations-pick-new-assignee.png)

The **Issues** tab of the create dialog can also narrow by organization and by Linear or Kaneo project.

![The Issues tab of the create dialog with the project filter open](images/integrations-create-from-projects.png)

## Other trackers

Ensemblr takes issues from GitHub, GitLab, Linear and Kaneo. There is no Jira or other tracker integration. A repository with no GitHub or GitLab remote shows only its Linear and Kaneo issues.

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

At **Approval required**, you confirm a Task's write in Ensemblr. For a new Workspace, Ensemblr asks in a dialog over whatever you are looking at, even when no Workspace is open. Escape or **Deny** refuses it. For an existing Workspace, open it to answer the card there. You have about two minutes by default. After that, Ensemblr withdraws the question and skips the call. It also withdraws it when the Task's token is released or runs out, as when you stop the Task. Once you allow a call, waiting for the agent's reply has its own time limit.

### Changing settings from Concierge

A Concierge Task can read and change Ensemblr's general, model, sub-agent, Git, appearance and experimental settings. It can read but not change automatic updates and the read-only tool lists. The default permission mode, the Compute queue, dictation, the Harness programs and your variables are closed to it. Ensemblr has no Concierge settings section: Concierge's own settings decide. Concierge asks you first. After you approve, the Bridge token grants a permit for that one change, which expires after 120 seconds and works once, for exactly the change you approved. Ensemblr then applies it without opening its own prompt.

### Messages from Ensemblr's agents to Concierge

An agent in Ensemblr can send Concierge a message with `ensemblr_message_concierge`, with a reason: `need_decision`, `blocked`, `brief_wrong`, `progress` or `done`. The Session's timeline shows **Messaging Concierge** and then **Messaged Concierge**. A message reaches the Concierge Task that started the agent's tree or last sent it a follow-up. Ensemblr remembers that Task across restarts, and a review the Task opens is told to report back to it. If there is no such Task, the message goes to the Bridge Task you picked in Concierge's settings. The Bridge Task's Ensemblr Connector has to be on. While it is Off, the Task stays picked and these messages become notifications here. A message waits while its Task is busy, and waiting messages survive a restart or update of Concierge.

Ensemblr also writes to that Concierge Task by itself about an orchestrator the Task started or steered. It says when a turn ends without anyone in the tree having written to the Task: finished, with the start of the last message; failed, with the reason; or stopped. It says once in a turn that the turn waits for your answer, approval or plan review. These messages don't count against the limits below, and one Concierge doesn't take is dropped without a notification.

If Concierge isn't listening or doesn't confirm an agent's message in time, Ensemblr keeps it as a notification in its own app. The same happens while Concierge isn't running or the Bridge is off there; everything else in Ensemblr works as usual. When Concierge comes back, a notification that names a Task goes to that Task and clears, unless you opened it first. If the Task is gone, archived or refuses the message, the notification stays unread.

When 16 messages already wait for Concierge, the next is refused. By default a Session may send 10 messages, and 3 a minute, each at most 4000 characters.

## See also

- [Kaneo](kaneo.md) and [GitLab](gitlab.md)
- [Settings](settings.md): Integrations, Secrets and setup checks, the Fix, Install and Sign-in buttons
- [Workspaces](workspaces.md): creating a Workspace from an issue, the Board and its Backlog
- [Review](review.md): pull requests, checks and merging
- [Orchestration](orchestration.md): the control layer that Linear tools and the Bridge use
- [Terminals](terminals.md): scripts that receive secrets, and the `settings.toml` reference
- [Environments](environments.md): **Copy Sign-in to…**, which copies a sign-in to another Environment
