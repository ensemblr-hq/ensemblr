# The Agents panel marks each agent's worktree in its row

Amends ADR 0206.

ADR 0206 grouped the Agents panel under a large header for the Root worktree and one for each Child worktree. Each header carried the worktree's name, branch, numbers, a state mark and four actions, and the agent rows sat under it. With a few children the list split into tall blocks, the headers took more room than the rows they headed, and a delegation tree that crossed worktrees was cut into pieces. The user asked to drop the headers and put the worktree indicator in the agent's own row.

## Decision

**The panel has no worktree headers.** It is a list of agent rows again, in their delegation trees' order, each tree keeping its hue and its nesting (ADR 0160). A tree whose members work in different worktrees stays together.

**A row whose Session works in a Child worktree carries the worktree mark.** It is the fork glyph and the child's name, the same pair a chat tab shows, at the end of the row's last line. The last line gives way to it, so the title and the model line keep their room. A row of a Session in the Root worktree carries nothing. The mark takes the line's quiet ink (ADR 0119, 0138). Only a child whose last merge back conflicted takes the failed ink.

**The mark's tooltip holds what the header showed.** The first line is the child's name and what it is doing: an agent works there, it is ready to merge, the last merge back conflicted, or it was merged or discarded. Then come its branch, how far it is ahead of and behind the root, its uncommitted files, and the last refused merge back with its first five files. The tooltip is one `Tip`, so the branch is in the interface font and not in the mono one.

**A row's menu holds the header's actions.** A right click on a row of a Session in a live child opens Merge Back, Open Terminal Here, Reveal Folder and, set apart below them, Discard Worktree…. Open Terminal Here and Reveal Folder are unavailable, with the reason, while the daemon hasn't said where the folder is, and Reveal Folder also when the folder is on another computer. A row of a Session in a merged or discarded child has no menu. The actions are the ones the header had, and they run through the same dialogs.

**The palette reaches every child.** Merge Worktree… and Discard Worktree… already asked which live child. Open Terminal in Child Worktree… and Reveal Child Worktree Folder… are added the same way, so a child with no Session, which has no row, is still reachable. All four are live while the selected Workspace has a live child.

## Considered options

- **Keep the headers.** They carried the numbers and actions in plain sight, but they cost the most room exactly when there were several children, and they split trees. The user asked for them gone.
- **A filter chip per worktree above the list.** It shows one worktree at a time and answers "who works where" only after a click, where the row mark answers it while scanning. It also adds a control to a tab that has one, the toggle for closed agents.
- **The mark on the model line.** At the panel's narrowest width the model's name lost its level ("Opus…") to make room. The last line is the least needed text in the row and truncates without loss.

## Consequences

- A child with no Session shows nowhere in the panel. Its actions, but not its numbers, are in the palette and the File menu, which name only it and its branch, and the count on its Workspace's sidebar row and Board card still counts it.
- A merged or discarded child shows only on its closed Sessions' rows, while closed agents are shown, as before.
- The last refused merge back no longer has a block of its own under a header. Its words and files are in the tooltip, and the merge's own toast still says it when it happens.
- The keyboard has no way to open a row's menu yet. The palette commands cover the same actions.
- The app's side is `model/agents/worktrees.rs`, which sets each row's `child`, and `ui/review/agents/worktree_mark.rs`, which draws the mark and builds the menu. `command/worktrees.rs` has the two new commands.
