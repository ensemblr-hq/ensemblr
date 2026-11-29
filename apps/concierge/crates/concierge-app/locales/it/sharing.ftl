## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = Per invitare qualcuno, sposta l’attività fuori dal progetto.

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } ti ha rimosso dall’attività.

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = Il proprietario

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = Avviata da { $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = Tu

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } sta scrivendo…

# The line above the composer while two people type.
sharing-typing-two = { $first } e { $second } stanno scrivendo…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } e altre { $count } persone stanno scrivendo…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = Collaboratori

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = Invita persone dal tuo server di sincronizzazione. Ogni persona esegue i propri messaggi sulla propria macchina, con la propria installazione di Claude Code, Codex o Pi e il relativo account.

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = Nessun altro partecipa a questa attività.

# What the question before removing a Collaborator says follows.
sharing-remove-note = L’attività non si sincronizzerà più con le loro macchine. I dati già ricevuti rimarranno disponibili.

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = Rimuovere { $email }?

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = Rimuovi

# The button that sends an invitation.
sharing-invite = Invita

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = Ha avviato l’attività

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = Le istruzioni o la memoria sono cambiate su due macchine. L’altra versione è conservata accanto a questa.

# What the Publish panel says about who can read a copy.
sharing-publish-note = Chi è autorizzato dal server di sincronizzazione può leggere una copia pubblicata al suo indirizzo. I turni inviati dopo la pubblicazione non compaiono nella copia.

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = Accedi a un server di sincronizzazione dalle impostazioni per pubblicare.

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = Pubblica

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = Questa attività non ha copie pubblicate.

# The title of the question before a copy is unpublished.
sharing-unpublish-title = Ritirare questa copia?

# What that question says follows.
sharing-unpublish-note = L’indirizzo smetterà di funzionare e i file verranno eliminati dal server.

# The button that publishes, while the Task has no copy.
sharing-publish = Pubblica

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = Pubblica di nuovo

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = Pubblicata { $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = Attendi il completamento della richiesta in corso.

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = Copie pubblicate: { $count }

# The Publish panel's heading.
sharing-published-copies = Copie pubblicate

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = Apri le impostazioni dell’account

# The button that copies a Published copy's address.
sharing-copy-address = Copia indirizzo

# The button that opens a Published copy in the browser.
sharing-open = Apri

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = Ritira

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = Cerca un’attività

# What the Share picker says while it reads the selected text.
sharing-picker-reading = Lettura del testo selezionato…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = e altri { $count }

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
    [one] e { $count } altro link
   *[other] e { $count } altri link
}

# The picker's row that starts a new Task.
sharing-picker-new-task = Nuova attività

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = Nessun progetto

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
# Same as English.
sharing-picker-in-project = In { $project }

# The picker's title.
sharing-picker-title = Invia a Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ scegli · Tab cambia il progetto della nuova attività · Invio inserisce nel campo di composizione · Esc annulla

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = Nulla viene inviato finché non premi «Invia».

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = Niente

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
        [one] Un file
       *[other] { $files } file
    }

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
        [one] Un link
       *[other] { $links } link
    }

# The preview's first line when the Share holds only text.
sharing-headline-text = Testo

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
        [one] Un file
       *[other] { $files } file
    } e { $links ->
        [one] un link
       *[other] { $links } link
    }

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
        [one] Un file
       *[other] { $files } file
    } e testo

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
        [one] Un link
       *[other] { $links } link
    } e testo

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
        [one] Un file
       *[other] { $files } file
    }, { $links ->
        [one] un link
       *[other] { $links } link
    } e testo

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
    [one] { $count } file escluso. Questa macchina consente al massimo { $max } file per messaggio.
   *[other] { $count } file esclusi. Questa macchina consente al massimo { $max } file per messaggio.
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
    [one] { $count } link escluso.
   *[other] { $count } link esclusi.
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = Il testo è stato troncato ai primi { $kb } KB.
