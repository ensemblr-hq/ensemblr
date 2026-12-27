## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Añadir

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Quitar

# The Linear section when nothing is linked.
issue-links-everything-linear = Todas las incidencias de cada cuenta de Linear conectada.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = Todas las incidencias de cada cuenta de Kaneo conectada.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = No hay ninguna cuenta de Linear conectada.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = No hay ninguna cuenta de Kaneo conectada.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = Del `settings.toml` de este repositorio.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = Tu propia elección, en lugar del `settings.toml` de este repositorio.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = Usar settings.toml

# Under both sections, when this Machine is in a Fleet: every Machine of it has the same links.
issue-links-shared = Se comparte con tu flota.

# Under both sections, in a Fleet, for a repository with no git remote.
issue-links-only-here = Este repositorio no tiene remoto, así que sus vínculos se quedan en este equipo.

# Under a link that no connected account has any more.
issue-links-missing = No está en las cuentas conectadas aquí. No aporta ninguna incidencia.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Proyecto · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = Equipo · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Proyecto

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = Equipo

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · solo { $teams }

issue-links-count = { $count ->
        [one] { $count } vínculo
        [many] { $count } vínculos
       *[other] { $count } vínculos
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Proyecto desconocido

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Equipo desconocido

# The dialog's search field for Linear.
issue-links-search-linear = Buscar equipos y proyectos de Linear

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Buscar proyectos de Kaneo

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Nada coincide con tu búsqueda.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = No hay equipos ni proyectos de Linear que añadir.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = No hay proyectos de Kaneo que añadir.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = No se pudo leer { $account }: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Vuelve a conectarla en { settings-pane-integrations }.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Solo se muestran los primeros 250 proyectos de Linear.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = No se puede leer lo que se eligió para este repositorio, así que aquí no recibe incidencias.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Varios proyectos de Kaneo tienen esta clave, así que no aporta ninguna incidencia. Añade el que quieras.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Añadir un equipo o proyecto de Linear

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Añadir un proyecto de Kaneo

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Usar settings.toml para Linear

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Usar settings.toml para Kaneo

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = Quitar { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = Quitar { $name }, { $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, ya añadido

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Solo este clon usa estos vínculos. Se eligieron antes de que el repositorio tuviera un remoto.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Compartir

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = Compartir los vínculos de { $tracker }
