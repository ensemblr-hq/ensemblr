# Settings, shortcuts and the command palette

This page covers the Settings window, the languages Ensemblr speaks, the keyboard shortcuts, the command palette, the Open in menu, the setup checks with their Install and Sign-in fixes, and the tray.

## Open Settings

Choose **Settings…** from the app menu, or press `⌘,` on macOS and `Ctrl+,` on Linux. Settings takes the place of the Main window's content. On the left, a nav lists the panes in two groups, **You** and **Repository**. **Back** at the top of the nav, or `Esc`, returns you to where you were.

The **You** panes are about you and this computer: **General**, **Models**, **Harnesses**, **Memory**, **Variables**, **Git**, **Appearance**, **Integrations**, **Environments**, **Automations**, **Diagnostics**, **Shortcuts**, **Experimental** and **About**. The palette opens any of them as `Settings: <pane>`, and the **View** menu has a **Settings** submenu with the same list. The app menu also has **Integrations…**.

Most rows save as soon as you change them. They write to `config.json`, the file that holds your own settings. A row can show a small badge:

| Badge or note | Meaning |
| --- | --- |
| **Locked** | Your organisation manages the value. The control is off. |
| **settings.toml** | The Project's committed `.ensemblr/settings.toml` sets the value. |
| **User default** | The value comes from your defaults. |
| **.worktreeinclude** | A `.worktreeinclude` file sets the value. |
| **Environment** | An environment variable sets the root folder. |
| **Set in config.json** (a mark after the label) | The file sets this value. |

If `config.json` doesn't parse, a notice names the line and column and says which values Ensemblr uses meanwhile (the last good copy, or the built-in values). Nothing can be saved until you fix the file. The notice offers **Open config.json** and **Check again**. A value the file has but Ensemblr can't use is ignored, and the row says why and which value it uses instead. **Open config.json** is also a menu and palette command.

![The General pane with a notice that config.json doesn't parse, its line and column, and the Open config.json button](images/settings-config-error.png)

### Settings on another computer

With two or more Environments, a picker beside the pane's title chooses whose settings you edit. It covers **General**, **Models**, **Harnesses**, **Memory**, **Variables**, **Git** and **Experimental**. Rows that only the app on that computer reads are off. A Repository pane has a picker when several computers hold the repository.

![The computer picker open beside General's title, listing This Mac, studio and two computers that aren't connected](images/settings-machine-picker.png)

The icon beside the picker, or **Copy Settings to…** in the app menu, copies your settings to another computer. The **Copy settings** dialog names the target, counts what will be written and lists what stays behind. It leaves out what belongs to one computer: the appearance, dictation, the Compute queue, notifications, keeping the computer awake, automatic updates, the Harness programs and the setup wizard's state. Which automations are on, and which Machine runs them, stay as they are.

![The Copy settings dialog with the computer studio picked, 14 settings to write and the list of settings left out](images/settings-copy.png)

## General

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Composer | **Send with** | `↩`, or `⌘↩` (`Ctrl+Enter` on Linux) | `↩` |
| Composer | **A message sent while an agent works** | **Steer at the next step**, **Queue until the turn ends**, **Disable sending during the turn** | **Steer at the next step** |
| Composer | **Attach long pasted text** | On or off. Text over 5,000 characters becomes an attachment. | On |
| Composer | **Always show context use** | On or off. Shows how full the context window is, in the composer. | On |
| Timeline | **Expand tool calls** | On or off. Shows each tool call's input and output in the timeline. | Off |
| Agents | **Default permission mode** | **Workspace trusted**, **Approval required**, **Read only** | **Workspace trusted** |
| Language | **Language** | **Match system** and the eleven languages in [Languages](#languages) | **Match system** |
| Notifications | **Notify me when an agent needs me** | On or off | On |
| Notifications | **Play a sound** | On or off | On |
| Compute queue | **Use the Compute queue** | On or off | On |
| Compute queue | **Commands at once** | 1 to 16 | 1 |
| Compute queue | **Niceness** | 0, the computer's usual priority, to 19, the lowest | 10 |
| Compute queue | **Also heavy** | Command patterns, shown here and edited in `config.json` | Empty |
| Compute queue | **Never heavy** | Command patterns, shown here and edited in `config.json` | Empty |
| Power | **Keep the computer awake while agents work** | On or off | Off |
| Updates | **Automatic updates** | On or off for self-updating copies | On |
| Storage | **Root folder** | Choose with **Change** | `~/Ensemblr` |
| Startup | **Open at login** | On or off | Off |

**Send with** sets which key sends a message from the composer. When an agent is working, **A message sent while an agent works** decides what your next message does: it steers the agent at its next step, waits in a queue until the turn ends, or can't be sent until the turn ends. [Sessions](sessions.md) covers the composer.

**Default permission mode** is the lowest layer of every Workspace's Permission mode. A Project's own mode, set in its **Security** pane, wins over it, and a Workspace's own mode wins over both. [Agent modes](agent-modes.md) explains the three modes.

The **Compute queue** runs the heavy commands agents start, such as builds and test suites, one at a time so the computer stays usable. **Also heavy** and **Never heavy** add to and remove from the built-in list of heavy commands. Agents can't change these settings. [Orchestration](orchestration.md) covers the queue.

The **Root folder** is where new Projects and Workspaces are kept. **Change** opens a folder picker, then a dialog titled `Use <folder> as the root?` that says: "New Projects and Workspaces go there. Existing Workspaces stay where they are. Nothing is moved or deleted." Ensemblr refuses a folder that:

- isn't given by its full path,
- is a file,
- Ensemblr can't write to,
- already holds other items (choose an empty folder, or one Ensemblr used before), or
- is inside one of Concierge's own folders.

A root folder that came over from Ensemblr 0.2 keeps working.

If an environment variable sets the root, the row is locked and names the variable. After the root moves, a notice tells you when the new root's `repos` folder holds repositories that aren't Projects yet. Use **Open Project…** to add them.

![The dialog that asks whether to use a folder as the root, with Cancel and Use this root](images/settings-root-confirm.png)

**Keep the computer awake while agents work** asks the system not to go to sleep from idleness while any Session runs a turn. While AFK is on for a Session, Ensemblr makes the same request for that Session's running turn, even with this setting off. A system that can't grant the request may still sleep. See [Agent modes](agent-modes.md).

**Open at login** starts Ensemblr in the tray when you log in. Where your system or a Nix configuration decides this, the row says so and is off.

**Language** picks what Ensemblr draws its words in; [Languages](#languages) lists the choices.

![The Language menu open in the General pane, with Match system and the eleven languages](images/settings-general-language.png)

### Updates on this Machine

Under **General**, **Updates** shows what Ensemblr is doing and names the version when it is ready. Choose **Restart to update** there or in the Main window notice. The Ensemblr menu and command palette call it **Restart to Update**. If restarting would stop any work, Ensemblr shows how much and asks first, and asks again if that number grows. It counts running turns, setup and run scripts, programs running in the Dock, lines just typed there (including one typed while a command was still running), and unfinished compute jobs. Send is paused while the app waits for the restart request.

If Ensemblr couldn't send the restart request or couldn't confirm it, it keeps the window open and tells you what happened. If an installation fails and the same version is still ready, **Updates** shows that you can try again.

If a new version fails its check after it is installed, Ensemblr puts the previous version back where it can. It doesn't when the new version changed how data is stored, or when the backup fails its own check. Either way, the failed version no longer blocks a later update.

**Dismiss** hides the notice for that version until you quit. Settings still shows the update. If Ensemblr can't replace its copy, the notice says how to proceed and links to a download when one is available. On macOS it may ask you to move the app to Applications and reopen it.

Turning **Automatic updates** off stops checks, downloads and installs on this Machine. Copies managed by Nix say so, and developer builds explain that they cannot update themselves.

If you quit with an update ready, Ensemblr asks its daemon to save it for the daemon's next start. That includes **Stop All Agents and Quit** and closing the last window when there is no tray icon. Closing to the tray leaves the update ready. On macOS, Quit from the Dock gives the app up to half a second to finish the deferral.

![The General pane of Settings with the Composer, Timeline and Agents groups](images/settings-general.png)

![The Send with picker open](images/settings-pick-send-shortcut.png)

![The General pane scrolled to Notifications, the Compute queue, Power and Updates, with an update ready to install](images/settings-general-queue.png)

![The bottom of the General pane: the Compute queue, Power, Updates, the Root folder and Open at login](images/settings-general-storage.png)

## Models

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| New Sessions | **Model** | Any model the Harnesses offer | **Harness default** |
| New Sessions | **Thinking** | **Low**, **Medium**, **High**, **Extra high**, **Max**, as far as the model offers them | **Model's default** |
| Review | **Review model** | Any model | **Same as new Sessions** |
| Review | **Thinking** | As above | **Model's default** |
| Text generation | **Text generation model** | Any model, or **Use default** | A small model Ensemblr picks |
| Text generation | **Title instructions**, under **Advanced** | Free text, up to 500 characters | Empty |
| Visibility | **Models in the pickers** | A checklist with a filter | All shown |
| Delegation | **Agents delegate** | **On their own**, **When asked** | **On their own** |
| Delegation | **Delegate across Harnesses** | On or off | Off |
| Delegation | **Roles** | Which model plays which role | Empty |

With **Harness default**, each Harness starts on the model it prefers. The review model is the one Review Sessions open on.

![The Models pane with the New Sessions, Review and Text generation groups](images/settings-models.png)

![The Model menu open, with Harness default and models grouped by provider](images/settings-models-default-menu.png)

![The Thinking picker open for new Sessions](images/settings-pick-thinking.png)

### The text generation model

Ensemblr names each Chat tab from its first message. The **Text generation model** row picks the model that writes those names, apart from the Session's own model. Pick one from the list, where you also pick its thinking level. It starts on the model's quickest level. Once you have set a model or level, a **Use default** button beside the picker resets both to the small model Ensemblr picks. The row shows `Default:` and that model's name. When no small model runs on this computer, the row reads **First line**, and tabs keep the first line of their first message as their name.

Under **Advanced**, **Title instructions** adds your own text to the prompt for every new Chat tab's title, for example "Keep titles to a few words. Lead with the main subject." Only the first 500 characters are used. Past that, the field shows how many you typed.

![The Models pane with the Text generation model set, a Use default button, and Title instructions open under Advanced](images/settings-text-generation-model.png)

![The Text generation model picker open, with Claude Code's models and the thinking levels beside them](images/settings-text-generation-picker.png)

### Visibility and delegation

**Models in the pickers** has a tab for each Harness when two or more offer models, and groups each list by provider. Uncheck the ones you never pick, or use **Hide all** and **Show all** for a provider. At least one model stays visible. The model picker's own stars set your favorite models, which have no row here.

**Agents delegate** decides whether agents hand work to sub-agents on their own or only when you ask. AFK ignores **When asked**. **Delegate across Harnesses** lets a sub-agent run on another Harness's model when its brief names one. **Roles** tells agents which model suits which role when they choose a model for a sub-agent. The roles are **Sage**, **Coder**, **Builder**, **Grunt** and **Explorer**; each has **Add model**, and the models you add show as chips you can remove. [Orchestration](orchestration.md) covers delegation.

![The Visibility group of the Models pane, with its Claude Code tab and "son" typed in the filter](images/settings-models-visibility.png)

![The Delegation group of the Models pane, with Agents delegate, Delegate across Harnesses and Roles, two of them with model chips](images/settings-models-roles.png)

![An Add model menu open under Roles, with models grouped by provider](images/settings-models-roles-menu.png)

## Harnesses

The pane has one tab each for **Claude Code**, **Codex**, **Pi** and **Muse Code**. Every tab shows a readiness pill: **Ready**, **Checking**, **Not installed**, **Can't run**, **Version unreadable**, **Not signed in**, **No models**, **Didn't answer** or **Models unreadable**. A Harness older than the versions tested with Ensemblr shows `Works · untested version`. Codex older than 0.166.0 and Muse Code older than 1.5.5 are **Too old** and can't run a Session; their tabs offer **Update** on macOS and the command to copy on Linux.

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Program | **Executable** | The program Ensemblr runs, with **Choose** and **Reset** | Looked for on your `PATH` |
| Sub-agents (Claude Code) | **Claude Code's sub-agents** | **As Ensemblr Chat tabs**, **As Claude Code's own** | **As Ensemblr Chat tabs** |
| Contributor mode | **Muse Code** | **As set in Muse Code**, **Off** | **As set in Muse Code** |
| Read-only tools | **Claude Code**, **Pi**, **Muse Code** | Tools you trust to only read, shown here and edited in `config.json` | Empty |

**Executable** says `Looked for on your PATH.` until you pick a program with **Choose**. **Reset** goes back to the `PATH` lookup. With **As Ensemblr Chat tabs**, each sub-agent gets a tab you can follow. With **As Claude Code's own**, Claude Code runs them inside its Session. Agents may use the tools in **Read-only tools** without asking. For Claude Code, only MCP tools (written `mcp__server__tool`) and `Skill` count.

When a Harness isn't installed or signed in, its tab offers the fixes described in [Setup checks and their fixes](#setup-checks-and-their-fixes). Once it is signed in, the tab offers **Sign in again**. Claude Code's tab also shows the account. Pi has neither, and Muse Code shows no account.

**Contributor mode** is Meta's. On a Muse subscription, Meta may train its models on your prompts, code and answers, and you get more usage in return. **As set in Muse Code** follows the setting in Muse's own `/settings`. **Off** means Meta doesn't train on what Ensemblr's Sessions send, from the next time a Session starts. It changes nothing for `muse` in a terminal, and Ensemblr never turns Contributor mode on. If you opted out with `MUSE_CONTRIBUTOR_MODE=0`, in your shell profile or in a plain variable of any settings layer, that holds for each Session and for the title it writes, even when a repository's settings set the variable to `1`. A repository's settings can't turn the mode on. Secret rows and Infisical values never reach a Session.

![The Harnesses pane on the Claude Code tab, Ready, with Sign in again, the Executable row, the sub-agent choice and Read-only tools](images/settings-harnesses.png)

![The Codex tab showing Not signed in, the Sign in button and the Executable row](images/settings-harnesses-codex.png)

## Memory

**Shared memory** is on by default: agents on every Harness use one memory in place of each Harness's own. Under the switch are the memories for all repositories, and an **Unsorted** row for what has no repository page. A repository's own memories are on its **Memory** pane. [What agents remember](memory.md) covers it in full.

## Variables

The **Variables** pane lists the variables every agent, Run script and terminal gets. Type a `NAME` and a `Value`, then choose **Add**. **Remove** takes one out, after a question. Programs started afterward no longer see it. A name has only letters, digits and underscores and doesn't start with a digit. A Project's own variables win over yours.

**Show documented variables** lists the variables Ensemblr knows, such as the proxy variables and provider keys, and marks each **Not set**, **Secret: kept in the keyring** or **Set by Ensemblr**. Ensemblr sets five variables in every Workspace, and you can't set them: the Workspace's name and path, the root folder, the default branch and a port the Workspace may use. A name that looks like a secret doesn't go in `config.json`. Secrets are covered in [Integrations](integrations.md).

![The documented variables list, with provider keys kept in the keyring and the variables Ensemblr sets](images/settings-variables-documented.png)

![The Variables pane with two of your own variables, fields to add one, and Show documented variables](images/settings-variables.png)

![The question whether to remove the variable DEBUG, with Cancel and Remove](images/settings-variables-remove.png)

## Git

The pane starts with **Forges**, a card each for GitHub and GitLab with the account, where its token comes from, the CLI's version and path, and the Git protocol. A forge that isn't ready offers its fixes here. One of the two, installed and signed in, is enough. The cards show for this computer only.

![The Git pane with the GitLab card Ready, the GitHub card not installed with Install buttons, and the Branch prefix choices](images/settings-git-forges.png)

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Branches | **Branch prefix** | **Your GitHub or GitLab username** (`you/fix-login`), **Custom**, **None** (`fix-login`) | **Your GitHub or GitLab username** |
| Branches | **Custom prefix** | Text, used with **Custom** | Empty |
| Branches | **Let agents name the Workspace and branch** | On or off | On |
| Commits | **Credit Ensemblr as a co-author** | On or off. Adds a `Co-authored-by` line to agents' commits. | On |
| Push | **Set the upstream on the first push** | On or off | On |
| After merge | **Archive the Workspace** | On or off | Off |
| After merge | **Update the base branch** | On or off | On |
| Archive | **Delete the local branch** | On or off | Off |

These are your defaults for every Project. A Project can override most of them in its own **Git** pane, described under [Repository panes](#repository-panes). Archiving a Workspace, automatically or not, [deletes files git ignores](workspaces.md#archive). [Workspaces](workspaces.md) covers branches and archiving, and [Review](review.md) covers merging.

![The lower part of the Git pane with the custom prefix, Commits, Push, After merge and Archive](images/settings-git-after-merge.png)

## Appearance

| Group | Setting | Options | Default |
| --- | --- | --- | --- |
| Interface | **Theme** | **System**, **Light**, **Dark** | **System** |
| Interface | **Status colours** | **Default** (blue, red and green), **Protanopia** and **Deuteranopia** (blue and orange, for red-green), **Tritanopia** (blue and red, for blue-yellow) | **Default** |
| Interface | **Increase contrast** | **System**, **On**, **Off** | **System** |
| Interface | **Reduce motion** | **System**, **On**, **Off** | **System** |
| Code | **Code theme** | **Catppuccin**, **GitHub**, **One Dark Pro**, **Solarized** | **Catppuccin** |
| Code | **Code font** | A font family name | `JetBrainsMono Nerd Font Mono` |
| Code | **Ligatures** | On or off. Joins characters such as `->` and `!=` in code. | On |
| Timeline | **Markdown** | **Default** (headings and spacing as written), **Compact** (tighter, for long answers), **Prose** (wider, for reading) | **Default** |
| Timeline | **Load images from the web** | On or off | On |
| Terminal | **Font** | A font family name | `JetBrainsMono Nerd Font Mono` |
| Terminal | **Size** | 8 to 24 | 12 |
| Terminal | **Scrollback** | 1 to 200 MB of output each terminal keeps | 10 |

**System** follows your operating system's setting. The **View** menu's **Appearance** submenu and the palette (`Theme: Light`, `Theme: Dark`, `Theme: Match System`) change the theme too. **Status colours** changes only the status and diff colours. The shapes stay. **Increase contrast** gives stronger borders and text, and opaque chrome without blur. **Reduce motion** stops the working marks and fades.

Each **Code theme** has a dark and a light cut, and the theme mode picks the cut: Catppuccin has Mocha and Latte, GitHub has Dark and Light, One Dark Pro pairs with One Light, and Solarized has Dark and Light. Two code previews, light and dark, sit under the picker. Under **Status colours**, a row labelled **Now** previews **Needs you**, **Failed**, **Finished** and a diff count.

If a font family isn't installed, the field says so and the bundled JetBrains Mono shows instead.

![The Appearance pane with the Interface group and the code theme's light and dark previews](images/settings-appearance.png)

![The Code theme picker open, with its four themes](images/settings-pick-code-theme.png)

With **Load images from the web** on, the pictures an answer links to over `https` show in the timeline. Off, each picture waits for you to choose **Load image**.

![The Appearance pane scrolled to the code font, Ligatures, the Markdown choices and Load images from the web](images/settings-appearance-timeline.png)

![The Terminal group of the Appearance pane with Font, Size and Scrollback](images/settings-appearance-terminal.png)

## Integrations

The pane's first section is **Dictation**. **Secret storage**, **Infisical**, **Linear** and **Kaneo** follow, and [Integrations](integrations.md) covers them.

**Dictation** is on by default and puts a microphone in the composer. Speech turns into text on this computer, and the audio never leaves it. Dictation needs a speech model, and you choose which one in the **Speech model** row:

- **Cohere Transcribe 2 Nano**, the default: a 503 MB download. It understands Arabic, Chinese, Dutch, English, French, German, Greek, Italian, Japanese, Korean, Polish, Portuguese, Spanish and Vietnamese.
- **Whisper base**: a 78 MB download, English only.

Each model has a row that shows where it stands and offers **Download**, **Resume**, **Cancel**, **Remove** and **Try again**. After the download, dictation works offline.

Dictation records through PipeWire on Linux and Core Audio on macOS. On x86-64 computers it needs a processor with AVX2 (every Intel Core and AMD Ryzen processor from 2015 on has it). Without it the row says **Dictation needs a processor with AVX2, which this one doesn't have.** When it fails, the row names the cause, for example a missing microphone, an unreachable audio server, a damaged download or a full disk.

![The Integrations pane with Dictation on and both speech models downloaded](images/settings-dictation.png)

## Environments

The **Environments** pane lists your Machines and the Fleet. [Environments](environments.md) covers it.

![The Environments pane listing Machines](images/environments-list.png)

## Automations

**Default Machine** picks the Machine of your Fleet that runs the automations of every repository without a Machine of its own. **Repositories** lists each repository's state. **Issues at once** sets, for each Machine, how many issues of one repository it works on. [Automations](automations.md#which-machine-runs-them) covers both.

## Diagnostics

Diagnostics shows whether everything Ensemblr needs is in place. It opens with **Forges**, the GitHub and GitLab checks, which have their own **Check again**. The **Setup** section lists the other checks, and says either `Ensemblr is ready: at least one Harness runs.` or `No Harness runs yet. Each check below says how to fix it.` Later sections cover the rest:

- **Daemon** shows the daemon's **Version**, the **Settings file**'s place and the **Root folder**. With **Developer mode** on, it also shows the **Protocol**.
- **Copy diagnostics bundle** copies a bundle for a bug report and saves it, with a **Show in folder** button. Ensemblr redacts the secrets it knows, your home folder, your user name and your forge logins, but it can miss some: the bundle holds recent log lines, and a Secret under four bytes, a very short user name or a name inside a longer word stays. Read the bundle before you share it. Its menu name is **Copy Diagnostics Bundle**.
- **Compact store** asks **Compact the store?** and then **Compact now**. Ensemblr pauses its history for a moment while it compacts, then says how many MB it reclaimed.
- **Setup wizard** shows when the wizard finished, or **Not finished yet**, and **Re-run wizard** starts it again. It changes nothing you set. The menu and palette name is **Setup Wizard…**. The [Ensemblr guide](README.md) describes the wizard.

**Check Setup Again** in the menus runs every check again.

![The bottom of the Diagnostics pane with the Daemon group, the Setup wizard row and a notice that the diagnostics bundle was copied](images/settings-diagnostics-daemon.png)

![The Compact the store? dialog with Cancel and Compact now](images/settings-diagnostics-compact.png)

![The Diagnostics pane with the Forges checks and the Setup checks, GitHub sign-in needing fixing](images/settings-diagnostics.png)

## Shortcuts

The **Shortcuts** pane is the keyboard reference. [Keyboard shortcuts](#keyboard-shortcuts) lists every key. The pane's line says `Shortcuts can't be changed yet.`

![The Shortcuts pane with a filter field and the Global shortcuts](images/settings-shortcuts-pane.png)

## Experimental

| Setting | Options | Default |
| --- | --- | --- |
| **Start Run scripts after setup** | On or off. The default Run script starts once a Workspace's setup finishes, if none is running. | Off |
| **Developer mode** | On or off. Diagnostics also shows the protocol version. | Off |

[Terminals](terminals.md) covers Run scripts.

![The Experimental pane with Start Run scripts after setup and Developer mode](images/settings-experimental.png)

## About

About shows the version, the **Build** (**Debug** or **Release**, or the commit and date when the build carries them), how Ensemblr was **Installed** (such as **Mac app**, **AppImage**, **Nix** or **Built from source**), the **Creator**, the **App id**, the **Background service**'s version, the **License**, the **Rust crates**' licenses, the **Trade mark** notice and the **Open source software** credits. **Copy version info** copies a report for bug reports. The report is always in English.

![The About pane with the version, build, creator, license, trade mark, open source credits and Copy version info](images/settings-about.png)

## Repository panes

Below the **You** group, the **Repository** group holds ten panes about one Project: **Variables**, **Secrets**, **Issues**, **Memory**, **Automations**, **Git**, **Scripts**, **Settings file**, **Actions** and **Security**. The list at the top of the group picks the Project. Until you pick one, the panes show the selected Workspace's Project, or the first by name. They are off only when there are no Projects. The picker's choice stays as you move between panes. From a Workspace, the **Workspace** menu's **Repository** submenu and the **Repository Settings…** command open these panes directly.

Except for **Issues** and **Automations**, each pane reads three layers: the Project's `.ensemblr/settings.toml`, your own settings for this Project, and your `config.json`. The rows in **Git**, and **Setup** and **Archive** in **Scripts**, can show `In effect:` with the value and where it comes from: `settings.toml`, `your override`, `a config.json rule`, `config.json` or `default`. When two or more layers set the key, **Set in … places** lists them. Where you can override a value, a field labeled **Your override** holds yours, and the first choice of a switch, **Default (on)** or **Default (off)**, defers to the lower layers. If the file doesn't parse, its values are ignored and nothing writes to it until you fix it. [Terminals](terminals.md) has the full `.ensemblr/settings.toml` reference.

Ensemblr never writes a Project's own checkout. Changes to `settings.toml` go onto a Workspace's branch and reach the Project when that branch merges.

![The repository picker open above the Repository panes](images/settings-repo-picker.png)

| Pane | What you edit |
| --- | --- |
| **Variables** | **In effect** lists the variables this Project's agents, Run scripts and terminals get, and where each comes from. **Yours** holds your own, one `NAME=value` a line, for this Project on this computer. `settings.toml` wins over them name by name, and they win over `config.json`. |
| **Secrets** | The Infisical link and the Secret rows that this Project's terminals, scripts and Compute queue jobs get. An agent can start those, but its own shell doesn't get the values, and an agent Session gets none of them. [Integrations](integrations.md) covers it. |
| **Issues** | Which Linear teams and projects and which Kaneo projects belong to this repository. **Add** opens a search, **Remove** takes one out, and **Use settings.toml** goes back to the team's list. **Share** appears when only this clone uses the list. [Integrations](integrations.md#which-issues-belong-to-which-repository) covers it. |
| **Automations** | Where this repository's automations run, its Issue pickups and scheduled commands, and what stands in the way of each. **Add** makes a new one or sets up the factory. [Automations](automations.md) covers it. |
| **Git** | **Forge** (**Automatic**, **GitHub**, **GitLab** or **None**), **Branch from**, **Branch prefix**, **Remote**, **Delete the branch on archive**, **Archive after merge**, **Update the base after merge**, **Set the upstream on push**, **Upstream issues** and **Files to copy** (ignored files a new Workspace gets from the checkout, separated by commas). **Branch from** can follow the Project's default branch. |
| **Scripts** | **Writes to** picks the Workspace whose `settings.toml` takes your changes. **Lifecycle** has the **Setup** and **Archive** commands. **Run scripts in** picks **Several Workspaces at once** or **One Workspace at a time**. **Run after setup** starts the default Run script when setup finishes. **Run scripts** lists the commands the Dock's Run tab starts, each with an icon, and **Default script** picks the first one. **Add a Run script** takes a name and a command. If there's no Workspace to write to, **Create a Workspace for scripts** makes one. |
| **Settings file** | Handles edits made directly in the Project's checkout. When the checkout's `.ensemblr/settings.toml` has edits that are on no branch, pick a Workspace in **Publish to**, choose **Preview merge** to see the lines that change, then **Publish to** that Workspace. A merge with conflicts changes neither file, so you edit the Workspace's file by hand. **Restore the checkout's copy** has a **Restore** button that asks first, puts the file back to its last commit and keeps a copy of the edited one. Publish the edits before you restore if you want them on a branch. It is refused while the file is staged or has conflicts. |
| **Actions** | **Action prompts** steer **Code review**, **Create pull or merge request**, **Fix errors**, **Resolve conflicts**, **Branch names** and **Every new chat**. **Your text** steers an action for you only and replaces the shared text. **Shared in settings.toml** shows the team's text. |
| **Security** | The Project's **Permission mode**: **Follow config.json**, **Workspace trusted**, **Approval required** or **Read only**. A Workspace's own mode wins over it. |

![The Variables pane of a repository with the variables in effect and your own](images/settings-repo-variables.png)

![The Secrets pane with the secrets link and Secret rows](images/settings-repo-secrets.png)

![The Issues pane with Linear and Kaneo projects for the repository](images/settings-repo-issues.png)

![The repository Git pane with In effect values and Your override fields](images/settings-repo-git.png)

![A repository switch open, with Default, On and Off](images/settings-pick-repo-switch.png)

![The Scripts pane with Writes to and the Setup and Archive commands](images/settings-repo-scripts.png)

![The Writes to picker open, listing Workspaces and their branches](images/settings-pick-writes-to.png)

![The Run scripts in picker open](images/settings-pick-run-mode.png)

![The Default script picker open](images/settings-pick-default-script.png)

![The Settings file pane previewing a merge of the checkout's edits](images/settings-repo-file.png)

![The Actions pane with action prompts and your own text](images/settings-repo-actions.png)

![The Security pane with the four Permission mode choices](images/settings-repo-security.png)

**Delete Repository…** is in the Project header's menu in the sidebar, not in Settings.

## Languages

Ensemblr's UI ships in eleven languages. In **General**, **Language**, choose **Match system** or one of these, each shown under its own name:

| Language | Name in the picker | Value in `config.json` |
| --- | --- | --- |
| English | English | `en` |
| German | Deutsch | `de` |
| Spanish | Español | `es` |
| French | Français | `fr` |
| Italian | Italiano | `it` |
| Russian | Русский | `ru` |
| Greek | Ελληνικά | `el` |
| Japanese | 日本語 | `ja` |
| Korean | 한국어 | `ko` |
| Chinese, simplified | 简体中文 | `zh-Hans` |
| Chinese, traditional | 繁體中文 | `zh-Hant` |

**Match system**, the default, uses your system's first preferred language when Ensemblr ships in it, and English otherwise. A change applies at once in every window, the menu bar and the tray. The language affects only what Ensemblr draws. Agents answer in the language you write in, and prompts Ensemblr writes for agents, the CLI, git, GitHub, Linear and logs stay in English.

## Keyboard shortcuts

Open the reference with **Keyboard Shortcuts** in the **Help** menu, `⌘/` on macOS or `Ctrl+/` on Linux, or from the **Shortcuts** pane. It has a filter that matches what a shortcut does, its keys or its scope. Shortcuts can't be changed yet.

![The Keyboard shortcuts dialog with a filter and the Global shortcuts](images/settings-shortcuts.png)

On macOS, `⌘` is Command, `⌥` is Option, `⌃` is Control and `⇧` is Shift. On Linux, `Ctrl` takes `⌘`'s place and `Alt` takes `⌥`'s. Where a chord differs between the platforms, the table gives both. Where a platform has no such shortcut, the column says `none`.

### Global

These work anywhere in the Main window, except while a terminal has focus. Then the terminal's program gets many of them: on Linux, chords such as `Ctrl+K`, `Ctrl+T` and `Ctrl+W`, and on macOS `⌃O`. **Toggle Dock**, the terminal tab keys, **Next Region**, **Previous Region**, terminal Copy and Paste, `Ctrl+Shift` with a letter and, on macOS, every `⌘` chord still reach Ensemblr.

| Action | macOS | Linux |
| --- | --- | --- |
| Settings… | `⌘,` | `Ctrl+,` |
| Command Palette… | `⌘K` | `Ctrl+K` |
| Keyboard Shortcuts | `⌘/` | `Ctrl+/` |
| New Workspace | `⌘N` | `Ctrl+N` |
| Create Workspace from… | `⇧⌘N` | `Ctrl+Shift+N` |
| New Workspace from Issue… | `⌥⌘N` | `Ctrl+Alt+N` |
| Open in Editor | `⌘O` | `Ctrl+O` |
| Go to File… | `⌘P` | `Ctrl+P` |
| Toggle Sidebar | `⌘B` | `Ctrl+B` |
| Toggle Right Panel | `⌥⌘B` | `Ctrl+Alt+B` |
| Toggle Dock | `⌥⌘J` | `Ctrl+Alt+J` |
| Next Workspace | `⌥⌘↓` | `Ctrl+Alt+Down` |
| Previous Workspace | `⌥⌘↑` | `Ctrl+Alt+Up` |
| Jump to Needs You | `⌘J` | `Ctrl+J` |
| Next Region | `F6` | `F6` |
| Previous Region | `⇧F6` | `Shift+F6` |
| Go to Issues | `⇧⌘L` | `Ctrl+Shift+L` |
| All Files | `⇧⌘E` | `Ctrl+Shift+E` |
| Changes | `⇧⌘G` | `Ctrl+Shift+G` |
| Uncommitted Changes | `⌥⌘U` | `Ctrl+Alt+U` |
| Keep Preview Tab Open | `⇧⌘O` | `Ctrl+Shift+O` |
| New Chat Tab | `⌘T` | `Ctrl+T` |
| Close Tab | `⌘W` | `Ctrl+W` |
| Reopen Closed Tab | `⇧⌘T` | `Ctrl+Shift+T` |
| Next Tab | `⌘}` | `Ctrl+}` |
| Previous Tab | `⌘{` | `Ctrl+{` |
| Go to Tab 1 to 8 | `⌘1` to `⌘8` | `Ctrl+1` to `Ctrl+8` |
| Go to Last Tab | `⌘9` | `Ctrl+9` |
| Stop | `⌘.` | `Ctrl+.` |
| Focus Composer | `⌘L` | `Ctrl+L` |
| Collapse or Expand Tool Calls | `⌃O` | `Alt+O` |
| Previous Prompt | `⌃⌘↑` | `Ctrl+Shift+Up` |
| Next Prompt | `⌃⌘↓` | `Ctrl+Shift+Down` |
| New Terminal | ``⌃⇧` `` | ``Ctrl+Shift+` `` |
| Run or Stop Default Script | `⌘R` | `Ctrl+Shift+R` |
| Close Window | `⇧⌘W` | `Ctrl+Shift+W` |
| Quit Ensemblr | `⌘Q` | `Ctrl+Q` |
| Hide Ensemblr | `⌘H` | none |
| Hide Others | `⌥⌘H` | none |
| Minimize | `⌘M` | none |
| Close (the nearest layer: a drag, a menu, a dialog or a field) | `Esc` | `Esc` |

### Composer

These work while the composer has focus.

| Action | macOS | Linux |
| --- | --- | --- |
| Send (see **Send with** in General) | `↩` or `⌘↩` | `Enter` or `Ctrl+Enter` |
| Send Now | `⇧⌘↩` | `Ctrl+Shift+Enter` |
| Queue Follow-up | `⌥↩` | `Alt+Enter` |
| Choose Model | `⌥P` | `Alt+P` |
| Next Thinking Level | `⌥T` | `Alt+T` |
| Plan Mode | `⌥⇧P` | `Alt+Shift+P` |
| AFK | `⌥⇧A` | `Alt+Shift+A` |
| Post Comment (a review comment's composer) | `⌘↩` | `Ctrl+Enter` |

In the model picker, `⌘1` to `⌘9` on macOS and `Ctrl+1` to `Ctrl+9` on Linux pick the numbered row.

### Workspace

| Action | macOS | Linux |
| --- | --- | --- |
| Move Workspace Up or Down (sidebar list) | `⌥↑` or `⌥↓` | `Alt+Up` or `Alt+Down` |
| Jump to Latest (timeline) | `End` | `End` |
| Next Terminal (Dock) | `⌃PgDn` | `Ctrl+PgDn` |
| Previous Terminal (Dock) | `⌃PgUp` | `Ctrl+PgUp` |
| Copy (focused terminal) | `⌘C` | `Ctrl+Shift+C` |
| Paste (focused terminal) | `⌘V` | `Ctrl+Shift+V` |
| Next Change (code view) | `F7` | `F7` |
| Previous Change | `⇧F7` | `Shift+F7` |
| Next Changed File | `⌥F7` | `Alt+F7` |
| Previous Changed File | `⌥⇧F7` | `Alt+Shift+F7` |
| Add Comment (code view) | `↩` | `Enter` |
| Find Issues (Issues view) | `⌘F` | `Ctrl+F` |
| Close Settings | `Esc` | `Esc` |

### Board

These work on the [Board](workspaces.md#the-board).

| Action | macOS | Linux |
| --- | --- | --- |
| Open | `↩` | `Enter` |
| Select Left, Right, Up or Down | arrow keys | arrow keys |
| Move Card Left, Right, Up or Down | `⌥` with an arrow key | `Alt` with an arrow key |
| Card Menu | `⇧F10` | `Shift+F10` |

### Menus, dialogs, suggestions and pickers

| Where | Keys |
| --- | --- |
| Menus | `↑` and `↓` move through the items, `→` opens a submenu, `↩` picks, `Esc` closes. |
| Dialogs | `↩` confirms, `Esc` cancels, `Tab` goes to the next field. |
| The composer's `@`, `/` and `#` suggestions | `↑` and `↓` move through them, `Tab` or `↩` takes the suggestion, `Shift+Tab` steps back, `Esc` closes. |
| Pickers (the palette, the model picker, the Open in menu) | `↑` and `↓` move through the list, `↩` opens what is selected, `Esc` closes. In the Open in menu, `1` to `9` pick a target by its number. In the model picker, `Esc` closes an open footer list first, then clears the search, then closes the picker. |

`Tab` and `Shift+Tab` also move the keyboard between controls.

## The command palette

Open the palette with **Command Palette…**, `⌘K` on macOS or `Ctrl+K` on Linux. Type to search. It matches names loosely, so a few letters from the start of each word is enough. The field says `Search commands, Workspaces, chats and files`, and the footer hints are `move`, `open` and `close`.

![The command palette with a typed query, matching commands and Workspaces, and the key hints](images/settings-command-palette.png)

With an empty field, the palette shows **Recent**, your last five picks, **Recently opened**, the last five Workspaces you opened, and every command from A to Z.

![The empty command palette with Recent, Recently opened and Commands](images/settings-palette-recent.png)

Once you type, it groups matches under these headings, each showing its best five, or eight for **Files**. Workspaces, Projects, chats and files that exist only on another computer don't match.

| Group | What it holds |
| --- | --- |
| **Commands** | Every command in the menus, plus `Settings: <pane>`, `Theme: <theme>` and `Move to <column>` for the selected Workspace. |
| **Workspaces** | Workspaces, by name or branch. |
| **Projects** | Projects. A pick unfolds the Project in the sidebar and opens its newest live Workspace. |
| **Chats** | Sessions, by their tab's name. A pick opens the tab in its Workspace. The row names the Workspace. |
| **Files** | The selected Workspace's files, not its folders. A pick opens the file in a tab of its Workspace. |

The groups sort by their best match. If nothing matches while the Workspace's files are still being listed, the palette says `Still listing this Workspace's files.`, and otherwise `Nothing matches.` A command that can't run right now shows its reason in its row, and choosing it explains why in a message. Commands for a Session's background activity are hidden when they can't run. The macOS-only commands (**Hide Ensemblr**, **Hide Others** and **Show All**) don't appear on Linux.

![The command palette listing files that match mainrs](images/settings-palette-files.png)

## Open in

**Open in** opens the selected Workspace's folder in an app on this computer: an editor, a terminal or a file manager. It sits in the title band while a Workspace shows, as a button split in two. The main part shows the primary app's icon and opens the Workspace in it. `⌘O` or `Ctrl+O` does the same. The chevron opens a menu of every app Ensemblr found.

The menu groups the apps by kind (editors first, then terminals, then file managers), with a line between kinds. The first nine have a number key. Among editors, the preferred ones come first and the others follow from A to Z. On macOS the order is Visual Studio Code, Zed, Cursor and Sublime Text; on Linux it is Visual Studio Code, Zed, Cursor, GNOME Text Editor, Kate, Sublime Text and gedit. The first time, the primary is the first app in the list. After that, the primary is the app you used last. The menu ends with **Copy Path**, which copies the Workspace's folder, and **Look for Apps Again**, which scans again. If Ensemblr finds no app, the menu says `No editor, terminal or file manager found`. **Open in…** in a Workspace's menu, from any sidebar row or Board card, and in the command palette opens the same menu without selecting the Workspace.

![The Open in menu listing editors, terminals and file managers with number keys, ending with Copy Path and Look for Apps Again](images/settings-open-in.png)

- On macOS, Ensemblr looks for a fixed list of apps: Visual Studio Code, Visual Studio Code Insiders, Cursor, Zed, Sublime Text, BBEdit, Nova, TextMate and Xcode; the terminals Terminal, iTerm2, Warp, Ghostty, Alacritty, WezTerm and kitty; and Finder. That list is complete: Ensemblr shows only these apps, and only those that are installed.
- On Linux, Ensemblr lists the apps your desktop knows from its `.desktop` files, sorted into editors, terminals and file managers. A terminal app opens through your primary app if that is a terminal, and otherwise through the first terminal found.

If an app doesn't start, a message says so, and says its exit status when it has one. If the app has gone, choose **Look for Apps Again** and pick another.

Rows in **Changes** and **All files** have an **Open in** submenu for that one file. On another computer, only editors that open over SSH are offered; see [Environments](environments.md).

## Setup checks and their fixes

Setup checks look at what Ensemblr needs. They show in **Diagnostics**, in the setup wizard and in a setup popover in the footer. Each check is in one of four states: **Not checked**, **Checking**, **Ready** or **Needs fixing**. A check that is ready but has something to look at shows a short word, such as **Low on space** or `Works · untested version`. `Works · untested version` means the Harness is older than the versions tested with Ensemblr. A Harness newer than those versions is **Ready**. In **Diagnostics**, the setup wizard and **Settings > Harnesses**, it has a small **!** beside it. It should work normally, but Ensemblr may not fully support some new features. Point at the **!** to read this in the app.

| Check | What it looks at |
| --- | --- |
| **config.json** | Whether the file parses. |
| **Ensemblr's store** | Whether the store opens, and whether the disk is **Low on space** (under 1 GiB free). |
| **Root folder** | Whether Ensemblr can keep its clones and Workspaces there, and whether another copy of Ensemblr may use it (**Folder in use**). |
| **Login shell** | Whether your login shell's `PATH` reaches every agent. Otherwise agents get Ensemblr's own (**Default PATH**). |
| **Keyring** (Linux) | Whether secrets are kept in the system keyring (**Not answering** or **Kept in a file** are the other results). |
| **Git** | Whether git is installed and new enough for worktrees. |
| **GitHub CLI** and **GitHub sign-in** | Whether `gh` is installed and signed in to github.com. Pull requests need it. |
| **GitLab CLI** and **GitLab sign-in** | Whether `glab` 1.122 or later is installed and signed in. Merge requests need it. |
| **Linear** | Whether a Linear account is connected (**Not connected** if none), or needs signing in again. |
| **Kaneo** | Whether a Kaneo account is connected (**Not connected** if none), or needs signing in again, and whether it reaches the projects your repositories link to. |
| One check per Harness | Claude Code, Codex, Pi and Muse Code: installed, version readable, signed in, offering a model. |

A check that fails says why and offers one or more fixes as buttons. When you've fixed something outside the app, use the **Check again** icon on the check's line, or **Check all again** for the **Setup** checks.

Ensemblr is ready once one Harness runs. Gaps elsewhere only limit what you can do: without a forge, pull and merge requests don't work, and Linear and Kaneo are needed only to link their issues: GitHub and GitLab issues come through the forge.

![Diagnostics with Install and Use GitHub's release buttons for the GitHub CLI, Codex needing sign-in, an install command for Pi and Install buttons for Muse Code](images/settings-setup-checks-fixes.png)

The health mark at the foot of the sidebar opens a popover with the daemon, each Harness, up to four setup checks that want a look and **Open Diagnostics**. A Linear or Kaneo account you never connected isn't one of them; an account that has to be connected again is.

![The setup popover above the sidebar's health mark, with Open Diagnostics](images/settings-setup-popover.png)

### The kinds of fix

| Button | What it does |
| --- | --- |
| **Install** | Ensemblr runs the program's own installer. macOS only (below). |
| **Sign in** | Ensemblr starts the program's own sign-in and waits for it to end. macOS and Linux. |
| **Run in a terminal** | Starts `glab`'s sign-in for one GitLab host in a Dock terminal of the selected Workspace, which must be on this computer. Without one, you get the command to copy. |
| Copy icon | Copies the command in its box, which you run in your own terminal before checking again. |
| **Open instructions** | Opens the vendor's install page. |
| **Open** `<pane>`, **Open config.json** | Opens the Settings pane or the file that holds the problem. |
| **Choose program** | Picks the Harness program by hand, for a program installed somewhere unusual. |
| **Choose another folder** | Opens the **General** pane, where you change the root folder. |

**Install** works on macOS for git, `gh`, `glab`, Claude Code, Codex and Muse Code. The line under the button says what runs and where it comes from:

- git: opens Apple's installer for the Command Line Tools. Finish it in the window that opens.
- `gh`: runs Homebrew's `gh` formula when Homebrew is found, and otherwise downloads `gh` from GitHub's releases, checks its signature and unpacks it to `~/.local/bin/gh`.
- Claude Code: runs Anthropic's installer from claude.ai, or Homebrew's `claude-code` cask.
- `glab`: runs Homebrew's formula, and needs Homebrew.
- Codex: runs OpenAI's installer from chatgpt.com, or Homebrew's `codex` cask.
- Muse Code: runs Meta's installer from dev.meta.ai, or Homebrew's `muse-code` cask. On Linux, copy `curl -fsSL https://dev.meta.ai/install.sh | bash`.

Install never asks for an administrator password. When Homebrew is found, Ensemblr offers two ways side by side for `gh`, Claude Code, Codex and Muse Code. For `gh`, **Install** runs Homebrew's formula and **Use GitHub's release** downloads it from GitHub. For Claude Code, Codex and Muse Code, **Install** runs the vendor's installer and **Use Homebrew** runs the cask. When a Codex or Muse Code that is too old was installed through Homebrew, **Update** runs the cask, and **Use OpenAI's installer** or **Use Meta's installer** offers the other way. If your Codex came from npm and is still too old after **Update**, run `npm install -g @openai/codex@latest` in a terminal. While an install runs, **Details** shows its output (**Sign-in output** for a sign-in, except Muse Code's, which prints none), and **Stop** ends it. **Dismiss** clears a finished one. If it fails, you see the last lines it printed, **Try again** and the command to run yourself. Pi has no Install button: its row offers the command to copy and its page.

On Linux there is no Install button. Each missing program offers its command to copy or its page, and **Choose program** for a Harness. git's fix on Linux is its download page.

**Sign in** works for Claude Code, Codex, Muse Code and `gh`:

- Claude Code and Codex open their own sign-in in your browser. Claude Code also offers **Use a Console account**, which uses an Anthropic Console account instead of a subscription.
- `gh` signs in to github.com in your browser. Ensemblr shows the one-time code to enter on the page, with **Open page** and a **Copy** button, until `gh` is signed in. It then sets up git's credentials, and sets git's `user.name` and `user.email` when both are unset and your git config includes no other file.
- Muse Code shows a code and a page. Open the page, enter the code and approve it. A Muse account that uses an API key instead of a subscription signs in with `muse auth set` in a terminal.
- Pi has no Sign-in button. Its providers are set up inside Pi, and the row opens Pi's documentation.

A sign-in gives up after 15 minutes. Once Claude Code, Codex or Muse Code is signed in, its **Harnesses** tab offers **Sign in again**, and Claude Code's also shows the account. The program keeps the credentials. Ensemblr never sees them, and the account's email stays out of the diagnostics bundle.

## The tray

Ensemblr keeps an icon in the system tray on Linux and in the menu bar on macOS. The icon turns blue while at least one Workspace needs you, and its tooltip says `A Workspace needs you` or `<n> Workspaces need you`. On Linux, the tray uses the StatusNotifierItem protocol, so the desktop must show such tray icons.

The tray menu has:

- **Open Ensemblr**, which shows the Main window, followed by every live Workspace where an agent runs or waits, up to twelve, with the waiting ones first. A pick opens that Workspace.
- **Quit Ensemblr** and **Stop All Agents and Quit…**.

When you close the last window, Ensemblr keeps running. The first time, a notice, `Ensemblr is still running`, says it stays in the tray, and how many agents keep working. Open it again from the tray. If there is no tray, closing the last window quits the app. **Quit Ensemblr** quits the app while the daemon keeps agents working, and a notice says how many. **Stop All Agents and Quit…** asks `Stop <n> Sessions and quit?`, or `Stop the daemon and quit?` when no Session runs, and warns that every agent on this Machine stops mid-turn, and so does its daemon. Agents on other Machines keep running. Choose **Stop and quit** to confirm.

Desktop notifications tell you when a Session finishes, needs you or fails, when a plan is ready for review, when a Harness stops responding during a turn, and when a script waits for a password. [Automations](automations.md#when-ensemblr-tells-you) send their own when one needs you, under **Notify me when an agent needs me**. Session notices show only while the Main window isn't the one you're in or the Session's tab isn't on screen, and **Notify me when an agent needs me** and **Play a sound** in General control them. The password notice ignores both settings, has no sound, and shows whenever the Main window isn't in front.

| | macOS | Linux |
| --- | --- | --- |
| Where the icon is | The menu bar | The system tray |
| Notifications | The system notification center. Activating an agent's notice opens its Workspace and tab; a notice tied to no Workspace reopens the app. On the lock screen, an agent's notice says only `An agent has an update.` and names no Workspace or Session. | `org.freedesktop.Notifications`. A click opens the Workspace and tab. |
| Open at login | The app's login item | An autostart entry that starts the app hidden |
| App menu | **Hide Ensemblr** and **Hide Others** exist | They don't exist |

## See also

- [Terminals](terminals.md): the full `.ensemblr/settings.toml` reference, setup and Run scripts.
- [Integrations](integrations.md): GitHub, Linear, secrets and the Ensemblr Bridge.
- [Agent modes](agent-modes.md): Permission modes, Plan Mode and AFK.
- [Sessions](sessions.md): the composer, models and thinking levels.
- [Workspaces](workspaces.md): branches, archiving and the Board.
- [Environments](environments.md): Machines and the Fleet.
- [The `ensemblr` CLI](cli.md)
