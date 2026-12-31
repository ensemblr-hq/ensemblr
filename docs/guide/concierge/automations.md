# Automations

An Automation is a saved Task that Concierge starts for you. You write the prompt once, pick what starts it, and every time that Trigger fires Concierge starts a Run: a new Task made from the Automation's settings. This page covers how to make and manage Automations, the five kinds of Trigger, Slugs, Run history and the Machines a Run happens on.

Automations run whether or not the Concierge window is open, because the daemon watches the Triggers. The daemon has to be running, which it is after you log in.

## What an Automation holds

An Automation is a Task definition plus a Trigger. Each Run starts with:

- the prompt you wrote;
- the Project, if you picked one, with its Instructions, Memory and Folders;
- the Folders you added on top of the Project's, any of them set to Read only;
- an Access level, an Approval mode and Grants;
- the Connectors you allowed or turned off for it (see [Connectors](connectors.md)).

A new Automation starts at the **Folder access** Access level and the **Ask** Approval mode, so a Run works in its Folders, with a limited network, and asks before it writes or runs a command. Nobody watches a Run, so raise the level only when the prompt needs it. See [Access levels and Grants](access.md) for what each level allows. Automations keep their own settings and don't follow the defaults you set for new Tasks.

![The Access level menu of an Automation, open with Folder access ticked, under its Project and Folders](images/automations-access-menu.png)

The **Approval mode** menu offers **Ask**, **Auto** and **Never ask**. The **Grants** section below it switches on **Browser control** and **Computer use** where the Access level allows them. Browser control works only in Claude Code, so a Run on Codex, Pi or Muse Code starts without it.

![The Approval mode menu open on an Automation, with the Grants section behind it](images/automations-approval-grants.png)

Picking **Never ask** asks **Use Never ask?** first. **Use Never ask** goes ahead, **Cancel** keeps the mode you had.

![The Use Never ask? dialog with Cancel and Use Never ask](images/automations-never-ask.png)

**Project** picks the Project, or **No Project**.

![The Project menu of an Automation, listing No Project and the Projects](images/automations-project-menu.png)

**Add Folder** asks whether the Run may **Read and write** the Folder or has it **Read only**. The icon at the start of a Folder's chip opens the same two choices, and the **×** takes a Folder of the Automation's own out. A Project's Folders have no **×**.

![The Add Folder menu with Read and write and Read only](images/automations-add-folder-menu.png)

![The menu on the Receipts Folder chip, with Read and write ticked](images/automations-folder-mode-menu.png)

A Run uses the Harness that is the default in Settings when it is ready, and the first ready Harness otherwise. The Automation itself stores no Harness.

## Make an Automation

In the app:

1. Choose **New Automation** at the bottom of the sidebar's **Automations** section. With two or more Accounts, open the arrow beside **New Chat** and choose it there. On macOS it is also in the File menu. A Project's **Automations** tab has its own button, which starts an Automation in that Project.
2. Type a name where it says **Name this Automation**.
3. On the **Prompt** tab, write what the agent should do each time, in the box that says **What should the agent do each time this runs?** The prompt is Markdown. **Edit** and **Read** switch between the text and its formatted view, and **Open in editor** opens it in your Markdown app. Saving it there brings it back.
4. On the **Settings** tab, pick a Trigger and fill in its settings (below), then the Project, Folders, Access level, Approval mode, Grants and Machines.
5. Choose **Save**, or press `⌘S` on macOS or `Ctrl+S` on Linux.

The editor's tabs switch with `⌘1` to `⌘4` on macOS and `Ctrl+1` to `Ctrl+4` on Linux: **Prompt**, **Settings**, **Connectors** and **Runs**.

![The Prompt tab of the Weekly receipts Automation, with the formatted prompt and the Edit and Open in editor buttons](images/automations-prompt-tab.png)

The **Connectors** tab sets what each Run may use. See [Connectors](connectors.md).

![The Connectors tab of an Automation, with a setting for each Connector and for Other Connectors](images/automations-connectors-tab.png)

If something is missing, Save says **Can't save yet** and names the fields to check. A dot on a tab marks unsaved changes; a red dot marks something Save would refuse. Leaving the editor with unsaved changes asks **Save the changes to this Automation?**, with **Keep editing**, **Discard** and **Save**.

![The bar asking Save the changes to this Automation?, with Keep editing, Discard and Save above the editor](images/automations-save-changes.png)

![A new Automation that Save refused, naming the Name, the Prompt and the Schedule, with red dots on two tabs](images/automations-save-refused.png)

While a Task is using your computer, you can't save an Automation, start one with **Run now**, turn one on, rename one or move one to a Project.

A new Automation starts turned on.

![The Settings tab of an Automation, with the five Trigger kinds and a weekly schedule](images/automations-trigger-schedule.png)

A Project's **Automations** tab lists the Automations that run in it, each with its last Run and a switch.

![The Automations tab of the Taxes 2026 Project, with one Automation, its switch and the New Automation button](images/automations-project-tab.png)

From the command line:

```
concierge automation create --name "Weekly receipts" \
  --prompt "Sort the new receipts into one summary." \
  --folder ~/Receipts --schedule "0 9 * * MON"
```

`--name`, `--prompt` and exactly one Trigger flag are required. The other flags are in [the CLI flags](#cli-flags) below.

## Triggers

An Automation has one Trigger. You pick it with the buttons at the top of the **Trigger** section on the **Settings** tab, or with one Trigger flag on the command line. **Run now** and `concierge automation run-now` work whatever the Trigger, and on a disabled Automation too. `concierge run` needs an enabled Automation whose Trigger is **Terminal command**.

| Trigger | Fires when | Setting | CLI flag |
| --- | --- | --- | --- |
| **Schedule** | A cron expression matches, in your local time | The schedule | `--schedule "EXPR"` |
| **Watched Folder** | Something in the Folder changes | One Folder, by full path | `--watch DIR` |
| **Local webhook** | A program on this computer calls the Automation's URL | A URL and a secret, made for you | `--webhook` |
| **Login or wake** | You log in, or the computer wakes from sleep | None | `--login` |
| **Terminal command** | You run `concierge run <slug>` | None | `--terminal` |

### Schedule

The **Schedule** row has two forms. The simple one has day buttons (**Mon** to **Sun**) and an **Hour** and **Minute** picker after **at**. **Advanced: cron** opens a text field for a cron expression. A schedule the simple form can't show says **Edit this schedule in cron below. It needs more than days and a time.**, and **Pick days and a time instead** goes back.

![The Hour menu open under a weekly Schedule](images/automations-hour-menu.png)

![The Minute menu open with 00, 15, 30 and 45](images/automations-minute-menu.png)

![A schedule of every 15 minutes, edited in the cron field with the Pick days and a time instead button](images/automations-cron-only.png)

A cron expression has exactly five fields: minute, hour, day of the month, month and weekday. `0 9 * * 1-5` is every weekday at 09:00, and `0 9 * * MON` is Mondays at 09:00. Seconds and years aren't accepted. A blank expression, one with the wrong number of fields and one the parser can't read are all refused, and the editor tells you why as you type. The header reads the schedule back in words, such as **Next Run Monday at 09:00, in 5 d**.

![Advanced: cron open with 0 9 * * MON read back as Every Monday at 09:00](images/automations-advanced-cron.png)

Concierge keeps a checkpoint for each schedule:

- If the daemon was stopped or the computer slept through several matches, Concierge starts one Run for all of them when it returns, not one per match.
- If the clock goes back, nothing fires.
- Saving a schedule resets its checkpoint, so matches from before the save don't fire. The same goes for turning an Automation back on after you disabled it.
- If the computer's clock is far behind, schedules wait until it is right again, and the Automation shows that as its problem.

### Watched Folder

Choose **Choose Folder** (or **Change Folder**) and pick a Folder. A Run starts when something in that Folder, or anywhere below it, changes. Reads don't count.

![The Watched Folder Trigger with the Inbox Folder and the Change Folder button](images/automations-watched-folder.png)

Concierge waits until the Folder has been quiet for 2 seconds before it starts the Run. If changes never stop, it starts one after 30 seconds anyway. A burst of changes makes one Run.

Concierge ignores changes it makes itself: its history database, Project directories, each Run's Scratch, Claude Code's own directory and Concierge's configuration. While a Run of the Automation works, and for a short moment after, changes in the watched Folder count as the Run's own and start nothing, so a Run that writes into its own Folder doesn't start itself again.

The Folder must exist. If it doesn't, or can't be watched, the Automation shows a problem and Concierge tries again with a growing wait.

### Local webhook

After you save, the **Trigger** section shows the **URL** and the **Secret**, each with a copy button. The secret stays hidden on screen. The URL has the form `http://127.0.0.1:47831/hooks/<automation id>`. The port is 47831 unless you set `CONCIERGE_WEBHOOK_PORT` for the daemon. If that port is taken, webhooks are off and the daemon runs on; the Automation shows the problem.

Call it with a POST from the same computer and send the secret as a bearer token:

```
curl -X POST -H "Authorization: Bearer SECRET" "URL"
```

Paste the **URL** and the **Secret** from the Trigger section in place of `URL` and `SECRET`, and keep the quotes around the URL. A body is optional: it may be at most 64 KiB, and you send it with a `Content-Length` header, not chunked. Concierge reads the body and throws it away. It never reaches the prompt. Concierge answers each call once:

| Answer | Meaning |
| --- | --- |
| `202` | A Run started. |
| `401` | The secret is missing or wrong, or this Machine has no enabled Automation with a webhook at that address. The answer doesn't say which. |
| `403` | The request carried an `Origin` header or a `Host` other than the server's own, so a web page in a browser can't call it. |
| `404` | The address isn't a webhook's: it must be `/hooks/` and an Automation's id. |
| `405` | The method wasn't POST. |
| `400` | The request isn't valid HTTP, or its `Content-Length` isn't a number. |
| `408` | The request took too long to arrive. |
| `411` | The body was sent in chunks. Send it with a `Content-Length`. |
| `413` | The body is larger than 64 KiB. |
| `429` | The previous Run is still at work, so no Run started. |
| `431` | The request's headers are too large (over 16 KiB). |
| `500` | The Run couldn't start. Concierge's log has the reason. |
| `503` | Concierge is stopping, is installing an update, is too busy to take the call, or didn't start the Run in time. |

**Make a new secret** replaces the secret, and the old one stops working at once. On the command line, `concierge automation secret <automation>` prints the URL and secret, and `--rotate` makes a new one first. Editing an Automation keeps its secret unless you change its Trigger to another kind.

![An Automation with a Local webhook Trigger, showing its URL and secret](images/automations-webhook-trigger.png)

### Login or wake

A Run starts when you log in and when the computer wakes from sleep. A wake starts at most one Run per 30 seconds.

![The Login or wake Trigger, with a warning that logind is not answering](images/automations-login-or-wake.png)

On Linux, Concierge learns about logins and wake from logind. A daemon that restarts inside the same login doesn't count as a new login. On macOS there is no logind: a reboot counts as a login and a daemon restart doesn't, and sleep and wake come from the system's power notifications. If the daemon can't hear wake, the Automation shows that as a problem. Login still fires.

Concierge starts when you log in and keeps running in the tray (or the menu bar on macOS) with no window open, so these Automations work without opening the app.

### Terminal command

This Trigger fires when you run:

```
concierge run <slug>
```

The Settings tab shows the exact command under **Command**, with **Copy the command**.

![The Terminal command Trigger showing concierge run backup-check and a copy button](images/automations-terminal-command.png)

`concierge run` prints the new Run's Task id. Add `--follow` to follow the Task until it is idle. `concierge run` refuses an Automation with any other Trigger, and refuses a disabled one. Use `concierge automation run-now` to start those by hand.

### When a Trigger fires during a Run

A Trigger that fires while the Automation's previous Run is still at work (working, or waiting for you) starts nothing. For a webhook that is the `429` answer. A schedule skipped this way doesn't catch up. **Run now** always starts a Run, and so does `concierge run` on an enabled Automation with a **Terminal command** Trigger, even while the previous Run is still at work.

## Slugs

Every Automation has a Slug: the one word the command line knows it by. Concierge makes it from the name. Letters and digits stay and are lowercased, apostrophes are dropped, and every other run of characters becomes a single dash. `How's it going?` becomes `hows-it-going`. A name with no letters or digits becomes `automation`.

No two Automations share a Slug. The second Automation called `Receipts` gets `receipts-2`, the third `receipts-3`. An Automation keeps its Slug when you rename it only if the new name makes the same one; otherwise it gets the Slug of the new name. Another Automation coming or going never changes it.

Wherever a command takes an Automation, you can give its Slug, its name (case doesn't matter), its id or the start of its id. A Slug wins over a name, and a name wins over an id prefix. If several Automations match, the command lists their Slugs and asks you to name one. `concierge automation list` shows every Slug.

## Run now, enable, pause and delete

**Run now** in the header starts a Run without waiting for the Trigger. Its tooltip says what it does: **Start a Run without waiting for the Trigger**. When the Automation has unsaved changes, **Run now** starts a Run of the saved version. It works on a disabled Automation too.

The **Enabled** switch in the header pauses the Trigger. Turn it off and the Trigger starts nothing until you turn it back on, a schedule doesn't catch up on what it missed, `concierge run` is refused, and **Run now** still works. The sidebar row says **Disabled**. You can also use **Disable** and **Enable** in the sidebar row's menu, or the pause and resume buttons on a Project's **Automations** tab.

Right-click an Automation in the sidebar for its menu:

- **Rename**
- **Disable** or **Enable**
- **Move to Account…**, for an Automation outside a Project once you are signed in to an Account (see [Accounts and Machines](machines.md))
- **Move to Project**, with **No Project** to take it out of its Project
- **Delete…**

![The right-click menu of an Automation in the sidebar](images/automations-row-menu.png)

![The Move to Project submenu with No Project, Taxes 2026 ticked and Home](images/automations-move-to-project.png)

**Rename** turns the row into a text box.

![An Automation row turned into a text box holding Weekly receipts](images/automations-rename.png)

**Move to Account…** asks where it goes.

![The dialog moving Standup digest to another Account, saying its Runs move with it](images/automations-move-to-account.png)

**Delete…** asks **Delete the Automation "name"?** and says **Its Trigger goes with it. Its Runs stay, as Tasks.** The trash button in the editor's header does the same.

![The question before deleting the Automation Weekly receipts, with Cancel and Delete](images/automations-delete-dialog.png)

You can drag Automations in the sidebar to put them in the order you want.

Each row in the sidebar names the Automation's Project, then what it does next: **Disabled**, **Next Run in 2 d**, **Watching Inbox**, or the name of the Trigger. A row that shows **Won't start on its own** has a problem that stops its Trigger from firing. Hover over it for the reason.

The status chip in the header says **Listening** when the Trigger is armed and **Not listening** when it isn't. A disabled Automation shows **Disabled**.

## Runs

A Run is a Task that an Automation started. It goes through the same history as every other Task, so you can open it, read it and answer its Questions. See [Tasks](tasks.md). A Run in a Project is a Task in that Project, and the Project page lists it.

Open the **Runs** tab for the **Run history**. Each row shows a status chip, the Task's title, what started it and when. Choose a row to open its Task. The Run's cause is one of **Schedule**, **Watched Folder**, **Local webhook**, **Login or wake**, **Terminal command** or **Run now**.

| Status | Meaning |
| --- | --- |
| **Running** | The Task is working or between turns. |
| **Awaiting approval** | The Task waits for you to approve an action (Approval mode Ask or Auto, or a Connector set to Ask first). |
| **Awaiting answer** | The Task waits for you to answer Claude's Questions. |
| **Completed** | Claude finished the Task's first turn. |
| **Failed** | The first turn ended in an error. |
| **Interrupted** | The turn was cut short: you stopped it, or the daemon went down while it ran. |

A Run in **Ask** or **Auto** can stop to ask even where your own Claude Code or Codex rules allow the call. A Codex or Muse Code Run at Sandboxed asks about every command in **Auto**, and a Connector set to **Ask first** asks in **Never ask** too. Open the Run to answer. A Claude Code shell command, write or MCP call, a Codex shell command, or any call of a Muse Code Task, that nobody answers within 23 hours is refused, and the agent can go on without it. Other calls, such as a Codex patch, wait until you answer.

A Run stays in the history after you delete its Task. It then reads **Task deleted** and opens nothing. A Run also stays after you delete its Automation. Deleting a Run's Task shows **This Task is a Run of …. Run history keeps the Run, without its conversation.**

If the history can't be read it says **Couldn't read the Runs.** with **Try again**. A new Automation says **Runs show up here once the Automation is saved.**

![The Runs tab with Runs that are running, completed, failed, interrupted and awaiting approval](images/automations-run-history.png)

On the command line, `concierge automation runs <automation>` lists the latest 20 Runs, newest first: Task id, when, cause, status and title. A deleted Automation's Runs can still be listed if you give its whole id.

## Run machines

When you use Concierge on several Machines, an Automation says which of them run it. Those are its Run machines. Each Run machine watches the Trigger and starts its own Run, so a schedule on two Machines starts two Runs. They don't coordinate.

A new Automation runs on the Machine where you made it. On the **Settings** tab, the **Machines** section ("Where the Trigger fires and each Run happens.") lets you change that:

- Switch on **Every Machine** to run it on every Machine of the Account, including Machines that sign in later.
- Or leave that off and switch on the Machines you want. The list marks **This Machine.**, and a Machine that left the Account says **No longer signed in to the Account.**
- Pick at least one Machine, or Save refuses: **Pick at least one Machine to run it on.**

![The Machines section with Every Machine off and a switch for each Machine](images/automations-machines.png)

What happens when you start a Run by hand depends on where you are. On a Run machine, **Run now** starts the Run there. On a Machine that isn't one of the Run machines, **Run now** asks each Run machine to start one instead, and its tooltip says **Start a Run on** and the Machine names. The command line prints which Machines it asked.

A Machine only fires the Trigger of an Automation it is a Run machine of. A Folder for a watched-Folder Trigger has to exist on each of those Machines. Concierge keeps a Folder you didn't touch when you edit on a Machine that lacks the path.

Once you are signed in to an Account, a new Automation outside a Project has an **Account** row on the Settings tab that says where it syncs. Once saved, **Move to Account…** changes it. An Automation in a Project moves with its Project.

![The Account menu of a new Automation, listing two Accounts and This Machine only](images/automations-account-menu.png)

For syncing, Accounts, Machines and the Sync server, see [Accounts and Machines](machines.md).

## CLI flags

`concierge automation` takes these subcommands:

| Command | Does |
| --- | --- |
| `list` | Lists Automations: id, Slug, name, Trigger, whether it is `armed`, `not armed` or `off`, the next and last Run, and any problem. |
| `create` | Makes one. Needs `--name`, `--prompt` and one Trigger flag. |
| `edit <automation>` | Changes only what you name. |
| `enable <automation>`, `disable <automation>` | Turn the Trigger on or off. |
| `delete <automation>` | Deletes it. Its Runs stay. |
| `runs <automation>` | Lists its latest 20 Runs. |
| `run-now <automation>` | Starts a Run now. `--follow` follows the Task until it is idle. Without it, the Task id is printed. |
| `secret <automation>` | Prints the webhook URL and secret. `--rotate` makes a new secret first. |

`create` and `edit` take these flags:

| Flag | Meaning |
| --- | --- |
| `--name`, `--prompt` | The name and the prompt. |
| `--project PROJECT` | The Project, by name, id or start of its id. |
| `--folder DIR` | A Folder for each Run. Repeat it. On `edit`, the Folders you name replace the Automation's own. |
| `--read-only DIR` | Make a Folder Read only for each Run, one of the Automation's or its Project's. Repeat it. |
| `--access LEVEL` | The Access level. `create` uses Folder access unless you name one. |
| `--ask`, `--auto`, `--never-ask` | The Approval mode. `create` uses Ask unless you name one. `--never-ask` asks you to confirm, and `--yes` confirms without asking, as a script must. |
| `--grant NAME` | Switch a Grant on: `browser-control` or `computer-use`. Repeat it. A Run on Codex, Pi or Muse Code starts without `browser-control`. |
| `--connector NAME` | Limit each Run to this Connector. Repeat it. Every other Connector is Off for the Automation. |
| `--unseen` | With `--connector`, accept a name this computer hasn't seen, for a Connector of another Machine. |
| `--machine MACHINE` | Run on this Machine of the Account. Repeat it. A new Automation runs on this Machine alone unless you name others. |
| `--every-machine` | Run on every Machine of the Account. |
| `--schedule EXPR`, `--watch DIR`, `--webhook`, `--login`, `--terminal` | The Trigger. `create` needs exactly one. `edit` keeps the current Trigger unless you name one. |

`edit` also takes `--no-project`, `--no-folders`, `--no-grants` and `--all-connectors`, which remove what the name says. `--all-connectors` drops the limit on Connectors, so Runs follow the defaults again. Without a flag for a field, `edit` leaves it as it is.

## See also

- [Tasks](tasks.md): what a Run's Task is and how to work in it
- [Projects](projects.md): Instructions, Memory and Folders that come with every Run
- [Access levels, Grants and Approval modes](access.md)
- [Connectors](connectors.md): what a Run may use
- [Accounts and Machines](machines.md): Run machines, syncing and Accounts
- [The `concierge` command line](cli.md)
- [Concierge guide](README.md)
