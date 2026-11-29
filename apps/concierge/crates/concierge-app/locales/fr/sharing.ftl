## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = Sortez la tâche de son projet pour inviter quelqu’un.

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } vous a retiré de cette tâche.

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = Le propriétaire

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = Lancée par { $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = Vous

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } écrit…

# The line above the composer while two people type.
sharing-typing-two = { $first } et { $second } écrivent…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } et { $count } autres écrivent…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = Collaborateurs

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = Invitez des personnes de votre serveur de synchronisation. Chacun de leurs messages s’exécute sur leur propre machine, avec leur propre installation de Claude Code, Codex ou Pi et leur connexion.

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = Personne d’autre n’est encore dans cette tâche.

# What the question before removing a Collaborator says follows.
sharing-remove-note = La tâche cesse d’atteindre leurs machines. Ce qu’ils ont déjà reçu y reste.

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = Retirer { $email } ?

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = Retirer

# The button that sends an invitation.
sharing-invite = Inviter

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = A lancé la tâche

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = Les instructions ou la mémoire ont changé sur deux machines. L’autre version est conservée à côté.

# What the Publish panel says about who can read a copy.
sharing-publish-note = Toute personne autorisée par le serveur de synchronisation peut lire une copie publiée à son adresse. Les tours que vous enverrez plus tard n’y figurent pas.

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = Connectez-vous à un serveur de synchronisation dans les réglages pour publier.

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = Publier

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = Cette tâche n’a aucune copie publiée.

# The title of the question before a copy is unpublished.
sharing-unpublish-title = Dépublier cette copie ?

# What that question says follows.
sharing-unpublish-note = Son adresse cesse de fonctionner et ses fichiers sont supprimés du serveur.

# The button that publishes, while the Task has no copy.
sharing-publish = Publier

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = Publier de nouveau

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = Publiée { $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = Attendez la fin de la requête en cours.

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = Publiées : { $count }

# The Publish panel's heading.
sharing-published-copies = Copies publiées

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = Ouvrir les réglages du compte

# The button that copies a Published copy's address.
sharing-copy-address = Copier l’adresse

# The button that opens a Published copy in the browser.
sharing-open = Ouvrir

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = Dépublier

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = Trouver une tâche

# What the Share picker says while it reads the selected text.
sharing-picker-reading = Lecture du texte sélectionné…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = et { $count } de plus

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
    [one] et { $count } lien de plus
   *[other] et { $count } liens de plus
}

# The picker's row that starts a new Task.
sharing-picker-new-task = Nouvelle tâche

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = Aucun projet

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = Dans { $project }

# The picker's title.
sharing-picker-title = Envoyer à Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ choisir · Tab change le projet d’une nouvelle tâche · Entrée le place dans la zone de saisie · Échap annule

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = Rien n’est envoyé avant que vous n’appuyiez sur Envoyer.

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = Rien

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
        [one] Un fichier
       *[other] { $files } fichiers
    }

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
        [one] Un lien
       *[other] { $links } liens
    }

# The preview's first line when the Share holds only text.
sharing-headline-text = Texte

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
        [one] Un fichier
       *[other] { $files } fichiers
    } et { $links ->
        [one] un lien
       *[other] { $links } liens
    }

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
        [one] Un fichier
       *[other] { $files } fichiers
    } et du texte

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
        [one] Un lien
       *[other] { $links } liens
    } et du texte

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
        [one] Un fichier
       *[other] { $files } fichiers
    }, { $links ->
        [one] un lien
       *[other] { $links } liens
    } et du texte

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
    [one] { $count } fichier a été écarté : un message accepte { $max } fichiers au plus sur cette machine.
   *[other] { $count } fichiers ont été écartés : un message accepte { $max } fichiers au plus sur cette machine.
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
    [one] { $count } lien a été écarté.
   *[other] { $count } liens ont été écartés.
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = Seuls les { $kb } premiers Ko du texte ont été conservés.
