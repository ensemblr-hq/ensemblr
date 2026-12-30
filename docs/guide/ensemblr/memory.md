# What agents remember

With **Shared memory** on, every agent reads and writes one memory, whichever Harness it runs on and whichever computer it runs on. A correction you give Claude Code is there for Codex and Pi the next time.

## What gets saved

Agents save a short memory when you correct how they work or state a lasting rule, preference or fact. Each memory has a one-line summary and the details under it.

A memory belongs to all repositories or to one. A repository is recognised by its `origin` remote, so every clone of it shares it. If a git `insteadOf` rule turns that remote into a local path, its memories stay on this computer.

Agents don't save secrets or tokens: Ensemblr refuses a memory that looks like it holds one.

## Who reads it

A new Session gets a list of the memories for all repositories and for the repository it works in, and reads the full text of one when it needs it. Agents treat memories as background. A memory gives no permission to do anything.

| Who | Reads | Saves |
| --- | --- | --- |
| Your own Sessions | Yes | For the repository and for all repositories |
| Their sub-agents | Yes | For the repository |
| Reviews, and Sessions an automation started | Yes | No |
| Any Session in Read only or Plan Mode | Yes | No |

Saves and recalls show in the timeline like other tool calls. Open a save to see the text.

## See and change it

**Settings → You → Memory** has the switch and the memories for all repositories. Each repository has its own page, **Settings → Repository → Memory**, with the memories for that repository.

There is one list, whichever computer you're at. A repository with an `origin` shows the same memories on every Machine of your Fleet, including while the Machine that holds the clone is asleep. A clone without an `origin`, and a repository on a computer outside your Fleet, keep their memories on that computer, so their page needs it to answer.

Each row shows when the memory was saved. Point at the date to see who saved it.

Click a memory to open it. There you change its summary or details, and **Applies to** moves it to all repositories or to one repository. **Add** writes a new one; the details are optional there, and without them the summary is all it says. The **⋯** menu on a memory has **Edit** and **Delete**.

![Settings, Memory, with the memories for all repositories and the Unsorted row](images/settings-memory.png)

## Unsorted and imported memories

Ensemblr copies the memory Claude Code kept on your computer into the shared memory, and leaves Claude Code's files as they are. A folder it can match to one repository goes there.

A folder that matches no repository is **Unsorted**, counted in one row under the memories for all repositories. Agents find these when they search, so you can leave them there. The row opens a list by folder: click a folder to see its memories, open one to correct it, or use **Move to…** to give the whole folder a repository.

A repository that has no Project on this computer or in your Fleet has no page, and its memories aren't shown. No Session reads them until the repository is back.

## Across your Fleet

Machines in your Fleet share their memories with each other, including edits and deletions. A Machine that joins brings its memories with it, and one that leaves keeps a copy. Concierge reads the memories for all repositories.

The **Shared memory** switch is the Fleet's too: turn it off on one Machine and the others follow the next time they exchange. If two Machines changed it while apart, the later change wins, and off wins a tie. **Copy settings to…** leaves it out.

## Turn it off

Switch off **Shared memory** in **Settings → You → Memory**. Chats that are already running keep using it until they restart. From a Session's next start, each Harness uses its own memory again and agents can't read or change the shared memory. Your memories stay listed and still sync.
