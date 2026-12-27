# Tasks

A Task is one piece of work you give to Claude: a conversation and whatever it produces. This page covers how you start a Task, how you write to it, and what you see while it works.

A Task is a **Chat** when it has no Folder attached, and a **Cowork task** when it has one, so Claude can work with the files in it. Both are the same kind of Task; attaching or detaching a Folder is the only difference.

## Start a Task

1. Click **New Chat** at the top of the sidebar, or press `⌘N` on macOS or `Ctrl+N` on Linux.
2. To start with a Folder, open the menu beside **New Chat** and choose **New Cowork Task**. The welcome screen has the same two choices, **New Chat** and **New Cowork task**.
3. Write your first message in the Composer and send it.

A new Task starts empty and says "Say what you need." Claude starts with your first message. Until then you can still change the Harness, the model and the Account the Task syncs in. Inside a Project, the **+** next to the Project's name starts a Task with that Project's Folders and Instructions. See [Projects](projects.md).

The sidebar lists your Tasks. **Search every Task** (`⌘K` on macOS, `Ctrl+K` on Linux) puts the cursor in its search box and searches all of them.

### Folders under the Composer

The row under the Composer shows the Task's Access level and Approval mode, then one chip for each attached Folder. Use the **+** at the end of the row to attach another Folder, and the **x** on a chip to detach one. A Folder can be Read and write or Read only; Claude can read a Read only Folder and never change it, apart from the Task's own working files that sit inside it (see [Access](access.md)). A dropped directory isn't attached to a message. The Composer tells you to use the Folder buttons instead.

When you open a Task on a Machine that hasn't mapped one of its Folders, a strip above the Composer says **A Folder isn't on this Machine.** Choose **Map…** to point it at a directory on this Machine, or **Send without it** to send the message anyway. See [Access and the sandbox](access.md) for what each Access level reaches.

## The Composer

The Composer is the box at the bottom of a Task. It holds the Attachments, the text field, and one row of buttons: attach, the model picker, the Context window meter, the microphone, and Send, which turns into **Stop** while a turn runs. When the Ensemblr Bridge is set up on the Machine, a button for it sits in the same row; see [Connectors](connectors.md).

The empty field reads "Ask Claude anything. Type / for commands or @ for files." The name follows the Task's Harness.

### Send a message

| Send key setting | Sends | New line |
| --- | --- | --- |
| Enter (default) | `Enter`; `Ctrl+Enter` (`⌘Enter` on macOS) also sends | `Shift+Enter` (`⇧Enter` on macOS) |
| Ctrl+Enter | `Ctrl+Enter` (`⌘Enter` on macOS) | `Enter` |

Choose the send key in Settings, in the **Hotkeys** section. The Composer's hint shows the key that sends.

While a turn runs, **Stop** ends it. Your next message starts the Harness again.

### Attachments

An Attachment is a file you add to one message. Claude gets a copy in the Task's Scratch, so it can read the file at every Access level. An Attachment isn't an Output.

There are three ways to attach:

- Click **Attach files** and choose files.
- Drop files on the Composer.
- Paste with `Ctrl+V` (`⌘V` on macOS). Files copied in a file manager and pictures on the clipboard become Attachments. Text pastes as text.

Each Attachment shows as a chip above the text field. **Remove this Attachment** (the **x**) takes it off before you send. A message takes at most 20 Attachments; adding more shows "A message takes at most 20 Attachments." Once a message is sent, its Attachments appear in the history, and a right click on one opens a file menu: **Open**, **Show in Folder**, **Open With…**, **Copy Path**, and **Copy Image** for pictures.

![The Composer with two Attachments and the @ popup listing matching files](images/tasks-composer-attachments.png)

### Mentions

Type `@` to name a file from what the Task can reach. The popup lists matching files, and each row carries a tag for where it was found: **Folder**, **Project**, **Scratch**, **Output** or **Home**. Home appears at Home access and Full access only. Choose a row with the arrow keys and `Enter`, or click it. While the first search runs the popup says "Looking for files…", and with no match it says "No files".

### Slash commands

Type `/` to see the slash commands the Harness offers, filtered as you type. A command tagged **Terminal only** works only in Claude Code's own terminal, and the popup lists those after the others.

![The slash command popup open on /co](images/tasks-slash-commands.png)

### Command output

Some slash commands Claude Code runs by itself, such as `/context` or `/mcp`. No model writes their result. The history shows it apart from Claude's messages, under the heading **Command output**.

### Dictation

Concierge dictates on Linux only. On macOS, use the system's own dictation.

Press the microphone button, **Dictate**, to speak a message instead of typing it. The first time, the Composer asks to download the speech model, naming its size. Choose **Download**, or **Not now**. Concierge turns your speech into text on your own Machine, and the audio never leaves it. The one network request is that first model download.

While you record, the status line says **Listening**. `Enter` finishes and transcribes, and `Esc` cancels. You pick the speech model in **Settings → General**, under **Dictation**. Cohere Transcribe 2 Nano, the default, is a 503 MB download and understands Arabic, Chinese, Dutch, English, French, German, Greek, Italian, Japanese, Korean, Polish, Portuguese, Spanish and Vietnamese. Whisper base is 78 MB and understands English only. A change takes effect at your next dictation. If a transcription fails, the status line offers **Try again**, or **Download again** when the model file is the problem. Only one Composer records at a time; the button's tooltip says when another is in use. **Settings → Tasks and storage** can remove the downloaded models, and dictation asks to download yours again the next time you use it.

## Harness, model and thinking level

The Harness is the agent program a Task runs on: Claude Code, Codex or Pi. Pi brings every other model provider, such as Mistral, Gemini or a local model. A new Task starts on the Harness set in Settings, under **Defaults for new Tasks**. You can switch it until the first message. After that it never changes, because one program can't resume another's session. Picking another Harness's model on a Task that has sent shows "Start a new Task to use" that Harness.

Each turn runs on the sending Machine's own install of the Harness. A Machine without it can read the Task but can't send in it. The Task then says the Harness isn't installed on this computer.

The model button, for example **Opus 5.5 · High**, opens the model picker:

- The rail on the left holds **Favorites** and one tab for each usable Harness.
- Type to search the models of every Harness (**Search models**).
- The star next to a model adds it to your favorites.
- On macOS the first nine models are on `⌘1` to `⌘9`, on Linux `Ctrl+1` to `Ctrl+9`.
- Beside the list, the **Thinking** column shows the highlighted model's thinking levels: **Low**, **Medium**, **High**, **Extra high** and **Max**. The model's own default is tagged **Default**. A model without levels says "This model has no thinking levels."
- The footer holds the Task's **Access level** and **Approval mode**.

Keyboard: the arrow keys move in a column, right and left arrow move between the rail, the list and the levels, `Enter` picks, and `Esc` closes a footer list, then clears the search, then closes the picker.

A change applies from the Task's next message, and the history notes it, for example "Model changed to…" or "Thinking level changed to…". A Pi Task never offers Anthropic's models. Until the Harness has started once, the picker says the models show up once it has.

![The model picker with Opus 5.5 highlighted and its thinking levels on the right](images/tasks-model-picker.png)

## The history

The history shows your messages, Claude's answers, and one line for each thing Claude does, such as "Read invoice.pdf", "Searched the web for…" or "Creating march-summary.md". A running call says what it is doing. A failed one says which tool failed and why.

![The history with one line for each call: a read, a created file, a changed file, a search, a command, a web search, a Connector call and a helper, and one call opened to show its details and output](images/tasks-history-calls.png)

- Files Claude created or changed appear under the answer as cards marked **Created** or **Changed**, with a summary such as "1 file created". These are Outputs; **Show Outputs** (`⌥⌘B` on macOS, `Ctrl+Alt+B` on Linux) opens the panel. Files Claude kept for itself, such as snapshots and logs, are Work files, and the panel lists them apart, folded.
- Notes appear when a setting changes mid-Task: the Approval mode, model, thinking level, Access level, or a Folder attached, detached or made Read only.
- A message that couldn't be sent shows **Not sent** with its reason, and **Retry**, **Send without it** or **Edit**. **Edit** puts the message back in the Composer.
- A right click on a message opens **Copy** and **Select All**.
- A message that waits for another turn says so: "Waits until this Task is free," or "Waits for" the Machine that is still working.

When the Harness stops on its own, the history says "Claude stopped: …. Your next message starts it again."

### Permission requests

Below Full access, or in Approval mode **Ask**, Claude's requests appear as a card with **Deny** and **Allow** (or **Allow once**). Every prompt says why it asks. Answered ones stay in the history as **Allowed**, **Denied** or **Withdrawn**. See [Access and the sandbox](access.md).

### Moving through a long Task

A rail at the left edge of the history marks each message you wrote. Two shortcuts jump between them, **Previous Prompt** and **Next Prompt**: `Ctrl+Shift+Up` and `Ctrl+Shift+Down` on Linux, `⌃⌘↑` and `⌃⌘↓` on macOS.

## Questions

Sometimes Claude asks you something partway through a Task. A Question shows as a card above the Composer, with options to pick from and room for an answer of your own. The Task waits until you answer or decline, whatever its Approval mode. While it waits, the Task shows **Needs your answer** in the title bar and in the sidebar.

A card can hold several questions as tabs, with a final **Review** tab. A tab bar and the count "1 of 3" show where you are.

![A Question card with three options, a preview of the highlighted one, and a Review tab](images/tasks-question.png)

- Each option has a number. Press the number to pick it.
- A tag marks the option Claude recommends, **Recommended**. A multiple-choice question says "Pick as many as you like".
- Some options show a **Preview** beside the list.
- **Something else…** takes an answer of your own, and **Add a note** adds a note to the answer.
- **Next** goes to the next question, **Review** to the review tab, and **Send answers** sends them. **Decline** tells Claude you'd rather not answer.

| Key | Does |
| --- | --- |
| `1` to `9` | Picks that option; in a single choice with more to come, also goes on |
| `Up`, `Down` | Moves between the choices |
| `Space` | Toggles the highlighted choice |
| `Enter` | Goes on, and sends from the review |
| `Left`, `Right`, `Tab`, `Shift+Tab` | Moves between the questions and the review |
| `N` | Opens a note |
| `Esc` | Asks to decline: press `Esc` again to decline |

Press `Shift+Tab` or `Tab` at the ends of the card to leave it. A declined question is noted in the history, "You declined to answer Claude's question". Answered ones show "You answered 3 questions". In the Quick panel `Esc` closes the panel instead, and the Question keeps waiting for you in the Main window. If sending fails, the card says "Couldn't send your answers. Try again."

## Subagents

A Subagent is a helper Claude starts in a Task with Claude Code's `Agent` tool. It works on part of the Task in a conversation of its own. It can keep going after Claude's turn ends, and the Task stays at work until it finishes.

In the history, each Subagent is a row with its description, its kind, a step count and how long it ran. A check mark means it finished and a red mark means it failed. Click the row to open its messages and tool calls, which sit under the call that started it. While Subagents run, a line at the end of the history reads "1 Subagent running" with the time, and the same line shows at the top of the Task. A Subagent that ended without a report says "Stopped before it reported anything.", and one with no answer yet says "No result yet."

![Three Subagent rows, one expanded, with the running count below](images/tasks-subagents.png)

## The Context window

The Context window is how much of the Task's conversation its model can read at once. The meter in the Composer's button row shows how full it is. Click it to open **Context window**, with the tokens used, the size and "19% used". Near the limit the meter turns orange, and the popover says Claude Code compacts the conversation when the window fills up. Compacting replaces the conversation with a summary and carries on.

![The Context window popover at 19 percent and at 87 percent](images/tasks-context-window.png)

## Titles

A Task's Title is the name it goes by. Claude Code makes it from the first message; if it doesn't, Concierge uses the first line of your message, cut to 60 characters. To change it, right click the Task in the sidebar and choose **Rename**. A Title is one line of at most 200 characters. Until a Task has one, the sidebar shows **New Task**.

## Pinned Tasks

A Pinned Task stays above the others, in an order you choose, wherever it belongs. Right click a Task in the sidebar and choose **Pin**, or **Unpin** to put it back. Pinned Tasks sit under the **Pinned** heading. Drag a pinned Task onto another to put it in that place.

The same right-click menu has **Move to Project**, **Remove from Project**, **Open Project Directory**, **Move to Account…** (when you have more than one place a Task can sync) and **Delete…**, which asks first.

The question lists what goes to the trash with the Task: its Scratch and its Claude Code, Codex or Pi session files, with their sizes. Below that it lists files the Task created outside its Scratch, such as in a Folder. Each one is unchecked, and a file stays unless you check it. A file the Task only changed is never removed. **Settings** under **Tasks and storage** can delete several Tasks at once, but it doesn't offer these file choices: files the Tasks made in your Folders or home directory stay. To remove one, delete the Task here, or remove the file by hand.

## Archived Tasks

The app has no Archive button. You archive a Task from the command line with `concierge archive TASK` and bring it back with `concierge unarchive TASK`. An archived Task stays in its history: `concierge tasks --all` lists it, and a Project's **Tasks** tab shows it, tagged **Archived**, when you switch on **Show archived**. See [The `concierge` command line](cli.md).

## Task marks in the sidebar

A mark beside a Task tells you its state without opening it:

| Mark | Meaning |
| --- | --- |
| A turning circle | **Working** |
| A bell | **Needs you**: a permission or a Question waits |
| A red cross | **Failed** |

A Task that another Machine of your Account is working on says "At work on" that Machine.

## Share

A Share is files, links or text another app sends to Concierge, through the desktop's share menu, the browser extension or the Quick panel. It waits in the Composer of the Task you pick, and Claude sees none of it until you press Send. The **Send to Concierge** window, the Share picker, lets you find a Task or start a **New Task**, in a Project or **No Project**, and says "Nothing is sent until you press Send." How to set up each way to share is in [Quick panel and Share](quick-panel.md).

## Publishing and collaborators

The **Publish** button at the top of a Task makes a Published copy: a read-only copy that opens in a web browser. Turns you send later don't appear in it. The people icon beside it opens **Collaborators**, where you invite others on your Sync server into the Task. Both need a Sync server; see [Accounts, Machines and sync](machines.md).

## Keyboard shortcuts

You can change each of these in Settings, in the **Hotkeys** section.

| Command | macOS | Linux |
| --- | --- | --- |
| New Chat | `⌘N` | `Ctrl+N` |
| Open Settings | `⌘,` | `Ctrl+,` |
| Search every Task | `⌘K` | `Ctrl+K` |
| Previous Task | `⌥↑` | `Alt+Up` |
| Next Task | `⌥↓` | `Alt+Down` |
| Previous Prompt | `⌃⌘↑` | `Ctrl+Shift+Up` |
| Next Prompt | `⌃⌘↓` | `Ctrl+Shift+Down` |
| Show or hide the sidebar | `⌘B` | `Ctrl+B` |
| Show or hide Outputs | `⌥⌘B` | `Ctrl+Alt+B` |
| Close all windows (macOS) or Quit (Linux) | `⌘Q` | `Ctrl+Q` |

## See also

- [Concierge overview](README.md)
- [Projects](projects.md)
- [Quick panel and Share](quick-panel.md)
- [Access and the sandbox](access.md)
- [Connectors](connectors.md)
- [Accounts, Machines and sync](machines.md)
