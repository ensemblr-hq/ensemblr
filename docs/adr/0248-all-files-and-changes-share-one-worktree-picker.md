# All files and Changes share one worktree picker

Amends ADR 0205 and ADR 0206, which gave Changes a picker for the Workspace's Child worktrees and left All files on the root.

Amended by ADR 0291: the picker floats with the tab's other tools over the top of its content, and sits in the tab strip only on a panel wide enough for them.

Amended by ADR 0333: the picker is on the island at every width.

The picker was an icon-only fork button on Changes, drawn only while the Workspace had a live Child worktree. It was easy to miss, and All files had none: a child's files could be reviewed as a diff but never browsed or opened as a tree. The panel's choice of worktree was already one value per Workspace, so two tabs showing two different worktrees would have been an accident, not a design.

## Decision

**One picker, both tabs.** The panel's worktree picker sits in the tool area of All files and of Changes, from one shared module. It appears while the Workspace has a live Child worktree and is hidden otherwise. It always carries a label: **Root**, or the picked child's name, cut when the strip runs short. The tab strip reserves room for it on both tabs. The tooltip reads "Choose the worktree whose files and changes to show".

**One choice, both views.** The pick stays the per-Workspace `worktree` of the panel view. All files lists, follows and opens files in the picked worktree. When the pick changes, or falls back to Root because the child merged or was discarded, the tree starts again and lists the new worktree. A file opened from a child is read-only, like its diff: no review comments, no Viewed marks, no discard. The fallback now also triggers a reconcile of its own, so a child that ends while All files shows doesn't wait for another event.

**The file requests carry the worktree.** `ListDirectory`, `SubscribeFiles` and `ReadText` take an optional `worktree`, as `ExistingFiles` and the Changes requests already do, and answer from that child's folder. A child that isn't live is refused as `worktree_not_found`, the failure the Changes path gives. The client gets an `_in` twin of each next to the existing ones. The protocol version rises to 77. Reading a file now uses the worktree too: before, a file opened while a child was picked was read from the root although the document was marked read-only.

**The files feed is per worktree.** A child's files have a topic of their own, `ChildFiles(workspace, worktree)`. The watcher watches the root's folder only (ADR 0205), so the feed follows the Changes feed's moments: a Session's turn in the child ends, or the root's `HEAD` moves. A follower of the child's files hears then, not on every edit. The root's feed never hears of the child.

**Go to File stays on the root.** ⌘P searches the phase 8 file index, which the daemon builds from the root's folder alone. Indexing each child is a feature of its own and is left out. A match that exists only in the root, opened while a child is picked, fails to read in the child.

## Considered options

- **A second picker on All files, with its own choice.** Rejected: two values to keep in step, and a Workspace whose tabs disagree about which worktree is on screen.
- **A picker in the panel's header, above the tabs.** Rejected: it would take a row from every tab, including Agents and Checks, which have no worktree of their own to show.
- **Keeping the icon-only button at Root.** Rejected: nothing on it told a reader which worktree was on screen, which is the reason it was missed.
- **Watching each child's folder.** Rejected for now: a watcher per child costs file handles for children nobody is looking at. The turn-end refresh is what Changes already settles for.

## Consequences

- A Workspace with a child has the picker on two tabs, and its label shows on both whichever worktree is picked.
- A picture or an image in a Markdown file of a child is fetched from the child's folder when the app shares the daemon's disk. Through a remote daemon the blob route still resolves a Workspace file against the root, so those pictures show the root's file or none.
- A child's file tree can lag an edit until the next turn ends or the root's `HEAD` moves. The tree isn't a live view of the folder.
- Go to File and the root's file feed are unchanged, so a Workspace without a child behaves as before.
