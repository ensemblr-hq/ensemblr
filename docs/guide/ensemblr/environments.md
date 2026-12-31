# Environments and the Fleet

This page covers working on more than one computer. It explains Machines, Environments and Channels, how to add an Environment over SSH, the Fleet that lets your computers reach each other without a login, and how a Workspace moves between Environments.

## Machines, Environments and Channels

A **Machine** is one of your computers. An **Environment** is one Ensemblr daemon and the Projects and Workspaces it holds. A laptop runs the app and an Environment. A server with no display runs only an Environment, and you work on it from the app on another Machine.

The app on your desktop always has an Environment of its own, listed as **This Mac** on macOS and **This computer** on Linux. Other Environments are the ones you add. Each one keeps its own Projects, Workspaces, Sessions, terminals, settings and sign-ins.

A **Channel** is one independently installable Ensemblr. Ensemblr ships one Channel, Release. A build made from a checkout of the repository runs in its own folder and never updates itself. Run `ensemblr --version` to see which Channel a build belongs to.

An app connects only to Environments of its own Channel. If the Machine runs a different Channel, the connection fails and says which Channel each side runs.

If you use Concierge on the same computer, its Ensemblr Connector reaches only the Environment on that computer. See [Integrations](integrations.md).

## Workspaces live on one Environment

A Workspace lives on one Environment, and nothing is copied between Environments in the background. Its worktree, Sessions, terminals and history stay with the daemon that holds it. The app on another Machine connects to that daemon and drives the Workspace live.

Ensemblr does not sync Workspaces. It has no Account, no Sync server and no Collaborators, and no setting for any of them. Those belong to Concierge, which keeps its own sync ([Concierge Machines](../concierge/machines.md)). Three things follow:

- If the Machine holding a Workspace is off or unreachable, you cannot open or continue that Workspace anywhere else. The app lists the Environment as unreachable and shows none of its Workspaces. It keeps no copy of their names or transcripts.
- A Workspace changes Environment only when you move it. See [Move a Workspace](#move-a-workspace).
- Agents stay inside the Environment they run in. See [Orchestration](orchestration.md) for what agents can drive.

## Add an Environment over SSH

You add an Environment from a computer that has Ensemblr installed. The app uses the `ssh` program and the `~/.ssh/config` of your own computer, so a host name from that file works as it is. Ensemblr starts the daemon on the other computer if it is not running.

![The Add Environment dialog with Host, User, Port and Key file fields and the Connect button](images/environments-add.png)

To add an Environment:

1. Open **Settings** and choose the **Environments** pane. You can also use **Add Environment…** in the File menu, or the command palette.
2. Choose **Add Environment…**.
3. Enter the **Host**, such as `build-box` or `build.example.com`. **User** and **Port** are optional.
4. Optional: choose a **Key file**. Without one, Ensemblr uses the default key or the SSH agent.
5. Optional: under **Advanced**, set a **Remote command**. Leave it empty and Ensemblr finds itself on that computer. Set a full path when `ensemblr` is not on the remote login shell's `PATH`.
6. Choose **Connect**.
7. If `ssh` asks a question, answer it in the dialog. A host you have not connected to before shows **Trust this computer?** with its fingerprint. A password or passphrase prompt offers **Remember in the keychain**. Ensemblr passes the answer to `ssh` and keeps nothing unless you turn that on.

   ![The Trust this computer? dialog showing the SSH fingerprint of build.example.com, with Cancel and Connect](images/environments-host-key.png)

   ![The Password for build.example.com prompt with Remember in the keychain ticked and a Continue button](images/environments-password.png)
8. When the dialog says **Connected to** the computer's name and its Ensemblr version, choose **Add**.

   ![The Add Environment dialog saying Connected to studio, running Ensemblr 0.3.0, with an Add button](images/environments-add-connected.png)

If the connection fails, the dialog shows a plain-language reason (or **Couldn't connect** if it has none) and what `ssh` printed. Choose **Try again** after you fix it. The reasons are:

- The other computer's Ensemblr is older than this app.
- The two sides run different Channels.
- `ssh` could not reach the computer.
- Ensemblr could not start there.
- Nothing answers on its socket.

![The Add Environment dialog saying ssh couldn't reach build.example.com, with what ssh printed and a Try again button](images/environments-add-failed.png)

### Headless servers

A server with no display needs only the daemon and the CLI. The [install script](../../linux-install.md#install-script) installs just those with `--headless`, and the Nix flake has an `ensemblr-headless` package. Lingering and secrets without a keyring are covered in [Linux install](../../linux-install.md#ensemblr-on-a-server-with-no-display). On a server without a keyring, run `ensemblr secrets use-file-store` once, so the daemon can keep sign-ins in a file readable only by your user.

### The Environments list

The pane lists **Your computers**, this computer first, one card each. A card shows the Machine's name, how it is reached, and a status chip:

![The Environments pane with a connected local computer, a connected remote one, one that can't be reached and one that needs an update](images/environments-list.png)

| Chip | Meaning |
| --- | --- |
| **Connected** | The Environment answers. |
| **Connecting** | The app is dialing it. |
| **Can't be reached** | It does not answer. Choose **Try again now** on its row to dial it again. |
| **Needs an update** | The app and the Environment run different protocol versions. |
| **Same Environment as** a name | Two entries lead to the same Environment. |

A card has a reconnect button, a details disclosure with the Ensemblr version there, its number of addresses and **What ssh said**, and a **⋯** menu with **Show Log**, **Edit…** and **Remove…**. **Show Log** opens what the Environment reported on the card, and **Hide Log** closes it. **Edit…** opens the **Edit Environment** dialog, which has the fields of the Add dialog and a **Save** button. **Remove…** asks first. It only stops this app from connecting. Nothing changes on the other computer, and you can add it again.

![The This Mac card with its details open, showing two addresses](images/environments-details.png)

![The studio card with its log open, showing the daemon's recent lines](images/environments-log.png)

![The Edit Environment dialog with the host and user of studio filled in and a Save button](images/environments-edit.png)

![The Remove studio? confirmation with Cancel and Remove](images/environments-remove.png)

A Machine in your Fleet has **Remove from Fleet…** instead of **Remove…**; see [Remove a Machine from the Fleet](#remove-a-machine-from-the-fleet). A card that says **Same Environment as** a name has **Remove…**, and so does each card that shares its Fleet key with another. **Remove…** removes only that card, and the Machine stays in the Fleet.

![The menu of a Fleet computer's card with Show Log, Edit… and Remove from Fleet…](images/environments-card-menu.png)

When the versions differ, the app names the older side: either the other computer runs an older Ensemblr, or this app is older than Ensemblr there. Update the older side and choose **Check again**. **Reconnect Environments** in the File menu dials every Environment that is not connected.

If the app and the daemon on your own computer come from different versions, the window says so. An older app shows **Versions don't match** and asks you to quit and reopen it. An older daemon gets [a command that stops it](README.md#when-the-daemon-is-not-there).

![The main window showing Versions don't match and the instruction to quit and reopen the app](images/environments-mismatch.png)

## Work across Environments

Once you have more than one Environment, the app shows them in the places you already use. Someone with only their own Environment sees none of this.

- **Sidebar.** A globe button in the sidebar footer opens a list of every Environment with its state. **Open settings** goes to the Environments pane. A badge appears only when an Environment needs an update.
- **Removing a repository.** **Delete Repository…** removes every copy of the repository on the computers connected at that moment, along with its archived Workspaces. It is refused while the repository has a live Workspace or a locked archived one. The folders stay on disk. A computer that can't be reached keeps its copy, and the repository shows again once it is back. `ensemblr project remove` removes one copy, on its own computer.
- **Workspace rows and Board cards.** Each shows the name of its Machine in a small chip. Its tooltip reads "Runs on" and the name.
- **One Project, one Board.** Clones of the same git remote on different Environments appear as one Project. The Board holds the Workspaces of every Environment the app reaches. A Project with no remote exists on one Environment only.
- **New Workspaces.** `+` creates the Workspace on the Environment you last used for that Project, or on this computer the first time and whenever that Environment cannot be reached. **Create Workspace from…** and the Issues view let you pick any computer, including one that does not have the Project yet. Ensemblr clones the Project there first.
- **New Projects.** The flows that add a Project (quick start and cloning from GitHub) start with a choice of the computer the Project goes on.
- **Folder pickers.** A picker that chooses a folder for another Environment browses that computer's disk, not yours.

![The sidebar's globe popover listing four computers with their states and an Open settings button](images/environments-popover.png)

![The Open repository dialog with an Environment picker above the repository address](images/environments-open-repository.png)

![The Choose a folder dialog browsing the code folder on build-box, with buttons for This Mac and build-box](images/environments-folder-browser.png)

### When a computer goes to sleep

A computer that falls asleep doesn't say so. Ensemblr notices within 45 seconds and takes that computer's Workspaces out of the sidebar and the Board. Agents there stop until it wakes.

If one of its Workspaces is open, it stays open for 10 more seconds, so a short network drop doesn't close it. After that the app shows the welcome screen. If you are on the Board, in History, in Issues or in Settings, that view stays.

When the computer is back, its Workspaces are listed again. Open the Workspace to go on: it has the same chat tabs and the text you hadn't sent. The globe button in the sidebar footer shows which computers are away.

### Choose where a new Workspace runs

While a Workspace is untouched, with no message sent and no file changed, its Composer has an **Environment** button beside the model. Its tooltip is **Where this Workspace runs**.

1. Open the button and pick a computer. Computers that cannot be reached are greyed. A computer that does not have the Project yet says **Clones the Project first**.
2. Ensemblr creates the Workspace there and removes the empty one. The Composer shows **Cloning the Project to** the computer's name with a **Cancel** button while the clone runs.

![The Composer's Environment menu listing This Mac, Studio server, Build box and Old laptop](images/environments-picker.png)

![The Composer showing Cloning the Project to Studio server with a Cancel button](images/environments-cloning.png)

Switching throws away the empty worktree and whatever its setup script started, and closes a terminal opened there. A Project with no remote cannot be cloned to another Environment. The button is off while a file is attached in any unsent tab of the Workspace, or still on its way (**Remove attachments to switch Environment**), and disappears after the first message. You can't attach anything until a switch has finished; long text you paste meanwhile goes into the field as text. **Switch Environment…** in the File menu does the same.

### Settings for one Environment

Settings edit one Environment at a time. When you have more than one, the titles of General, Models, Harnesses, Memory, Variables, Git and Experimental have a picker named for the Machine being edited. The tooltip says **Choose the computer whose settings these are**. Settings that only the app reads, such as language, are greyed there while you edit another Environment, because they apply to this window. Appearance and Dictation always edit this computer. A picker for a file or folder is also off, with the tip "Type the path on that computer".

![The General settings with the computer picker open, two computers marked Not connected](images/environments-settings-picker.png)

To copy settings to another Environment:

1. Use the **Copy** button beside the picker, or **Copy Settings to…** in the app menu.
2. Pick the computer under **Copy to**. The dialog counts the settings it will write.
3. Choose **Copy** with that count.

![The Copy settings dialog writing 14 settings to studio and listing the ones left out](images/environments-copy-settings.png)

Which automations are on, and which Machine runs them, stay as they are.

Only settings you changed are written, and settings on the destination that you have not set stay as they are. Settings that belong to one computer are left out: appearance, dictation, the setup wizard's mark, the Compute queue's size, the built-in Concierge, desktop notifications and their sound, keeping the computer awake while agents run, automatic updates, and the Harnesses' program locations. The dialog names some of them. Other settings, such as the default model, the follow-up behavior, the language and the send shortcut, are copied, even though the language and the send shortcut change nothing in a window that is not on the destination.

### Sign-ins

Each Environment signs in for itself, except that a [Fleet](#the-fleet) shares its Linear, Kaneo and Infisical accounts. To copy a sign-in to another Environment, open **Settings**, **Integrations**, then use **Copy Sign-in to…** from the app menu. Between two Machines of one Fleet the dialog offers only GitHub and GitLab, because the Fleet shares the rest.

![The Copy sign-in dialog offering GitHub, GitLab, Linear, Kaneo and Infisical sign-ins](images/environments-copy-sign-in.png)

- **GitHub.** Copies the token `gh` prints for github.com. It is never saved on the computer you copy from.
- **GitLab.** Copies the token `glab` uses for the **GitLab host** you enter. It is never saved on the computer you copy from. A token from a browser sign-in expires within hours on the other computer, so sign in there with `glab auth login` to keep it. A `GITLAB_TOKEN` in the other computer's environment takes precedence over the copied one.
- **Kaneo.** Copies the account's credential once into the other computer's secret store.
- **Infisical.** Copies a Machine Identity's client id and secret. The secret passes through the app once and is never saved there.
- **Linear.** Nothing is copied. Your browser opens on this computer and the other computer gets its own access.

If the destination keeps secrets in a file because it has no keychain, the dialog warns that anyone who can read that user's files can read the sign-in. Harness sign-ins for Claude Code, Codex, Pi and Muse Code never move. Sign in to a Harness on the computer that runs it. For a Workspace on another Environment, the Setup screen shows the sign-in command under **Run this on** the computer's name.

### Open in an editor over SSH

For a Workspace on another computer, **Open in** offers the editors that can open a folder over SSH: VS Code, VS Code Insiders, Cursor and Zed. The menu notes **Opens over SSH with your own SSH setup.** Other editors are not offered, and none is offered when the app has no SSH details for that Environment.

![The Open in menu for a remote Workspace with Visual Studio Code, Cursor and Zed, opening over SSH](images/environments-open-in.png)

## The Fleet

The Fleet is your own set of paired Machines. Machines in a Fleet reach each other's Environments directly, without a login. Each Machine has its own key and the key never leaves it. Joining is an explicit step, and a Machine that has not joined does not listen.

### Join a Fleet

You join from an Environment you already reach over SSH.

1. In the Environments pane, find the card of the Environment. The card must show **Connected**.
2. Choose **Add to My Fleet**. The tooltip says both Machines join the Fleet and each learns how to reach the other.
3. On macOS, the system asks, the first time, whether to allow incoming connections. Allow it, or the other Machines cannot reach this one.

A third Machine joins through any member that is already in the Fleet and learns about the others from it. Members pass a changed list on to each other when they connect. A Machine joins through SSH only. Joining with a typed code is not built.

If a Machine has no keyring that can keep its Fleet key, **Add to My Fleet** fails and says what to do. On the app's computer, choose the weaker file store in **Settings**, **Integrations**. On a headless computer, run `ensemblr secrets use-file-store` there. Then add it again. The message shows at the foot of the **Fleet** section.

![The Fleet section with an error under it saying studio has no keyring that can keep its Fleet key](images/environments-fleet-add-failed.png)

After joining, an Environment's route reads **Through your Fleet**, or **Through your Fleet, or** its SSH address when it has both.

### What the Fleet shares

Every Machine in the Fleet has the same:

- Linear, Kaneo and Infisical accounts
- Secret rows, except a Workspace's own and those marked **Only on this Machine**
- choice of which Linear and Kaneo issues belong to each repository

A change on one Machine reaches the others when they next connect. If two Machines changed the same thing while apart, one version wins on both; two lists of issues are not combined.

After a Machine first syncs, a notice says once what the Fleet now shares.

![The notice that the Fleet now shares Linear, Kaneo and Infisical accounts](images/environments-fleet-shared-toast.png)

A repository is the same one on two Machines when its git remote is the same. A repository with no remote keeps its choice on its own Machine, and the **Issues** pane says so. When it gets a remote later, choose **Share** in that pane to give the choice to the Fleet. A Machine without the account a choice needs keeps the choice and uses it once the account is there.

A Machine that leaves the Fleet forgets all of this and keeps only what was never shared.

[Automations](cli.md#automations) are the exception to sharing: each repository's run on one Machine of the Fleet.

### The Fleet section

The **Fleet** section sits under the Environments list. **Fleet…** in the app menu scrolls to it.

- **This Machine.** Shows **Not in a Fleet** or **In the Fleet**, with your key's fingerprint.
- **Listening.** Choose **Every interface**, **Chosen addresses** or **Off**. With **Chosen addresses**, tick at least one address or nothing listens. With **Off**, nothing connects to this Machine, and it can still reach the others. **Listening on** shows what is bound now.
- **Port and hostnames.** The port is empty by default, and the Channel picks one: 7362 for Release. A port is a number from 1 to 65535. **Hostnames** are names other Machines can try when an address changes, such as a name from DNS or a tailnet. Type one and choose **Add**.
- **Members.** Each member shows **Reachable**, **Not reachable** or **Checking**, **Added by** the Machine that added it, and its addresses behind a disclosure. Your own row has the **This Machine** badge.

![The Fleet section of a computer that is not in a Fleet](images/environments-fleet-not-joined.png)

![This Machine listening on one chosen address, with an error that the address is already in use](images/environments-fleet-listen.png)

![Port and hostnames open, showing the port, the listening address and one added hostname](images/environments-fleet-port.png)

![A member row's menu open with Remove from Fleet…](images/environments-fleet-member-menu.png)

On NixOS, a Machine's firewall must also allow the Fleet's port. See [Installing and releasing Ensemblr](../../../apps/ensemblr/docs/release.md) for the module option.

### Choose where automations run

Each repository's automations and issue pickups run on one Machine of the Fleet. Under **Settings → You → Automations**, the **Default Machine** card chooses it for every repository without a Machine of its own, and a repository's own Automations page can pick a different one under **Runs on**. When a Machine is off, what runs on it doesn't run. [Which Machine runs them](automations.md#which-machine-runs-them) has the rules and the steps.

![The Default Machine menu listing ci-mac, build-box and the chosen studio](images/automations-runs-on-menu.png)

![The Run automations on build-box? dialog with automations to tick and a Run on build-box button](images/automations-choose-machine.png)

![The Default Machine card with Limits of this choice open](images/automations-runs-on.png)

![The dialog Stop waiting for build-box?, with a Stop waiting button](images/automations-give-up.png)

### Remove a Machine from the Fleet

1. Open the Machine's **⋯** menu, on its card in the Environments list or on its row in the **Fleet** section, and choose **Remove from Fleet…**. You can do this from any Machine in the Fleet.
2. Read the dialog. It says the Machine cannot reach any Environment there until it joins anew. If it added other Machines, they stay, and the Fleet still counts them. When the Fleet shares sign-ins or Secret rows, the dialog lists under **If** the name **is lost** what the removed Machine still holds and how to make it useless. If it runs your automations, by default or for a single repository, they stop until you choose another Machine.
3. Choose **Remove from Fleet**.

![The Remove studio from the Fleet? dialog listing the Linear, Kaneo, Infisical and Secret row steps to take if studio is lost](images/environments-fleet-remove.png)

A removed Machine's connections end, and it leaves the Fleet once it learns of the removal. Joining again makes a new key. An Environment the app reached through a removed Machine shows **Not in this Fleet any more**.

![A computer's card saying Not in this Fleet any more](images/environments-not-admitted.png)

When a Fleet connection fails, the card says why: this Machine is in no Fleet, nothing answered at the addresses tried, the other side needs an update (the message gives both Fleet versions), or the Machine took too long to answer.

### The `ensemblr fleet` command

On a headless Machine, `ensemblr fleet` manages the Fleet from the terminal. It cannot join a Fleet. Joining is **Add to My Fleet** in an app connected to both Machines.

| Command | What it does |
| --- | --- |
| `ensemblr fleet list` | Lists the members and removed keys. `--json` prints JSON. |
| `ensemblr fleet remove <member>` | Removes a member by name or the start of its fingerprint. Removing this Machine leaves the Fleet. `-y` skips the question. |
| `ensemblr fleet addresses` | Shows where this Environment listens and what it reports to the Fleet. |
| `ensemblr fleet listen all`, `off` or addresses | Sets where it listens. `--port` sets the TCP port. |
| `ensemblr fleet hostname add <name>` and `remove <name>` | Edits the hostnames. |

See [CLI](cli.md) for the rest of the client.

## Move a Workspace

A Workspace changes Environment only when you ask. A Move sends the Workspace's files, unpushed commits and Sessions to another Environment. The Workspace then lives there, and the copy left behind is archived.

![The Move dialog with Studio server chosen, Build box unreachable and about 120 MB to move](images/environments-move-dialog.png)

To move a Workspace:

1. Select the Workspace, then choose **Move to…** from its context menu on a sidebar row or a Board card, or from the command palette. At least one other Environment must be connected.

   ![A Workspace's context menu with Move to…, greyed here](images/environments-move-menu.png)
2. Pick the target under **Move to**. The dialog asks both computers what can move and says **About** a size **moves**. Open terminals close. Files that git ignores don't move and are deleted on this computer, except `.context/`, which moves, and those that **Files to copy** covers, which the [archive](workspaces.md#archive) here keeps. If you move the Workspace back, those kept files return to it. Where the Workspace comes back with a different file at the same path, that file stays and the kept one goes to `.context/kept-at-archive/`. Copy anything else you need first.
3. Check the warnings. They are listed below.
4. Choose **Move to** the computer's name.

The sidebar row and the Board card show **Moving to** the computer with the current step and a progress bar: **Checking**, **Cloning the Project**, **Packing**, **Sending**, **Unpacking**, **Archiving here** and **Going live**. The **Cancel the Move** icon on the Board card stops it, and the Workspace stays where it was, until the Move reaches **Archiving here**. From that step on there is no icon, and the Move can only finish. A Move that waits for the target shows in **History** as **Move waiting** with **Retry**. Its tooltip reads **Waiting for** the computer **to finish the Move**.

![The sidebar and the Board showing two Workspaces moving to Studio server with progress bars and cancel icons](images/environments-move-progress.png)

The open Workspace is covered until the Move ends.

![A Workspace covered by the Moving card](images/environments-cover-moving.png)

The dialog refuses a Move, and says why, when:

- A turn is running, a message is queued, a script is running, or the Workspace has a Compute queue job waiting or running. Wait for them to finish.
- The Workspace has Child worktrees. Merge them back or discard them first.
- The Workspace is more than 4 GiB. The dialog gives its size. If a Move reaches the limit only once it is running, the message also names the largest parts.
- The Project has no remote, so the target cannot clone it.
- The target does not have disk space, or its copy of the branch has commits this Workspace does not.

![The Move dialog waiting for a running turn, queued messages and a script, with Move disabled](images/environments-move-busy.png)

![The Move dialog refusing a 5.0 GB Workspace](images/environments-move-too-large.png)

It warns, without refusing, when a Session's Harness is not installed, not signed in, has no usable model, or does not run on the target. Those Sessions cannot continue there yet.

![The Move dialog warning that Codex isn't signed in on Studio server](images/environments-move-warning.png)

The target refuses a Move while it unpacks if its disk treats two files in `.context/` as the same one, such as `A.md` and `a.md` on most Macs. Nothing moves. Rename one of them, then try again.

After a Move, **History** shows the old copy as **Moved to** the computer. Restoring it asks whether to restore the copy too.

![History with one Workspace marked Move waiting with Retry and another marked Moved to Studio server](images/environments-move-history.png)

![The question whether to restore this copy of a Workspace that now lives on Studio server, with Restore this copy](images/environments-move-restore.png)

A Workspace that depends on a git-ignored file such as `.env` needs that file on the target, or its value from Infisical. See [Workspaces](workspaces.md) for archiving and History, and [Integrations](integrations.md) for Infisical.

## See also

- [Workspaces](workspaces.md)
- [Settings](settings.md)
- [Integrations](integrations.md)
- [Orchestration](orchestration.md)
- [CLI](cli.md)
