# A merge closes the issues its closing lines name

Amends [ADR 0253](0253-linear-and-kaneo-are-tracker-accounts-behind-one-seam.md), whose seam gains a lookup, and [ADR 0281](0281-a-pickup-can-hand-all-its-ready-issues-to-one-session.md), whose batches now have a way to complete their issues.

The close-out completed one issue, the one the Workspace was made from. The Factory builds a master issue and its sub-issues in one pull request and writes a `Closes` line for each, which only the forge's own issues acted on. After such a merge the master was Done and four sub-issues were still In Progress. An agent can't finish them either: it may not move an issue to a completed status.

## Decision

**Every merge completes the Linear and Kaneo issues that the pull request's closing lines name**, after the linked issue, whether it came from the app, `ensemblr pr merge`, an agent or was seen on the Forge. The description is the one of the forge read that saw the merge, not the one the merge dialog showed.

**A closing line holds only a closing keyword and references.** The keywords are GitHub's nine, in any case, with a colon or a final full stop allowed. A reference is an issue key, a tracker page, a Markdown link to one, or a list of these joined by commas, `and` or `&`. A list item counts as a line, and a line ends where it ends in the source, not at a character reference for a line ending. Prose, code spans, code blocks, quotes, HTML comments, headings, tables and emphasis don't count. GitHub and GitLab close their own `#n` references, so Ensemblr drops them.

**The description is read as Markdown, up to a bound.** The `markdown` crate's time grows with the square of the nesting: one line of 16,000 list markers took 34 seconds. So the first 64 KiB are read, and reading stops at a line that starts more than 32 quotes or list markers deep. Emphasis nests without any marker at a line's start, and a tree some 16,000 deep overflows a thread's stack, so reading also stops once it has met more than 10,000 `*`, `_` and `~`. It runs off the runtime's own threads.

**Only issues within reach are closed.** An issue counts when the repository's Issue links name its team or project (the user's pick, else the `settings.toml` of the Project's own checkout), or it is a direct sub-issue of the linked issue. A repository with no Issue links closes sub-issues only, which differs from the Backlog, where an empty list takes every issue.

**At most 25 references are looked up**, and the first 100 are named; the rest are counted. A key that two accounts know stays open, and a page settles it. A completed or canceled issue isn't written to. The linked issue is completed once, however the description names it, and doesn't count towards the 25. One issue failing doesn't stop the others.

**A merge gives the further issues 75 seconds**, lookups and writes together. A call a tracker's request limit refuses is made again until then; an issue whose turn comes later stays open. To fit Kaneo's 100 calls a minute, a plan reads the linked issue's sub-tasks once and each named project's columns once, so a column marked final since the last sync counts. The close writes what the plan found without reading either again; a call made again after the request limit reads the issue first, and one finished by then is left alone. A key whose prefix no cached Kaneo project has makes the plan list the account's projects once, so a new project can't hide its issue.

**What becomes of each is shown and recorded.** The merge dialog and `ensemblr pr merge` name them before the merge, from the same plan the close-out makes. The record, the answer to the app, the CLI and an agent's `merge_pull_request` carry a list, `further`, with one fate per issue and, for a failed one, a reason. The reason is optional, so an older record reads, and a build that meets one it doesn't know reads `unknown`. An empty list isn't written, so other records keep their bytes and old ones read. `PROTOCOL_VERSION` goes to 101. `EVENT_FORMAT` and `user_version` stay. A build without the field ignores it, but one that meets a fate it doesn't know would skip the whole record.

**Agents and outside contributors write descriptions.** What one can reach is the linked teams and projects and the linked issue's sub-issues, 25 at a time. A branch's edited `settings.toml` doesn't widen it before it is in the Project's checkout. Only a merge closes: agents still can't set a completed status, and `merge_pull_request` stays refused in Plan Mode and AFK. An agent that may merge can complete up to 25 issues of a linked team. They are named and can be reopened.

## Considered options

- **Close what the merge dialog showed.** A merge seen on the Forge, or made by an agent, had no dialog, and the list would have to be stored and could be out of date.
- **Close the linked issue's sub-issues without reading lines.** It would close sub-issues a run left out, and miss issues outside the master.
- **Ask GitHub for the request's closing references.** It lists only GitHub's own issues.
- **A line scanner with regular expressions.** It would have to rebuild fences, quotes, comments and nested lists, and the parser is already in the build.
- **An empty list of Issue links means every issue.** One description could then close anything in the account.

## Limits

- A merge seen on the Forge shows no message, and isn't tried again after a crash. Its result is in the record and the log.
- A crash before the record runs the whole close-out again when the merge is asked for again. Finished issues answer "already done".
- After a rollback the previous release reads the record and ignores `further`.
