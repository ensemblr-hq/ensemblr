<!-- Not released yet. To release: rename this file to v<version>.md, put the version in place of each <version>, and delete this comment. -->

**Ensemblr 0.2 can no longer migrate.** If you're on 0.2, install the current version and add your Projects by hand. A 0.2 install that still updates itself gets this release with no migration, and on macOS it doesn't open again by itself. If your Mac runs macOS 13 or older, or your Linux has a glibc older than 2.39, this release won't run there: turn off **Update Ensemblr automatically** in 0.2's settings.

This release puts Concierge in the macOS Share menu, gives Ensemblr's automations pages of their own, removes the move from 0.2 and fixes updates, Plan Mode and queued messages. It also tightens Concierge's sandbox on macOS. On 0.3.0 or later, the apps download this update by themselves; click **Restart** when offered. If this release fails to start after the update, the app can put back the version it replaced, as long as that version can read the data and its backup passes a check.

**If you have a Fleet, update every Machine in it.** Until a Machine runs this release, it shows **Needs an update** and the others can't reach it.

## New in Concierge

- On macOS, you can share files, pages, text and pictures to Concierge from any app with a Share menu. macOS leaves it off, so turn on **Concierge** in **System Settings → General → Login Items & Extensions → Sharing** (on macOS 14, under **Privacy & Security → Extensions**).
- A Task hears by itself from Ensemblr when a Session it started or steered finishes, fails or is stopped without reporting back, and when it waits for your answer or approval. You hear that it waits even if it already sent the Task a progress note.

## Changes in Concierge

- A Claude Code Task asks before a shell command, write or MCP call that your own Claude Code rules allow, and a Codex Task before a command that your rules in `~/.codex/rules` allow. In **Ask** that includes commands like `ls`, and in **Auto** a permanent delete. **Never ask** adds no question. One of these calls that is still unanswered after 23 hours is refused.
- A Sandboxed Codex Task asks about every command in **Auto** as well as **Ask**, and **Never ask** refuses the ones your rules used to let through.
- A Codex Task needs Codex 0.166 or later. On an older one it fails and says which version to install.
- On macOS, only a Claude Code Task can reach the login keychain below Full access. In a Codex or Pi Task, a sign-in kept there, Git's keychain helper and a `gh` token in the keychain work at Full access only.
- If detaching a Folder, from a Task or its Project, takes it away from a working Task, the agent stops at once and the history offers **Continue**.
- While Ensemblr waits for you to confirm a Task's write, the Task says so above its message field.
- A linked Ensemblr Project that both a Task and its Project link shows as one chip marked **Task and Project**, and you can remove the Task's own link.
- A Bridge Task gets messages from Ensemblr only while its Ensemblr Connector is on. While it is Off, they become notifications in Ensemblr, and Settings says so.

## Fixes in Concierge

- On macOS, a Claude Code Task below Full access can save items in the login keychain.
- On a Mac with Nix, a Task below Full access can start programs from `/run/current-system`, your shell among them.
- A Codex or Claude Code home you moved with `CODEX_HOME` or `CLAUDE_CONFIG_DIR` is hidden from the other Harnesses' Tasks.
- A Sandboxed Codex or Pi Task no longer skips a command you ask it to run. It was told that it has no shell, although it can ask you about each command.
- Pi and Codex installed with npm under a prefix of your own start in a sandboxed Task. Below Full access, a Task on one of them reads the `node_modules` folder around it and can't change it, even at Home access, where such a Task could write most of the installed package.
- A sandboxed Task can't open your secrets through a link left where a tool folder or a `PATH` folder was missing. A Task at Home access could make such a link.
- A sandboxed Task can't swap a folder it writes for a link and so open whatever the link leads to when it next starts. Concierge also no longer follows a link that a Task left in its folders when it syncs, trashes or imports files. A Folder that has been replaced with a link since you attached it stops the Task with a message; detach it and attach it again.
- Pi and Codex installed globally with pnpm 11 start in a sandboxed Task too, on a Mac and under a `PNPM_HOME` of your own.
- The Access level list no longer says that a Sandboxed Task has no shell and only its Scratch. It says the Task reaches files only in its Scratch and its Project's own directory and Memory.
- **Settings → Defaults** names the Grants a lower Access level switches off in your language, not in English.
- An Automation's trigger choices wrap onto a second row in languages with long names, such as Spanish, instead of running off the page.
- Messages from Ensemblr's agents are saved, so those still waiting survive a restart or update and a repeated one starts no second turn. One that became a notification while Concierge was away reaches its Task when Concierge comes back, unless you opened it first.
- Concierge connects to Ensemblr again after an outage, and a Task whose turn Ensemblr's restart cut off from its tools is told when they return.
- A Task loses a Project's Linked Ensemblr Projects as soon as it leaves that Project. When Ensemblr doesn't answer, the Task is told which links it can't reach and Concierge asks again on the next turn.
- A Folder attached to both a Task and its Project no longer shows as missing when either copy has a path on this computer.
- A Claude Code Task below Full access can no longer change the settings or hooks in a home you moved with `CLAUDE_CONFIG_DIR`, and it can resume there.
- If `~/.claude` or `~/.codex` is a link to a folder such as `~/.config`, an agent below Full access can no longer change the shell, Git or autostart settings in it. A link at `~/.claude`, `~/.codex` or `~/.pi/agent` that leads into your shell startup or autostart folders no longer lets one write there either.
- On Linux, programs installed with Homebrew run in a sandboxed Task.
- On Linux, a new file at the top of a Folder no longer disappears when the agent stops. Where a Folder can't keep one, creating it fails with an error.
- The Composer's Ensemblr Bridge menu no longer cuts off or overflows its rows in Greek and Russian.

## New in Ensemblr

- The Issues view lists the open GitHub and GitLab issues of your Projects' repositories beside the Linear and Kaneo ones. You can search and edit them there and start a Workspace from one, also when it is assigned.
- Each repository has an **Automations** page in Settings, with its issue pickups and scheduled commands. A row says what stands in its way and has the button that fixes it.
- You can add and edit scheduled commands in the app, as well as pickups. The change goes to a new Workspace unless you pick another. An automation still runs only after you merge it and turn it on.
- **Set up the factory** on that page opens a chat in a new Workspace with `/factory:adopt` typed in. Nothing starts until you send it.
- In a Fleet, a repository can run its automations on a Machine of its own, while the others stay on the default. Choose it under **Runs on**, or with `ensemblr automation machine set <MEMBER> --project <PROJECT>`. Repositories that can take the same issue have to share a Machine, and Ensemblr refuses a choice that would split them.
- **Settings → You → Automations** lists the automations of every repository on your connected Machines, with where they run, what they do now and what the latest run did.
- **Runs…** shows the last 50 runs of an automation, with links to the issues and Workspaces of each.
- Ensemblr tells you once when an automation can't run, starts to fail or is ready to turn on. A Machine that sleeps or can't be reached causes no notice, nor does one failed fetch after it wakes.
- The Board and the sidebar mark the Workspaces that pickups made, and the Board can show only those. In the Backlog, an issue that a batch gave to an agent names the Workspace that has it, and the Issues view opens that Workspace. No second one can be made from the issue.

## Changes in Ensemblr

- Merging a pull request now also closes the Linear and Kaneo issues that lines such as `Closes ENG-12` in its description name, when the repository's Issue links take them or they are sub-issues of the Workspace's issue. The merge dialog and `ensemblr pr merge` name them first and say why any stays open.
- **Move from Ensemblr 0.2…** and `ensemblr cutover` are gone. A root folder that already came over from 0.2 still works as before.
- On macOS, `Ensemblr.app/Contents/MacOS/ensemblr` now starts the app, not the command-line tool, although the 0.3.2 notes said it would keep working. Replace your own symlinks with an alias in your shell's startup file: `alias ensemblr=/Applications/Ensemblr.app/Contents/MacOS/ensemblr-cli`. If Linear's Custom script still uses the old path, click **Update** in **Settings → Integrations → Linear**.
- Picking a file in the command palette opens it, and the palette no longer lists folders under **Files**.
- **Open in…** works for any Workspace, from the sidebar, the Board and the command palette, without selecting it. On macOS, Open in now prefers the same editors as on Linux.
- The **Discard** and **Archive** dialogs say that files git ignores are deleted.
- A merge that leaves its Linear or Kaneo issue open because no account is connected says so.
- A pickup's **Choose** menu lists only open statuses, and a pickup set to a closed one starts nothing.
- **Merge Back** asks before it merges and says that files git ignores in the Child worktree, such as `.env`, are deleted. The approval card for an agent's merge says so too.
- Factory triage cancels or closes an untouched issue that leaves nothing to build or is out of scope, and marks a duplicate with a link to its original. Agents still can't complete an issue. A merge no longer moves a Kaneo issue into a Canceled or Duplicate column.
- **Run in a terminal** says which Workspace's Dock the sign-in terminal is in.
- Pickups and scheduled commands moved from **Scripts** to **Automations** in the repository's settings. The default Machine and **Issues at once** moved from **Environments** to **Settings → You → Automations**.
- Which Linear and Kaneo issues a repository takes is now set only under **Issues**. The app no longer edits the `[linear]` and `[kaneo]` lists in `settings.toml`, but still reads them. Removing the last entry asks first.
- **It won't come back** is now **Stop waiting**.

## Fixes in Ensemblr

- Flinging through a long conversation redraws fewer messages.
- A Codex command that Ensemblr refuses stays blocked when your shell's startup file prints something.
- A Codex Session no longer runs tool calls unchecked when the hook that checks them can't run. It fails to start and says why, and Codex 0.173 or later also blocks a call whose hook fails later.
- Moving a Workspace back to a computer it left puts the ignored files that computer had kept, such as an edited `.env`, into the Workspace again. They used to be deleted.
- A message you send right after `/goal clear` in a Claude Code Session, or with **Send Now** while it runs, waits for it to finish and starts a turn of its own. It could be steered into the Clear. If the Clear fails or times out, the message stays in the queue.
- **Restart** asks before it stops a Shell when you typed a line while a command was running, also right after that command ended.
- If the reply to a Steer is lost, the message stays in the timeline, marked as failed, and isn't sent twice. Retrying a message whose reply was lost doesn't send it twice either.
- Editing a queued message puts it back in your draft with its attachments and links, even if the connection drops while you do it. If the message was already sent, your draft doesn't change.
- Plan Mode waits for a plan tool that's still connecting and tells you when the connection fails. A first message it refuses stays in the queue, held, and **Resume** says why it can't go yet.
- An approval card names the action when an agent asks to merge or discard a child worktree, change a Kaneo issue or hand in a plan.
- GitLab's sign-in works when your Projects name no host, shows hosts without quotes, and lets `glab` ask how you want to sign in.
- Setup no longer counts a Linear you never connected. Kaneo without an account reads **Not connected**, and the setup wizard offers to connect it.
- A Setup or Archive script you set is labelled `settings.toml` instead of **Your override**, the automation log's heading lines up with its section, and **Developer mode** promises only the protocol version.
- AFK refuses more `gh api` and `glab api` calls: the ones that close a pull request through its issue, review it or comment on its lines, queue or merge it, delete or rename its branch, or read a GraphQL query from a file. It also refuses `gh issue close` and `reopen` on a pull request's address.
- On a Mac, the `ensemblr` command run through a symbolic link starts Ensemblr's daemon, and `ensemblr linear open` opens the app. Before, it could find neither.
- When Ensemblr refuses a folder, the message says it belongs to another app, such as Concierge. It no longer names Ensemblr 0.2.
- When Ensemblr refuses an MCP call from Codex, the timeline names the tool Codex reported instead of "Codex MCP tool".
- At **Approval required**, a Concierge Task can create a Workspace: Ensemblr asks you in a dialog. A question nobody answers is withdrawn after about two minutes instead of holding the Task.
- Claude Code skills that run a command while they load now load, on Claude Code 2.1.332 or later. Ensemblr checks each command, so Approval required asks you about it. It also asks about shell commands when Claude Code's own sandbox is set to auto-allow them.
- A Concierge Task still hears from the Sessions it started or steered after Ensemblr restarts, and a review it opens reports back.
- An agent waiting for a follow-up gets the turn that took that message, and two agents can no longer take the same empty tab.
- A Workspace Move cut off by a restart now finishes: it copies the files, removes the old archive and runs setup.
- In Russian, the button that discards a Child worktree says **Удалить**, like its title.
- A Kaneo column with the word triage in its name, such as **Needs triage**, now counts as triage. Starting work never moves an issue into it, factory triage can close an issue that waits there, and such an issue no longer shows among the started ones.
- A merged automation shows up in Settings without waiting for a run or a refresh. One merged outside Ensemblr shows once its Base branch is fetched, also from a terminal.
- An issue is picked up again when Ensemblr stopped after making its Workspace and before starting the agent.

## Both apps

- An update that fails its check after installing no longer blocks the next one. The app puts the backup back if it can.
- Stopping an agent that ignores the request to quit ends after two seconds, even when more commands arrive.
- On Linux, a sandboxed Pi can lock its sign-in, settings and trust files even when a lock was already there as it started.
- When Claude Code won't resume a conversation because another account or API key started it, the apps show its reason.
- On macOS, the content panel in dark mode with blur has the same fill as on Linux.
- **Settings** scrolls its list of pages to the one on screen.

## Agent versions

The tested versions are Claude Code 2.1.290 to 2.1.358, Codex 0.166 to 0.180 and Pi 1.3 to 1.12.

## Install

- **macOS 14 or later, on Apple silicon or Intel:** run `brew install --cask ensemblr-hq/tap/ensemblr` or `brew install --cask ensemblr-hq/tap/concierge`, or download the DMG for your Mac below. The apps are signed and notarized.
- **Linux, 64-bit Intel or AMD:** download `Ensemblr-<version>-x86_64.AppImage` or `EnsemblrConcierge-<version>-x86_64.AppImage` below. It needs glibc 2.39 or later and FUSE; the [Linux guide](https://github.com/ensemblr-hq/ensemblr/blob/v<version>/docs/linux-install.md) says what to do without it.
- **Nix, on Linux:** use `github:ensemblr-hq/ensemblr/release#ensemblr` or `#concierge` for releases. Leave out `/release` to follow the latest changes.

`SHA256SUMS` has a checksum for every download. Each update ZIP and AppImage also has a minisign signature beside it (`.minisig`).

The [user guides](https://github.com/ensemblr-hq/ensemblr/tree/v<version>/docs/guide) explain both apps.
