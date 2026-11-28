## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = Move the Task out of its Project to invite anyone.

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } removed you from this Task.

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = The owner

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = Started by { $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = You

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } is typing…

# The line above the composer while two people type.
sharing-typing-two = { $first } and { $second } are typing…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } and { $count } others are typing…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = Collaborators

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = Invite people on your Sync server. Each of their messages runs on their own Machine, with their own install of Claude Code, Codex or Pi and its sign-in.

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = Nobody else is in this Task yet.

# What the question before removing a Collaborator says follows.
sharing-remove-note = The Task stops reaching their Machines. What they already received stays there.

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = Remove { $email }?

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = Remove

# The button that sends an invitation.
sharing-invite = Invite

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = Started the Task

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = Instructions or Memory changed on two Machines. The other version is kept beside it.

# What the Publish panel says about who can read a copy.
sharing-publish-note = Anyone the Sync server allows can read a Published copy at its address. Turns you send later don't appear in it.

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = Sign in to a Sync server in Settings to publish.

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = Publish

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = This Task has no Published copies.

# The title of the question before a copy is unpublished.
sharing-unpublish-title = Unpublish this copy?

# What that question says follows.
sharing-unpublish-note = Its address stops working, and its files are deleted from the server.

# The button that publishes, while the Task has no copy.
sharing-publish = Publish

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = Publish again

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = Published { $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = Wait for the request in progress to finish.

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = Published { $count }

# The Publish panel's heading.
sharing-published-copies = Published copies

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = Open Account settings

# The button that copies a Published copy's address.
sharing-copy-address = Copy address

# The button that opens a Published copy in the browser.
sharing-open = Open

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = Unpublish

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = Find a Task

# What the Share picker says while it reads the selected text.
sharing-picker-reading = Reading the selected text…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = and { $count } more

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
    [one] and { $count } more link
   *[other] and { $count } more links
}

# The picker's row that starts a new Task.
sharing-picker-new-task = New Task

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = No Project

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = In { $project }

# The picker's title.
sharing-picker-title = Send to Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ choose · Tab changes a new Task's Project · Enter puts it in the Composer · Esc cancels

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = Nothing is sent until you press Send.

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = Nothing

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
        [one] A file
       *[other] { $files } files
    }

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
        [one] A link
       *[other] { $links } links
    }

# The preview's first line when the Share holds only text.
sharing-headline-text = Text

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
        [one] A file
       *[other] { $files } files
    } and { $links ->
        [one] a link
       *[other] { $links } links
    }

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
        [one] A file
       *[other] { $files } files
    } and text

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
        [one] A link
       *[other] { $links } links
    } and text

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
        [one] A file
       *[other] { $files } files
    }, { $links ->
        [one] a link
       *[other] { $links } links
    } and text

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
    [one] { $count } file was left out: a message takes { $max } files on this machine at most.
   *[other] { $count } files were left out: a message takes { $max } files on this machine at most.
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
    [one] { $count } link was left out.
   *[other] { $count } links were left out.
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = The text was cut to its first { $kb } KB.
