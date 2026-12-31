# Accounts, Machines and sync

Concierge works fully on one computer with no Account. This page covers what you add when you want your Projects, Tasks, Automations and Skills on more than one computer, or want to share a Task: Accounts on a Sync server, the Machines that sign in to them, the Recovery key, Conflict copies, Published copies and Collaborators. It ends with how to run a Sync server yourself.

## How the pieces fit

A **Machine** is one computer running Concierge. A **Sync server** is a server you or your team run, wherever you like. An **Account** is one person on a Sync server, known by their email address. Every Machine that signs in to the same Account keeps that Account's Projects, Tasks, Automations, Skills, Task history and Scratch in sync.

- A Machine can sign in to any number of Accounts, at most one per Sync server.
- Every Project, Task, Automation and Skill lives in exactly one Account, or on **This Machine only**. A thing on This Machine only stays on that computer and never reaches a Sync server.
- The Sync server stores what your Machines encrypted. Whoever runs it can't read your Tasks. It can see email addresses, Machine names, which events belong to the same Task, who shares a Task with whom, and how big and how often things are.
- A Folder is a path on the Machine that attached it. Another Machine of the Account maps it to a path of its own, or runs without it.
- Each turn of a Task runs on the Machine that sends it, with that Machine's own install of Claude Code, Codex, Pi or Muse Code. A Machine without the Harness can read the Task but not send in it.

Sync is optional. Without an Account, everything stays on This Machine only.

## Sign in to an Account

You sign in from **Settings**, in the **Account** section.

![The Account section with two Accounts, the Default Account row and the Add an Account button](images/machines-accounts.png)

![The Account section while signed out, with the Sync server and Email fields under Sign in](images/machines-sign-in.png)

To sign in the first time:

1. Open **Settings** and choose **Account**.
2. Under **Sign in**, enter the **Sync server**'s address, for example `https://sync.example.com`, and your **Email**.
3. Select **Send code**. The server mails a six-digit code to that address. The code works for ten minutes.
4. Under **Enter the code**, type the code and select **Sign in**.

An address that has no Account on that server gets a new one, if the server allows sign-ups. Concierge says so above the code field. To start over with another address, select **Use another address**.

Select **Add an Account** to sign in to a second Account on another Sync server. Each Account is a card in the **Accounts** list. The card shows the email address (or the Alias, below), the server's host name, when this Machine **Last synced**, and how many changes are **not sent yet**.

### The Recovery key

Everything in an Account is encrypted with a key that only your Machines hold. The **Recovery key** is what a new Machine needs, besides the emailed code, to read the Account.

When you make a new Account, Concierge shows the **Recovery key** once, on a **Save your Recovery key** screen.

![The Save your Recovery key screen with the key, a Copy button, a warning and the unticked confirmation checkbox](images/machines-recovery-key.png)

1. Select **Copy** and store the key in a password manager, or write it down.
2. Tick **I've stored it somewhere safe**. **Done** stays off until you do.

Nobody can recover the key, the Sync server's operator included. If you lose it and every Machine signed in to the Account, the Account's data is gone.

To add a Machine to an Account that exists already, sign in with the code as above and enter the Recovery key in the **Recovery key** field (32 letters and digits). Without the key, the Machine signs in but syncs nothing. An Account in that state shows a locked card with a **Recovery key** field and an **Unlock** button.

![The Enter the code form with the Code and Recovery key fields filled in](images/machines-code.png)

![Two Account cards, one of them locked with a Recovery key field, an Unlock button and an error saying the key didn't match](images/machines-locked.png)

To replace the key, go to the Account's card, opening its **Details** if you have several Accounts, and select **Make a new Recovery key…**. The old key stops working. A new Machine can then read the Account only with the new key. Machines already signed in keep syncing.

![The Make a new Recovery key? question with Cancel and Make a new key buttons](images/machines-new-key-dialog.png)

The new key is then shown once, on a **Save your new Recovery key** screen.

![The Save your new Recovery key screen with the confirmation ticked and Done enabled](images/machines-new-recovery-key.png)

## Manage an Account

An Account's card holds its settings. With two or more Accounts, select **Details** on a card to open them.

![An Account's details: Alias, this Machine and another Machine, Key fingerprint and Recovery key](images/machines-account-details.png)

In this view the Sync server did not answer, so a notice says the Machines below are from the last time it did. When the server answers, the notice is absent.

### Alias

The **Alias** is a name you give the Account on this Machine, shown in place of its email address. Type it and press `Enter`, or leave the field. Other Machines don't see it. The email address is the field's placeholder.

### Machines

The card lists every Machine signed in to the Account. A Machine's name is its computer's host name, cut to the length the server keeps. Your own is tagged **This Machine**. Each other Machine shows **Last seen** with a relative time, or **Not seen yet**.

To sign another Machine out, select **Sign out** beside it and confirm. That Machine stops using the Account and needs a new code to sign in again. The Machine finds out the next time the server reaches it.

![The question asking to sign the Machine ada-desktop out, with Cancel and Sign out buttons](images/machines-sign-machine-out.png)

### Key fingerprint

**Key fingerprint** is a short form of your Account's key that **Collaborators** see for you. Select the copy icon beside it to copy it. See [Collaborators](#collaborators).

### Sign out of an Account

Select **Sign out…** on the card.

1. Concierge counts what leaves this Machine: Projects, Tasks, Automations and Skills of the Account. A Project takes its Tasks, Memory and Automations with it.
2. Optionally tick **Move them first to** and pick another Account or **This Machine only**.
3. Select **Sign out**.

![The Sign out dialog with the count of what leaves this Machine, the last-Machine warning and the Move them first to picker open](images/machines-sign-out.png)

The Sync server keeps what it holds. Signing in again with the Recovery key brings it back.

If this is the Account's last Machine, the server keeps nothing: the button reads **Sign out and delete Account** and the dialog warns that this deletes the Account and everything in it from the Sync server, and can't be undone. If the server hasn't said which Machines it has, the dialog says the Machine may be the last.

If the server can't be reached, the sign-out fails and the card offers **Try again** or **Sign out on this Machine only**. The second removes the Account's data from this Machine without telling the server. The server still lists this Machine and refuses its next sign-in until another Machine or the server's operator signs it out.

![An Account card saying you're still signed in on this Machine, with Try again and Sign out on this Machine only](images/machines-sign-out-failed.png)

![The question confirming Sign out on this Machine only](images/machines-sign-out-here.png)

### When another Machine signs you out

If another Machine of the Account, or the server's operator, signs this Machine out, the card shows **Signed out elsewhere**. Its Tasks and Projects stay on this Machine but don't sync. Select **Sign in again** to resume, or **Remove from this Machine** to drop the Account. If the Machine holds changes the server never got, **Remove from this Machine** is refused and says what removing would lose. **Remove anyway…** then appears. It asks to confirm, and those changes are lost.

![An Account card marked Signed out elsewhere, with unsent changes, Sign in again and Remove anyway](images/machines-signed-out-elsewhere.png)

![The question confirming that the Account is removed from this Machine](images/machines-remove-here.png)

## Choose where things live

### The Default Account

The **Default Account** row at the top of the Account section sets where new Chats and Tasks outside a Project start. It can be an Account or **This Machine only**.

![The Default Account picker listing two Accounts and This Machine only](images/machines-default-account.png)

### Per Task, Project, Automation and Skill

- With two or more Accounts, a new Task outside a Project has an Account chip in the Composer. Choose where the Task syncs before you send the first message; after that the chip is gone.

  ![The Composer's Account menu with two Accounts and This Machine only](images/machines-account-menu.png)

- With two or more Accounts, the sidebar groups Projects under their Account, with **This Machine only** as its own group.
- A new Project's naming box has a line, **In** *Account*, that you click to move the new Project to the next Account.

  ![The sidebar grouped by Account, with a new Project's naming box and the line saying which Account it goes in](images/machines-sidebar.png)

- To move something later, open its row menu and choose **Move to Account…** (**Move to…** for a Project), then pick the destination and select **Move**. A Project takes its Tasks, Instructions, Memory and Automations with it; an Automation takes its Runs. The dialog says when the thing is removed from the old server for good.

  ![A Task's row menu with Move to Account…](images/machines-row-move-menu.png)

  ![The move dialog with the Move to picker open on another Account and This Machine only](images/machines-move-picker.png)

  ![The move dialog after a refused move, with the Move to picker, the reason and Try again](images/machines-move.png)

  A move that is refused says why, and **Try again** repeats it.
- The Skills list has the same **Move to Account…** button, and the Automation editor has an Account row.

  ![The Account picker of a new Skill, open in Settings under Skills](images/machines-skill-account.png)

A message can take files from another Account's things, or from This Machine only, to the Task's server. A strip above the Composer says so before you send.

![A Task with a strip above the Composer saying the message takes two files from one Account to another server](images/machines-carried-files.png)

### Remove a Task from the server

A deleted Task can be removed from the Sync server for good: in **Settings** under **Tasks and storage**, choose **Remove from the server** on the deleted Task. Its history, files and Published copies are deleted from the server, and every Machine that has it drops its own copy the next time it syncs. This can't be undone.

## Conflict copies

When two Machines change the same lines of a Project's Instructions or Memory file, Concierge keeps one version in place and saves the other as a **Conflict copy** beside it. Changes to different lines merge without a copy. A file larger than 4 MiB isn't merged, so it also makes a copy.

The index of a Project's Memory, `MEMORY.md`, is different. Concierge combines the lines of both versions, so memories saved on two Machines are all listed and there is no copy to clean up. If both Machines changed the line of the same memory, the newer line stays. The index gets a Conflict copy only when it is larger than 4 MiB or isn't text, or when a Machine with an older version of Concierge merged it.

The copy's name carries the Machine whose version lost: the Instructions file `CLAUDE.md` gives `CLAUDE.conflict-<machine>.md`, and a Memory file `notes/a.md` gives `notes/a.conflict-<machine>.md`. A second copy of the same file from the same Machine gets a number. Concierge stops making more after 20 copies of one file.

A Project with Conflict copies shows a warning badge in the sidebar. Select it for the list. Each entry opens in your default app.

![The Conflict copies menu under a Project's warning badge](images/machines-conflict-copies.png)

The badge stays until you delete the copies. Merge what you want to keep into the main file, then delete the copy.

## Published copies

A **Published copy** is a read-only copy of a Task as it stood when you published it. It opens in a web browser from its address.

To publish a Task:

1. Select **Publish** in the Task's header. While no Account is signed in, the panel offers **Open Account settings** in place of its **Publish** button.
2. In the **Published copies** panel, select **Publish**.
3. Select **Copy address** to copy the address, or **Open** to open it in your browser.

![The Published copies panel with two copies, each with Copy address, Open and Unpublish](images/machines-publish.png)

![The Published copies panel while signed out, with Open Account settings](images/machines-publish-signed-out.png)

What to expect:

- The copy holds the Task's history up to that moment and its Outputs in the Scratch. Attachments and Work files aren't included. Turns you send later don't appear.
- The address carries the key that decrypts the copy, after a `#`. The browser decrypts it, so the Sync server can't read it, and the page needs JavaScript. Share the whole address, key included.
- **Publish again** makes a new copy at a new address. The old copy stays until you unpublish it. The header button shows **Published** with the number of copies.
- **Unpublish** deletes the copy's files from the server and its address stops working.

  ![The question confirming Unpublish](images/machines-unpublish.png)

- Who can open a copy is the server's setting `open_to`: anyone with the address (the default), only people with an Account on that server, or nobody, which turns publishing off. With Accounts only, the page asks for a code the server mails.
- Published copies count against the Account's storage limit on the server.

In the browser, a copy shows the title, when it was published, your messages and the answers, the tool calls folded away and the Outputs.

![A Published copy in a browser: the title, a message, a folded work line, an answer with a table and totals.csv under Outputs](images/machines-published-copy.png)

With `open_to` set to `accounts`, the page asks for your email address first and then for the code.

![The browser page asking for an email address to read a copy](images/machines-published-sign-in.png)

![The browser page asking for the six-digit code](images/machines-published-code.png)

## Collaborators

A **Collaborator** is another Account on the same Sync server that you invite into a Task. They see the Task on their own Machines and can send its next message.

To invite someone:

1. Open the Task and select the **Collaborators** button in its header.
2. Type their email address and select **Invite**. They need an Account on your Sync server. The server answers with an error if the address has none.

![The Collaborators panel with an invite field, three people and their key fingerprints, one flagged as changed](images/machines-collaborators.png)

What to expect:

- Each Collaborator's message runs on their own Machine, with their own install of Claude Code, Codex, Pi or Muse Code and its sign-in. A Collaborator picks their own Access level for the turns they send.
- A Task in a Project can't be shared. The button is off and says to move the Task out of its Project first.
- The panel lists everyone with a **Key fingerprint**, the starter's included, marked **Started the Task**. Compare each fingerprint with that person outside Concierge. If it doesn't match, a key may have been swapped: share nothing until it does. A warning appears when someone's key changed after they were invited, or after you joined.
- While someone in another Account types, the line above the Composer says so.
- Select **Remove** beside a Collaborator and confirm. The Task stops reaching their Machines. What they already received stays there. A Collaborator who was removed sees that the owner removed them.

![The question confirming that a Collaborator is removed from the Task](images/machines-remove-collaborator.png)

## Run a Sync server

You can run the Sync server yourself. It is one binary, `concierge-server`, with its data in SQLite. It speaks plain HTTP and listens on `127.0.0.1:8470` by default, so put a reverse proxy that does TLS in front of it. Install the apps as in [the Linux install guide](../../linux-install.md) or [the macOS install guide](../../macos-install.md); the server is separate.

The server's full guide is `packaging/server/README.md`. The config file is documented key by key in `crates/ensemblr-server/config.example.toml`. The server reads it from `--config`, else from `CONCIERGE_SERVER_CONFIG`, else from `/etc/concierge-server/config.toml`. An unknown key stops it with an error naming the key.

### What the config sets

| Key | What it does |
| --- | --- |
| `listen` | Address and port. Use `0.0.0.0:8470` inside a container. |
| `database` | The SQLite file. Default `/var/lib/concierge-server/concierge.db`. |
| `address` | The public address behind the proxy. Emails name it. Without it they say "a Concierge Sync server". |
| `trusted_proxies` | Proxies trusted to set `X-Forwarded-For`, used for rate limits. |
| `accounts.sign_ups` | Whether an address with no Account can make one. When `false`, existing Accounts can still sign in more Machines. |
| `accounts.allowed_domains` | Email domains allowed to get a code. Empty allows every domain. |
| `mail.transport` | `smtp` mails codes. `log` writes them to the server's log, for trying the server out only. |
| `mail.smtp` | `host`, `security` (`tls`, `starttls` or `none`), `port`, `username`, `password_file` and `from`. |
| `mail.max_codes_per_hour` | The most sign-in codes the whole server mails in an hour, whoever asks. Default 200, at least 1. Over it, the server refuses every code request and tells the client how long to wait before trying again. |
| `published.open_to` | `anyone`, `accounts` or `nobody`. |
| `limits.file`, `limits.account` | The largest file the server keeps (default 100 MiB, at most 4 GiB) and the most it keeps per Account (default 10 GiB). |

The environment variable `CONCIERGE_SERVER_SMTP_PASSWORD` overrides `password_file`. `CONCIERGE_SERVER_LOG` sets the log level, such as `info`. The per-client rate limits are fixed, and an IPv6 client counts as its /64. For one email address asked for from one network: 5 codes per 15 minutes, and 10 wrong codes per 15 minutes, counted only when a code was waiting. Wrong codes are also capped at 30 per day for an address from one network and 100 per day for an address from anywhere. For one IP address: 20 codes per hour and 30 sign-in tries per 15 minutes. A request over any limit is refused with the number of seconds to wait. `mail.max_codes_per_hour` is the server-wide cap on top of them.

### Docker

A `server-v<version>` tag publishes `ghcr.io/ensemblr-hq/concierge-server:<version>`, for linux/amd64. Use the version tag when you need a particular release. `:latest` follows the highest final version, so a pre-release never gets it and a patch tagged on an older branch doesn't take it over. The image runs as uid 65532, keeps its database in the volume `/var/lib/concierge-server` and expects the config at `/etc/concierge-server/config.toml`. Mount your config there and publish port 8470. The README has a full `config.toml` and `compose.yaml`, a Caddy example for TLS and the `trusted_proxies` setting a Docker bridge needs.

### NixOS

Import the flake's `nixosModules.default` and set `services.concierge-server`.

| Option | What it does |
| --- | --- |
| `enable` | Runs the service. |
| `package` | The server package. Defaults to the flake's own. |
| `settings` | The config file, as Nix. |
| `smtpPasswordFile` | A file outside the Nix store holding the SMTP password. |
| `openFirewall` | Opens the TCP port of `settings.listen`. |

The service runs as the user `concierge-server` with `/var/lib/concierge-server` as its state directory. The module installs a `concierge-server` wrapper for the admin commands below; run it with `sudo`.

### Admin commands

The commands run on the server's host and open the database directly. The app has no admin role.

```
concierge-server accounts list
concierge-server accounts remove <email>
concierge-server machines list [--account <email>]
concierge-server machines remove <machine id>
concierge-server published list
concierge-server unpublish <id>
```

A removed Machine finds out within about half a minute while it is connected.

Finally, in the apps, enter the server's public address (`https://sync.example.com`) in **Settings** under **Account**.

## See also

- [Tasks](tasks.md): the Composer, and the Account chip on a new Task.
- [Projects](projects.md): Instructions and Memory, where Conflict copies appear.
- [Access levels and the sandbox](access.md): the Access level a Collaborator picks for their own turns.
- [Connectors](connectors.md)
- [Automations](automations.md): Run machines and an Automation's Account.
- [The `concierge` command line](cli.md)
- [Concierge overview](README.md)
