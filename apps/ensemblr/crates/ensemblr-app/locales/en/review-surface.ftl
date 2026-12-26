## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = Unified

# Side by side.
review-surface-split = Split

# Why split is off.
review-surface-split-narrow = Split needs 900 px of width. Widen the window or close a panel.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = Wrap long lines

# The hidden characters toggle's tooltip.
review-surface-hidden = Show hidden characters

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = Show the whole file

# The file is viewed.
review-surface-viewed = Viewed

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = View

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = Wrap Lines

# Hidden characters, in the View menu.
review-surface-menu-hidden = Show Hidden Characters

# The whole file, in the View menu.
review-surface-menu-whole = Show Whole File

# A Markdown file's source.
review-surface-source = Source

# A Markdown file's preview.
review-surface-preview = Preview

# A file outside the worktree: read-only.
review-surface-outside = Outside Workspace

# A gap's buttons.
review-surface-gap-up = ↑ 20

# From its bottom.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = Opening…

# Nothing changed in it.
review-surface-no-diff = No changes in this file.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = This picture couldn’t be loaded.

# An empty file.
review-surface-empty-file = This file is empty.

# The composer.
review-surface-composer-placeholder = Leave a comment

# Its send button.
review-surface-post = Comment

# Its cancel button.
review-surface-cancel = Cancel

# While it sends.
review-surface-posting = Posting…

# A comment on the whole file.
review-surface-on-file = On this file

# A thread's actions.
review-surface-resolve = Resolve

# Open it again.
review-surface-reopen = Reopen

# Answer it.
review-surface-reply = Reply

# The reply field, empty.
review-surface-reply-placeholder = Write a reply…

# To the chat.
review-surface-to-chat = Add to chat

# The file's diff, from a thread.
review-surface-open-diff = Open diff

# Gone.
review-surface-delete = Delete

# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = Open on { $forge ->
    [github] GitHub
    [gitlab] GitLab
   *[other] the forge
}

# The row menu's copy items.
review-surface-copy-line = Copy Line

# The whole hunk.
review-surface-copy-hunk = Copy Hunk

# A comment on the line.
review-surface-comment-here = Comment on Line

# Its one action.
review-surface-ask-agent = Ask the agent to resolve

# A dialog that couldn't load: asks again.
review-surface-try-again = Try again

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = Showing the first 20,000 of { $lines } lines; the rest is too big to show here.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = Binary file: { $old } before, { $new } after.

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = Binary file, { $size }.

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = Binary file, { $size }, deleted.

# A binary file's line with no sizes.
review-surface-binary = Binary file.

# A gap's button when one line is hidden.
review-surface-gap-all-one = Show 1 hidden line

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = Show { $lines } hidden lines

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = Reply to your comment

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = Reply to { $author }

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = Resolved by { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = Unmerged: ours on the left, theirs on the right.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = Unmerged: ours first, then theirs.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = Would conflict with the base: this branch on the left, the base on the right.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = Would conflict with the base: this branch first, then the base.
