## Sharing a Task: Collaborators, Conflict copies, Published copies and the Share picker.

# Why Invite is off for a Task in a Project.
sharing-in-a-project = Para invitar a alguien, mueve la tarea fuera de su proyecto.

# What the Collaborators panel says to a Collaborator the starter removed. $owner is the starter's address.
sharing-removed-line = { $owner } te quitó de esta tarea.

# The owner's name in that sentence when the Task doesn't say who started it.
sharing-the-owner = El propietario

# What the Collaborators panel says to a Collaborator. $owner is the starter's address.
sharing-started-by = Iniciada por { $owner }

# The label above the user's own message in a shared Task.
sharing-sender-you = Tú

# The line above the composer while one person in another Account types. $name is their address.
sharing-typing-one = { $name } está escribiendo…

# The line above the composer while two people type.
sharing-typing-two = { $first } y { $second } están escribiendo…

# The line above the composer while more than two people type. $first is one address, $count how many others.
sharing-typing-many = { $first } y { $count } más están escribiendo…

# The Collaborators button's tooltip and the panel's heading.
sharing-collaborators = Colaboradores

# What the panel says to the Account that started the Task. Claude Code, Codex and Pi are product names.
sharing-owner-note = Invita a personas de tu servidor de sincronización. Cada mensaje se ejecuta en el equipo de quien lo envía, con su instalación de Claude Code, Codex o Pi y su propia sesión.

# What the panel says where the Collaborators would be, with none yet.
sharing-no-collaborators = Aún no hay nadie más en esta tarea.

# What the question before removing a Collaborator says follows.
sharing-remove-note = La tarea deja de sincronizarse con sus equipos. Lo que ya recibieron se queda allí.

# The title of the question before removing a Collaborator. $email is their address.
sharing-remove-title = ¿Quitar a { $email }?

# The button beside an address that removes that Collaborator, and the confirm button of that question.
sharing-remove = Quitar

# The button that sends an invitation.
sharing-invite = Invitar

# The label beside the Task's starter in the Collaborators panel. Keep it short.
sharing-started-the-task = Inició la tarea

# What the badge says a Conflict copy is. A Conflict copy is the other version kept when two Machines changed the same file.
sharing-conflicts-message = Las instrucciones o la memoria cambiaron en dos equipos. La otra versión se conserva junto a esta.

# What the Publish panel says about who can read a copy.
sharing-publish-note = Quien tenga acceso al servidor de sincronización puede leer una copia publicada en su dirección. Los turnos que envíes más adelante quedan fuera de la copia.

# Why the Publish button is off while this Machine has no Account.
sharing-publish-sign-in-first = Para publicar, inicia sesión en un servidor de sincronización desde la configuración.

# What the Publish button's tooltip says while it can be used.
sharing-publish-tooltip = Publicar

# What the panel says where the copies would be, with none yet.
sharing-publish-no-copies = Esta tarea no tiene copias publicadas.

# The title of the question before a copy is unpublished.
sharing-unpublish-title = ¿Retirar esta copia publicada?

# What that question says follows.
sharing-unpublish-note = Su dirección dejará de funcionar y sus archivos se eliminarán del servidor.

# The button that publishes, while the Task has no copy.
sharing-publish = Publicar

# The button that publishes once the Task has a copy; it makes a new copy at a new address.
sharing-publish-again = Publicar de nuevo

# When a copy was published. $when is a relative time such as "5 minutes ago".
sharing-published-line = Se publicó { $when }

# What the panel says when a request arrives while another still runs.
sharing-publish-still-running = Espera a que termine la solicitud en curso.

# The Publish header button's label once the Task has copies. $count is how many.
sharing-published-count = Copias publicadas: { $count }

# The Publish panel's heading.
sharing-published-copies = Copias publicadas

# The button that opens the Account settings, shown in place of Publish while signed out.
sharing-open-account-settings = Abrir la configuración de la cuenta

# The button that copies a Published copy's address.
sharing-copy-address = Copiar dirección

# The button that opens a Published copy in the browser.
sharing-open = Abrir

# The button that unpublishes a copy, and the confirm button of that question.
sharing-unpublish = Retirar publicación

# The search field's placeholder in the Share picker.
sharing-picker-find-a-task = Buscar una tarea

# What the Share picker says while it reads the selected text.
sharing-picker-reading = Leyendo el texto seleccionado…

# After the files the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-files = y { $count } más

# After the links the preview shows, how many more there are. $count is at least 1.
sharing-picker-more-links = { $count ->
    [one] y { $count } enlace más
   *[other] y { $count } enlaces más
}

# The picker's row that starts a new Task.
sharing-picker-new-task = Nueva tarea

# The new Task row, when the picker has chosen no Project.
sharing-picker-no-project = Sin proyecto

# The new Task row, naming the Project the Task goes in. $project is the Project's name.
sharing-picker-in-project = En { $project }

# The picker's title.
sharing-picker-title = Enviar a Concierge

# What the keys at the foot of the picker do. Tab, Enter, Esc and the arrows are key names.
sharing-picker-hint = ↑↓ eligen · Tab cambia el proyecto de una tarea nueva · Enter lo agrega al editor de mensajes · Esc cancela

# The line under the keys at the foot of the picker.
sharing-picker-nothing-sent = No se envía nada hasta que pulses «Enviar».

# The preview's first line when the Share holds nothing.
sharing-headline-nothing = Nada

# The preview's first line when the Share holds only files. $files is how many.
sharing-headline-files = { $files ->
        [one] Un archivo
       *[other] { $files } archivos
    }

# The preview's first line when the Share holds only links. $links is how many.
sharing-headline-links = { $links ->
        [one] Un enlace
       *[other] { $links } enlaces
    }

# The preview's first line when the Share holds only text.
sharing-headline-text = Texto

# The preview's first line when the Share holds files and links, such as "A file and a link".
sharing-headline-files-links = { $files ->
        [one] Un archivo
       *[other] { $files } archivos
    } y { $links ->
        [one] un enlace
       *[other] { $links } enlaces
    }

# The preview's first line when the Share holds files and text, such as "2 files and text".
sharing-headline-files-text = { $files ->
        [one] Un archivo
       *[other] { $files } archivos
    } y texto

# The preview's first line when the Share holds links and text, such as "A link and text".
sharing-headline-links-text = { $links ->
        [one] Un enlace
       *[other] { $links } enlaces
    } y texto

# The preview's first line when the Share holds files, links and text, such as "2 files, 3 links and text".
sharing-headline-all = { $files ->
        [one] Un archivo
       *[other] { $files } archivos
    }, { $links ->
        [one] un enlace
       *[other] { $links } enlaces
    } y texto

# What the preview says when files were left out. $count is how many, $max the most a message takes.
sharing-left-out-files = { $count ->
    [one] Se omitió { $count } archivo. Un mensaje admite hasta { $max } archivos en este equipo.
   *[other] Se omitieron { $count } archivos. Un mensaje admite hasta { $max } archivos en este equipo.
}

# What the preview says when links were left out. $count is how many.
sharing-left-out-links = { $count ->
    [one] Se omitió { $count } enlace.
   *[other] Se omitieron { $count } enlaces.
}

# What the preview says when the shared text was cut. $kb is the size kept, in kilobytes.
sharing-left-out-text = El texto se limitó a sus primeros { $kb } KB.
