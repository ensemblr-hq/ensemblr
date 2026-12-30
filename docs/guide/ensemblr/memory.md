# What agents remember

With **Shared memory** on, every agent reads and writes one memory, whichever Harness it runs on and whichever computer it runs on. A correction you give Claude Code is there for Codex and Pi the next time.

## What gets saved

Agents save a short memory when you correct how they work or state a lasting rule, preference or fact. Each memory has a name, a type (about you, feedback, project or reference), a one-line description and the text.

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

Each row shows when the memory was saved. Point at the date to see its type and who saved it.

Click a memory to open it. There you change its name, type, description or text, and **Applies to** moves it to all repositories or to one repository. **Add** writes a new one. The **⋯** menu on a memory has **Edit** and **Delete**.

![Settings, Memory, with the memories for all repositories and the Unsorted row](images/settings-memory.png)

## Unsorted and imported memories

Ensemblr copies the memory Claude Code kept on your computer into the shared memory, and leaves Claude Code's files as they are. A folder it can match to one repository goes there.

What has no repository page is counted in one row, **Unsorted**, under the memories for all repositories. Agents find these when they search, so sorting them is optional. The row opens a list by folder or repository, where **Move to…** gives a whole group a repository. Click a group's count to see its memories.

## Across your Fleet

Machines in your Fleet share their memories with each other, including edits and deletions. A Machine that joins brings its memories with it, and one that leaves keeps a copy. Concierge reads the memories for all repositories.

## Turn it off

Switch off **Shared memory** in **Settings → You → Memory**. From a Session's next start, each Harness uses its own memory again and agents can't read or change the shared memory. Your memories stay listed and still sync.
