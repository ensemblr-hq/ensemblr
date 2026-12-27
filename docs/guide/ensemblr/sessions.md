# Sessions

A Session is a saved conversation between you and one agent in a Workspace. This page covers how you start Sessions and move between them, how you pick a Harness, model and thinking level, how the composer and the timeline work, and what to do when a turn fails or the Harness stops answering.

Plan Mode, AFK and Permission modes are in [Agent modes](agent-modes.md). Sessions that start other Sessions are in [Orchestration](orchestration.md).

## Sessions and chat tabs

Each Session shows in a chat tab, in the strip across the top of the centre region. A Workspace can have any number of them. A tab stays after you close it: Ensemblr keeps the Session, and you can reopen it (see [Close and reopen tabs](#close-and-reopen-tabs)).

![The chat tab strip with several Sessions, one of them open](images/sessions-tabs.png)

To start a Session:

1. Press `⌘T` on macOS or `Ctrl+T` on Linux, or click the **New Chat tab** button at the end of the strip. The tab opens as a draft named **New chat**.
2. Pick a model if you want something other than the default (see [Harnesses, models and thinking levels](#harnesses-models-and-thinking-levels)).
3. Type a message and send it.

The draft becomes a Session when you send its first message. Ensemblr then names the tab from that message, using the text generation model (see [Tab names and summaries](#tab-names-and-summaries)). An empty tab says **New chat with** the Harness's name and **Works on branch** followed by the Workspace's branch. If no Harness is ready, it says **No agent is ready: install one and sign in.** Settings has the Setup checks that fix that; see [Settings](settings.md).

A Session is pinned to one Harness for its whole life. Once a Session has sent a message, the model picker lists the other Harnesses' models as held, with **Start a new chat to use** the model as the reason.

### What a tab shows

A tab shows the Session's icon and name. Marks on it tell you what the Session is doing:

- A dot after the name means the Session has entries you have not read.
- Working, waiting and failed states show as marks on the icon. A failed turn also changes the tab's tooltip (for example **Failed: rate limited**).
- Plan Mode and AFK tint the icon.
- A fork glyph after the name means the Session runs in a Child worktree.
- Goals and background work add their own marks (see [Harness activity](#harness-activity)).

Hover a tab for its tooltip: the Harness, the model, the thinking level, and the share of the context window in use (for example **42% context**).

Ensemblr sends a desktop notification when a Session needs you. The wording is **Finished in** the Workspace, **Has a question for you in** the Workspace, **Needs your approval in** the Workspace, or a short phrase for a failed turn. **Notify me when an agent needs me** and **Play a sound** in Settings turn these on and off.

### Rename, reorder and group tabs

- Double-click a tab, or choose **Rename…** from its menu, to type a name. The tab's field says **Tab name**.
- Drag a tab to move it. A line shows where it will land.
- When the strip is full, the tabs that do not fit collect under a **N more** button. The open tab always stays visible.

When an Orchestrator starts sub-agents, the strip shows them as a tab group: the Orchestrator's tab, then each sub-agent's tab, with a divider before the next group. A sub-agent's tab shows only its icon until you open it. Dragging a root tab moves its whole group; dragging a sub-agent moves it among its siblings. A working sub-agent's tab cannot be closed. Its menu says **Working** beside the close row instead. See [Orchestration](orchestration.md) for how delegation works and for the Agents panel.

### Close and reopen tabs

Close a tab with `⌘W` (macOS) or `Ctrl+W` (Linux), or with its close button. When closing would lose something, Ensemblr asks **Close this tab?** first and lists what goes: **The agent is still working. Closing stops its Session.**, the queued messages, and **The message you were writing goes with it.** A preview tab closes without asking.

The **Closed tabs** button appears at the right end of the strip once a tab has closed. Its list shows each closed tab, newest first, with when it closed. Click a row to reopen that Session as the last tab. `⇧⌘T` (macOS) or `Ctrl+Shift+T` (Linux) reopens the newest.

### Preview tabs

Some clicks open a file in a tab beside your Sessions. A tool call's file, a picture the agent read, or a path in an answer opens as a preview tab. A preview tab's tooltip says **Preview: the next file opened takes its place. Double-click to keep it.** The right-click menu on a tool line or picture offers **Open in Tab**, **Open Diff in Tab**, **Open in Image Viewer** and **Show in Folder**.

### Tab shortcuts

| Action | macOS | Linux |
| --- | --- | --- |
| New Chat Tab | `⌘T` | `Ctrl+T` |
| Close Tab | `⌘W` | `Ctrl+W` |
| Reopen Closed Tab | `⇧⌘T` | `Ctrl+Shift+T` |
| Next Tab | `⌘}` | `Ctrl+}` |
| Previous Tab | `⌘{` | `Ctrl+{` |
| Go to Tab 1 to 8 | `⌘1` to `⌘8` | `Ctrl+1` to `Ctrl+8` |
| Go to Last Tab | `⌘9` | `Ctrl+9` |
| Focus Composer | `⌘L` | `Ctrl+L` |

These commands are also in the File, View and Window menus and in the command palette. The full list of shortcuts is in [Settings](settings.md).

## Harnesses, models and thinking levels

A Harness is the agent program Ensemblr runs for a Session. Ensemblr supports three, and treats them as equals:

| Harness | Models it offers |
| --- | --- |
| Claude Code | Anthropic's models |
| Codex | OpenAI's models |
| Pi | Models from the providers you set up in Pi, such as Mistral, Gemini or a local model |

Ensemblr drives the Harness programs you install yourself. It never reads or stores their credentials. Each Harness has to be installed and signed in before its models appear; the setup wizard and Settings walk you through that (see [Settings](settings.md)).

You choose a model, not a Harness. The model picker lists the models of every ready Harness, and the model you pick decides which Harness runs the Session.

### The model picker

The button under the composer's field shows the Harness's mark, the model and its thinking level. When no model is picked it says **Default model**. Click it, or press `⌥P` (macOS) or `Alt+P` (Linux), to open the picker.

![The model picker open over the composer](images/sessions-model-picker.png)

The picker has:

- a rail with **Favorites** and one tab for each ready Harness, with a search field (**Search models**);
- a star on each model, to add it to or remove it from your favorites;
- a **Thinking** column listing the levels of the model under the pointer, with **Default** marking the one it runs at when you pick none;
- a footer with the Workspace's Permission mode (see [Agent modes](agent-modes.md)).

A Harness with no models yet says its models show up once it has started. A model with no thinking levels says **This model has no thinking levels.**

### Thinking levels

A thinking level sets how much reasoning the model spends on a turn. The levels a model can offer are **Low**, **Medium**, **High**, **Extra high** and **Max**; each model lists only the ones it supports. Pick one in the picker, or press `⌥T` (macOS) or `Alt+T` (Linux) to move to the next level. If you switch to a model that does not offer your current level, the new model's default level applies.

The defaults for new Sessions are in Settings, under **Model** and **Thinking**. **Models in the pickers** hides models you never pick, and **Favorite models** keeps your stars.
If a model change is refused, a strip over the composer says so and offers **Pick another model**.

## The composer

The composer sits at the bottom of the chat tab, under the timeline. Its field says **Message the agent. @ to attach a file or a chat, / for commands, ! for a shell.** Under the field is a toolbar, and under that a quiet line naming the Session's Connectors and linked directories.

![The composer with a message, attachments and the toolbar](images/sessions-composer.png)

### Send, queue and stop

Enter sends by default. `⇧↵` always adds a new line. Settings, under **Send with**, switches the send key to `⌘↵` (macOS) or `Ctrl+Enter` (Linux); Enter then adds a new line. The hint beside Send shows which is active.

When the agent is already working, what a plain send does depends on **A message sent while an agent works** in Settings:

| Setting | A plain send does |
| --- | --- |
| **Steer at the next step** (default) | Sends the message into the running turn. The timeline marks the prompt **Sent while the agent worked**. |
| **Queue until the turn ends** | Keeps the message and sends it as the next turn. |
| **Disable sending during the turn** | Refuses it: **A turn is running and follow-ups wait for it to end.** |

Two shortcuts override the setting:

| Action | macOS | Linux |
| --- | --- | --- |
| **Send Now** (steer the running turn) | `⇧⌘↵` | `Ctrl+Shift+Enter` |
| **Queue Follow-up** | `⌥↵` | `Alt+Enter` |

If the running turn cannot take a steering message, the timeline shows **Your message waits in the queue: the turn couldn't take it**.

Queued messages show in a strip above the field (for example **2 queued messages**). Drag a row by its grip to reorder, click **Edit** to take it back into the field, **Send now** to send it at once, or **Remove** to drop it. A stop or a failure holds the queue: the strip says **Held: the turn stopped. Resume sends them in order.** and shows **Resume**. Closing a tab loses its queue, which is why the close confirmation lists it.

Send becomes **Stop** while a turn runs and the field is empty. Stop ends the turn only. Use the button, or `⌘.` (macOS) or `Ctrl+.` (Linux). Escape never stops a turn: it only closes the popup or picker that is open.

| Action | macOS | Linux |
| --- | --- | --- |
| **Previous Prompt** and **Next Prompt** in the timeline | `⌃⌘↑` and `⌃⌘↓` | `Ctrl+Shift+↑` and `Ctrl+Shift+↓` |
| **Jump to Latest** (timeline focused) | `End` | `End` |
| **Collapse or Expand Tool Calls** | `⌃O` | `Alt+O` |

### Plan Mode and AFK

Two toggles sit in the toolbar: **Plan Mode** and **AFK**. They are per Session, and only one can be on. What they do, and what the app enforces on every tool call, is in [Agent modes](agent-modes.md).

### Attachments

Anything you add to a message is an attachment. The agent receives them with the prompt. Attachments keep the order you added them in.

| What | How to add it |
| --- | --- |
| A file | Click the attach button (**Attach files**), choose File > **Attach File…**, drag it onto the composer, paste it, or type `@` and pick it. |
| A folder | The attach menu's **Add Folder**, or drop it. A folder outside the Workspace is refused unless you link it. |
| A picture | Paste or drop it. |
| Long pasted text | Text over 5,000 characters becomes an attachment in a tray above the field. **Attach long pasted text** in Settings turns this off. |
| A Linear issue, GitHub issue or pull request | Type `#` and pick it. The attachment is a link to its page. |
| Another Session of the Workspace | Type `@` and pick it. A sub-agent's Session works too. The agent reads it through the control layer. |
| A diff, review threads or a terminal selection | From the Changes panel and the Dock; see [Review](review.md) and [Terminals](terminals.md). |
| A saved summary of an earlier Session | The attach menu's **Summaries**, or a chip over an empty tab (see [Tab names and summaries](#tab-names-and-summaries)). |

Ensemblr stores a pasted or dropped payload in the Workspace's `.context/attachments/` as soon as you attach it, and references a file already in the Workspace where it is. A file from outside the Workspace is copied when it is up to 10 MB, and referenced where it is when it is larger. A file the daemon cannot read says **can't be read**, and one over the size limit says **That's too large to attach**. Pasted text that can't be stored goes back into the field, even if you changed tabs meanwhile. Send waits while an attachment still says **Attaching…**.

Click an attachment's chip to open it: a file opens in a tab, a folder shows in the file manager, a Linear issue opens in the Issues view, a GitHub link opens in the browser, a Session chip goes to its tab, and a terminal chip shows it in the Dock. When a tray holds more than two rows, **+N more** opens the rest and **Show fewer** closes it.

### Mentions, commands and shell lines

Typing a trigger character opens a popup. Use the arrow keys and Enter or Tab to pick, and Escape to close it.

| Type | The popup lists |
| --- | --- |
| `@` | Files of the Workspace's worktree, and the Workspace's other Sessions, each tagged **Chat**, **Manager** or **Leaf** (with **Closed** in front of the tag when its tab is closed). While the file index is being built it says **Still indexing: more files may match**. |
| `#` | Issues and pull requests from your connected trackers. Linear issues show their organization and state; GitHub rows say **GitHub**, **Pull request**, **Draft pull request**, **Merged pull request** or **Closed pull request**. With no tracker connected it says **No issue tracker connected**; see [Integrations](integrations.md). |
| `/` | The slash commands the Harness lists for this Session. A Harness that lists none says **This agent hasn't listed any slash commands**. |
| `!` at the start of the field | A shell line. Send runs it in a new terminal in the Dock, and the agent watches its output. The composer's line says **Runs in a new terminal in the Dock. The agent watches it.** |

A mention stays in the text as a chip, in the place you typed it.

### Link a directory

The attach menu's **Link Directory…** (or the folder button under the field) lets the agent read a directory outside the Workspace. A linked directory is read only for the agent's file tools. Pick **Link** rather than **Attach** in the folder dialog. The **Recent** list in the menu remembers directories you have linked before. A change says **Applies on the next send**. Click **Unlink** to remove one.

### Connectors for the Session

The quiet line under the composer shows how many Connectors the Session has and opens **Connectors for this Session**. Each Connector can be Allowed, Ask first or Off for this Session. Off refuses its tools; Ask first asks you before every call, in every Permission mode. A change applies from the Session's next tool call. See [Integrations](integrations.md).

### Dictation

The microphone button in the toolbar turns speech into text in the field. Recognition runs on your computer with a speech model that downloads once; no audio leaves it.

1. Click the microphone. The first time, the composer asks **Download the 78 MB speech model?** Click **Download**. You can also manage the model in Settings, under **Integrations**, in the **Speech model** row.
2. Speak. The composer says **Listening** and shows **Enter finishes · Esc cancels**.
3. Press Enter to finish. The status says **Transcribing…**, then the text lands in the field.

Dictation turns on and off with **Dictation** in Settings. On x86-64 computers it needs a processor with AVX, AVX2, FMA and F16C; otherwise the composer says **Dictation isn't available on this computer.** On Linux it records through PipeWire. When it cannot run, the composer says why: no microphone, PipeWire not reachable, a damaged or missing model, or **Didn't hear anything**.

### The context window gauge

The gauge at the right of the toolbar shows how full the model's context window is. Click it for **Context window**, the tokens used out of the window, and the share used. A window that was never measured says **Not measured yet**. **Always show context use** in Settings controls how much of this shows in the composer.

When the Harness compacts the conversation to make room, the timeline shows **Context compacted**.

### The environment picker

On an empty draft in a Workspace where nothing has happened yet, and only when you have more than one Environment, a button beside the model names the Machine the Workspace runs on and lists the others. Picking one makes the Workspace again there. See [Environments](environments.md).

## The timeline

The timeline is the Session's record, newest entry at the bottom against the composer. A short Session sits at the bottom of the column. The timeline follows new entries while you are at the bottom; scroll up to stop following, and press **Jump to Latest** (`End`) to follow again.

![A Session's timeline: a prompt, tool calls, thinking and an answer](images/sessions-timeline.png)

| Entry | What it shows |
| --- | --- |
| Prompt | Your message as you sent it, with its attachments. A long prompt is cut with **Show more**. A prompt has a menu with **Copy**, **Branch from Here** and **Restore Files to Before This Turn…**. |
| Answer | The agent's reply as formatted text, with tables, code, charts and pictures it links to. A turn stopped mid-answer ends with **Stopped before it finished.** |
| Thinking | One line, **Thought for 12s**. Expand it to read the reasoning. While it streams, the line says **Thinking**. |
| Tool call | One line per call: the tool's icon and verb (**Read**, **Write**, **Edit**, **Patch**, **Bash**, **Grep**, **Glob**, **List**, **Fetch**, **Search**), what it acted on, and its duration. Expand it for **Input** and **Output**. The timeline shows the first 2 KB of the output, and a note says so when more was kept. Ensemblr keeps at most 16 KB of a call's output; anything past that is dropped. A failed call carries a warning mark. |
| Tasks | The agent's task list, **Tasks · 3 of 7 done**, with a mark for each task. |
| Subagent | A card for each sub-agent call: what it was asked, its steps and time, and its result when opened. |
| Approval | A card in the composer's place while a tool waits for you; afterwards one line says **Allowed**, **Allowed for this Session**, **Denied** or **Withdrawn**. |
| Question | A card in the composer's place while the agent asks you something (see [Questions](#questions)). |
| Plan | A card for a plan submitted in Plan Mode. See [Agent modes](agent-modes.md). |
| Mode change | A divider such as **Switched to Plan Mode** or **AFK off**. |
| Command output | What a shell command or the `!` line printed. |
| Notice | A line between two rules: **Context compacted**, **You stopped the turn**, **Files restored to an earlier checkpoint**, **Linked directories updated**, **Plan submitted for your review**, **Goal set**, a Connector that failed to start or needs a sign-in, or a warning from a hook, extension or configuration. |
| Refused tool call | A line saying why the call was refused, for example **Bash was refused: this Workspace is Read only.** Details names the rule. |
| Failure | A turn that failed, with a recovery (see [When a turn fails](#when-a-turn-fails)). |

**Collapse or Expand Tool Calls** (`⌃O` on macOS, `Alt+O` on Linux) flips every tool call at once. **Expand tool calls** in Settings sets whether new tool calls open expanded. Thinking, Subagent cards and a finished turn's task list keep their own toggles.

While a turn runs, a working line says what the agent is doing: **Thinking**, **Writing**, **Preparing a tool call**, **Running a command**, **Reading**, **Editing**, **Searching**, **Searching the web**, **A Subagent is at work**, or **Using** and the Connector's name.

Right-click anywhere in the timeline for **Copy** and **Select All**. A pasted picture or a picture the agent read opens larger in the image viewer. A picture an answer links to from the web loads only when **Load images from the web** is on in Settings; otherwise it waits behind **Load image**.

## Questions

An agent can ask you a question instead of guessing. The question card takes the composer's place, with the agent's name: **Claude Code has a question**. A Session that has more than one question shows steps across the top, ending in **Review**.

![A questionnaire card on step 2 of 4, with four options](images/sessions-questionnaire.png)

Each question has two to six options, and an agent can ask one to four questions at once. For each one:

1. Pick an option with the mouse or with the number keys (the hint under the card shows the range, for example `↑↓ 1-4`). A question that allows several options says **Pick as many as you like** and its keys toggle.
2. Or type your own answer in **Something else…**.
3. Click **Add a note** to write a note to the agent.
4. Click **Next**, or **Review** on the last step, then **Send answers** (**Send answer** for one question).

**Back** returns to the previous step. **Decline** dismisses the questions; press Esc twice (**Press Esc again to decline**) for the same. If your answers do not reach the agent, the card says **Couldn't send your answers. Try again.**

Afterwards the timeline keeps a panel such as **You answered 2 of 3 questions**, **You left 1 question unanswered** or **You dismissed 3 questions**, with each question and your answer. A question the agent withdrew says **N questions withdrawn**.

While AFK is on, the agent does not ask; see [Agent modes](agent-modes.md).

## Session branches

A Session branch is a new Session that keeps an earlier Session's history up to one of your prompts. Use it to try a different direction without losing the original.

1. Hover the prompt you want to branch at, then click **Branch from here**, or right-click it and choose **Branch from Here**.
2. A new tab opens named **Branching…** and then takes a name of its own. It holds the original's timeline up to and including that prompt.
3. Continue the new Session as usual. The original is unchanged.

Branching works on Claude Code and Codex. Pi cannot branch yet, so the action does not appear for a Pi Session.

Branching forks the conversation only. To rewind the files as well, restore a checkpoint and tick **Also branch the conversation here** (see below).

## Checkpoints

At the start of each turn, Ensemblr records the Workspace's files, including untracked ones and not ignored ones, as a private git ref under `refs/ensemblr/checkpoints/`. A checkpoint lets you put the files back as they were before that turn. A turn in a Child worktree takes no checkpoint; checkpoints cover the Workspace's own worktree only.

To restore:

1. Right-click the prompt, or use the **Restore** button on it, and choose **Restore Files to Before This Turn…**. Or run **Restore Checkpoint…** from the command palette to pick a turn from the **Restore a checkpoint** list.
2. The dialog is titled **Restore files to before** the prompt. It lists each file that would change and how: removed, reverted or brought back. It says **No file changes: the files are as they were** when nothing differs.
3. Optionally tick **Also branch the conversation here**, on a Harness that can branch.
4. Click **Restore files**.

A restore changes only files. Commits made since stay; their changes show as unstaged. Your current files are saved as a checkpoint first, so the restore can be undone from the picker, where the entry reads **Your files before a restore**. That checkpoint also holds any ignored file the restore writes over. A Git repository nested inside the worktree is left as it is. After it finishes, the timeline says **Files restored to an earlier checkpoint**.

A few limits:

- Ensemblr keeps the newest 200 checkpoints in a Workspace. It trims in batches: once a Workspace has more than 220, it deletes the oldest down to 200. The trim runs in the background after a capture, and the picker lists every checkpoint that exists, so the count can pass 220 until it finishes. An older one is gone, and its menu item says **This checkpoint is gone: only the newest 200 are kept.**
- Restore waits while any agent in the Workspace works: **Wait for this Workspace's agents to finish.**
- If the files cannot be recorded within two seconds, the turn goes ahead and the timeline says **This turn has no checkpoint: it couldn't be recorded**.

## When a turn fails

A failed turn appears in the timeline as a failure row: a warning mark, one sentence, a line saying what to do, and only the buttons that fit that failure. A stopped turn is not a failure; it shows the notice **You stopped the turn**.

![A failure row with Retry and Details](images/sessions-failure.png)

| Failure | Sentence | Buttons on the row |
| --- | --- | --- |
| Rate limit | The Harness **hit its plan's rate limit.** A counter shows **Resets in** a time. | **Continue**, and the **Continue at reset** switch |
| Billing | **The provider account can't pay for this turn.** | **Continue** |
| Not signed in | The Harness **isn't signed in.** For Pi, the row says to run `pi` in a terminal and type `/login`. | **Sign in**, **Retry** |
| Refusal | **The model declined to answer.** | **Edit prompt** |
| Crash | The Harness **stopped: its process exited with status** a number, or **was killed**. | **Retry**, **Open diagnostics** |
| Lost connection, account blocked, other failure | The Harness lost its connection to the provider, the provider blocked the account, or **The turn failed.** | **Retry** |
| Provider unavailable | The provider is unavailable. | **Retry**, and **Open status page** when the provider has one |
| Request rejected | **The provider rejected the request.** | **Edit prompt**, **Retry** |
| Model unavailable | **The model isn't available to this account.** | **Switch model**, **Retry** |
| Context full | **The conversation no longer fits the model's context window.** | **Edit prompt**, **New Session** |
| Limit reached | The turn hit a limit on output, turns, spend or attempts. | **Continue**, **Edit prompt** |
| Cancelled | The Harness or a hook cancelled the turn. | **Continue**, **Retry** |

A line under each sentence says what to do next, for example **Retry in a moment.** or **Switch to another model, then retry.**

**Retry** sends the prompt again. **Edit prompt** puts it back in the field. **Continue** asks the agent to carry on from where it stopped. If the prompt is no longer loaded, the composer says **That turn's prompt isn't loaded. Scroll up to it and try again.**

A tool call that Ensemblr refused carries its own button: **Change permission mode** for Read only, **Turn Plan Mode off**, **Turn AFK off**, or **Open Connectors** for a Connector you turned off. See [Agent modes](agent-modes.md).

### Continue at reset

A rate-limit row has a **Continue at reset** switch. With it on, Ensemblr sends Continue by itself half a minute after the limit resets. Sending anything yourself first turns it off. The prompt it sends is labelled **Sent at the reset**, or **Sent by AFK at the reset** when AFK sent it. While it is armed, the button says **Continue now** and the tab's tooltip names when it will send.

### Failure details

Under **Details**, a failure shows the Harness's or provider's own words, when it gave any: up to 4 KB, with control characters removed and the Workspace's secrets masked, and the HTTP status when one came. The Details also name the rule that refused a tool call.

### When the Session does not start

If the Harness cannot start or resume, a block replaces the first reply. It names the cause and what to do:

| Cause | Next step |
| --- | --- |
| **Lost its sign-in** | Sign in, then send again. The block offers **Sign in** and **Retry**. |
| **Can't open its folder** | Check that the folder exists and Ensemblr can read it, then **Retry**. **Open diagnostics** shows what the Harness said. |
| **Can't run its agent** | Install or fix it in Setup (**Open Setup**), then **Retry**. |
| **Didn't start** | **Retry**, **Open diagnostics** or **Open Setup**. |
| **Lost its conversation** | The Harness no longer has the Session's history. The block offers **New Session** and **Retry**. |
| **Couldn't resume** | The Harness refused to resume the Session. The block offers **Retry**, **New Session** and **Open diagnostics**. |

The prompt you sent says **Not sent yet** until the Harness is back.

## Harness activity

A strip over the composer shows what runs besides the turn. On the left it shows the live status and the goal. On the right it shows background work.

![The activity strip with a goal and background work](images/sessions-activity.png)

### Live status

When the Harness has trouble, the strip's left side says so, and its popover explains.

- **Retrying** (for example **Retrying 2 of 5 · next in 0:12**). The Harness is trying the request again by itself and nothing is lost. The popover lists **Next attempt** and **Last error**.
- **Compacting…** The Harness is shortening its context to carry on.
- **Not responding**. The Harness has said nothing for three minutes while a turn runs. The popover shows **Silent for** a number of minutes and two buttons.

Ensemblr never acts on its own when a Harness is silent. You choose:

- **Stop** ends the turn only. The Harness keeps running.
- **Restart** (labelled with the Harness's name, for example **Restart Claude Code**) ends this turn and the Harness process, and leaves the Session idle. Your next message starts the Harness again with the same conversation.

You can also restart a Harness from the **Restart Agent** command in the View menu or the command palette. It is available while the Session's Harness runs.

When Ensemblr loses contact with a Harness, the strip says **Status unknown** and **Last reported**, and the rows stay as they were until the next report replaces them. Stop and goal changes wait for contact.

### Goal

A goal is something the Harness works toward across turns. Click the **Goal** button for its **Objective**, **Status** (**Active**, **Paused**, **Blocked**, **Usage limited**, **Budget reached** or **Complete**), **Usage** and **Last reason**. With a Harness that supports it, **Set goal**, **Edit**, **Pause**, **Resume** and **Clear** change it from here. The editor has an objective and an optional **Token budget**. A Harness without goal support says **This Harness has no goal to change from here.**

### Background work

The **Background work** button counts running tasks: sub-agents, shell commands, monitors, workflows and MCP tasks. Click it to open the list. Select a task to see its **Output**, which you can **Copy** or **Copy tail**. **Stop** ends one task and leaves the turn and the other tasks running, on a Harness that can stop single tasks. A sub-agent has no stop of its own; **Show in conversation** scrolls the timeline to the call that started it. In the list, `↑` and `↓` select, `↵` shows output, `⌫` stops and `Esc` closes.

## Tab names and summaries

A new tab is named from its first message by the text generation model, which is separate from the Session's own model. Unset, it is a small model a ready Harness offers: Claude Code's Haiku first, then Codex's smallest, then a small Pi model. Settings has a **Text generation model** with its own **Thinking** level, and **Title instructions** under **Advanced** that add to the title prompt. If no small model runs on your machine, tabs keep their first line. You can rename any tab yourself.

A Session summary is a title and a short text an agent writes about its Session. Ensemblr saves it in the Workspace's worktree, in `.context/summaries/`, one file for each Session. A later Session in the Workspace can attach it in two ways:

- On an empty tab, a line **Earlier chats** lists chips for the Workspace's saved summaries, newest first. Click one to attach it. Hover a chip for the whole title.
- The attach menu's **Summaries** list shows the same summaries.

## See also

- [Agent modes](agent-modes.md): Plan Mode, AFK, Permission modes and what the app enforces on every tool call.
- [Orchestration](orchestration.md): Managers, Leaves, the Agents panel and the control layer.
- [Workspaces](workspaces.md): the Workspace a Session runs in.
- [Review](review.md): the Changes panel, and diffs and review threads as attachments.
- [Terminals](terminals.md): the Dock, where `!` lines run.
- [Settings](settings.md): send key, follow-up behavior, models, Harness setup and shortcuts.
- [Integrations](integrations.md): Linear and GitHub issues for `#`, and Connectors.
