## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = Verschieben Sie die Aufgabe aus ihrem Projekt, um jemanden einzuladen.

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } hat Sie aus dieser Aufgabe entfernt.

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = Der Eigentümer

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = Gestartet von { $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = Sie

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } tippt…

# The line above the composer while two people type.
sharing-typing-two = { $first } und { $second } tippen…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } und { $count } weitere tippen…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = Mitwirkende

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = Laden Sie Personen auf Ihrem Sync-Server ein. Jede ihrer Nachrichten läuft auf ihrem eigenen Rechner, mit ihrer eigenen Installation von Claude Code, Codex oder Pi und deren Anmeldung.

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = Noch niemand sonst ist in dieser Aufgabe.

# What the question before removing a Collaborator says follows.
sharing-remove-note = Die Aufgabe erreicht deren Rechner nicht mehr. Was sie schon erhalten haben, bleibt dort.

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = { $email } entfernen?

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = Entfernen

# The button that sends an invitation.
sharing-invite = Einladen

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = Hat die Aufgabe gestartet

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = Anweisungen oder Gedächtnis wurden auf zwei Rechnern geändert. Die andere Version bleibt daneben erhalten.

# What the Publish panel says about who can read a copy.
sharing-publish-note = Alle, die der Sync-Server zulässt, können eine veröffentlichte Kopie unter ihrer Adresse lesen. Später gesendete Turns erscheinen darin nicht.

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = Melden Sie sich in den Einstellungen bei einem Sync-Server an, um zu veröffentlichen.

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = Veröffentlichen

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = Diese Aufgabe hat keine veröffentlichten Kopien.

# The title of the question before a copy is unpublished.
sharing-unpublish-title = Diese Kopie zurückziehen?

# What that question says follows.
sharing-unpublish-note = Ihre Adresse funktioniert nicht mehr, und ihre Dateien werden vom Server gelöscht.

# The button that publishes, while the Task has no copy.
sharing-publish = Veröffentlichen

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = Erneut veröffentlichen

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = Veröffentlicht { $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = Warten Sie, bis die laufende Anfrage fertig ist.

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = Veröffentlicht: { $count }

# The Publish panel's heading.
sharing-published-copies = Veröffentlichte Kopien

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = Kontoeinstellungen öffnen

# The button that copies a Published copy's address.
sharing-copy-address = Adresse kopieren

# The button that opens a Published copy in the browser.
sharing-open = Öffnen

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = Zurückziehen

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = Aufgabe suchen

# What the Share picker says while it reads the selected text.
sharing-picker-reading = Ausgewählter Text wird gelesen…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = und { $count } weitere

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
    [one] und { $count } weiterer Link
   *[other] und { $count } weitere Links
}

# The picker's row that starts a new Task.
sharing-picker-new-task = Neue Aufgabe

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = Kein Projekt

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
# Same as English.
sharing-picker-in-project = In { $project }

# The picker's title.
sharing-picker-title = An Concierge senden

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ wählen · Tab wechselt das Projekt einer neuen Aufgabe · Enter legt es ins Eingabefeld · Esc bricht ab

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = Nichts wird gesendet, bevor Sie auf Senden drücken.

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = Nichts

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
        [one] Eine Datei
       *[other] { $files } Dateien
    }

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
        [one] Ein Link
       *[other] { $links } Links
    }

# The preview's first line when the Share holds only text.
# Same as English.
sharing-headline-text = Text

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
        [one] Eine Datei
       *[other] { $files } Dateien
    } und { $links ->
        [one] ein Link
       *[other] { $links } Links
    }

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
        [one] Eine Datei
       *[other] { $files } Dateien
    } und Text

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
        [one] Ein Link
       *[other] { $links } Links
    } und Text

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
        [one] Eine Datei
       *[other] { $files } Dateien
    }, { $links ->
        [one] ein Link
       *[other] { $links } Links
    } und Text

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
    [one] { $count } Datei wurde weggelassen: Eine Nachricht nimmt auf diesem Rechner höchstens { $max } Dateien auf.
   *[other] { $count } Dateien wurden weggelassen: Eine Nachricht nimmt auf diesem Rechner höchstens { $max } Dateien auf.
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
    [one] { $count } Link wurde weggelassen.
   *[other] { $count } Links wurden weggelassen.
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = Der Text wurde auf die ersten { $kb } KB gekürzt.
