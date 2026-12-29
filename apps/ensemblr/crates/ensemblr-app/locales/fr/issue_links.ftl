## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = Ajouter

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = Retirer

# The Linear section when nothing is linked.
issue-links-everything-linear = Le backlog affiche tous les tickets Linear. Les prises en charge n’en prennent aucun.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = Le backlog affiche tous les tickets Kaneo. Les prises en charge n’en prennent aucun.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = Aucun compte Linear n’est connecté.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = Aucun compte Kaneo n’est connecté.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = Depuis `settings.toml`, partagé avec tous ceux qui utilisent ce dépôt. Une modification ici crée votre propre liste { $tracker } et laisse le fichier tel quel.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = Votre propre liste, sur toutes vos machines. `settings.toml` n’est pas utilisé.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = Utiliser settings.toml

# Under a link that no connected account has any more.
issue-links-missing = Introuvable dans les comptes connectés ici. Aucun ticket n’en provient.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = Projet · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = Équipe · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = Projet

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = Équipe

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · { $teams } uniquement

issue-links-count = { $count ->
        [one] { $count } lien
        [many] { $count } liens
       *[other] { $count } liens
    }

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = Projet inconnu

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = Équipe inconnue

# The dialog's search field for Linear.
issue-links-search-linear = Rechercher des équipes et projets Linear

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Rechercher des projets Kaneo

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = Rien ne correspond à votre recherche.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = Aucune équipe ni aucun projet Linear à ajouter.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = Aucun projet Kaneo à ajouter.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = Impossible de lire { $account } : { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = Reconnectez ce compte dans { settings-pane-integrations }.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Seuls les 250 premiers projets Linear sont affichés.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = Le choix fait pour ce dépôt est illisible : aucun ticket n’arrive ici.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = Plusieurs projets Kaneo ont cette clé : aucun ticket n’en provient. Ajoutez celui que vous voulez.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Ajouter une équipe ou un projet Linear

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Ajouter un projet Kaneo

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Utiliser settings.toml pour Linear

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Utiliser settings.toml pour Kaneo

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = Retirer { $name }

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = Retirer { $name }, { $about }

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, déjà ajouté

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = Votre propre liste, pour ce clone seulement. `settings.toml` n’est pas utilisé.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = Partager

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = Partager les liens { $tracker }
issue-links-over-file-here = Votre propre liste, sur cette machine. `settings.toml` n’est pas utilisé.
issue-links-remove-last-title = Retirer le dernier lien ?
issue-links-remove-last-body = Le backlog affichera tous les tickets { $tracker }, et les prises en charge n’en prendront aucun de { $tracker }.
issue-links-open-automations = Ouvrir les automatisations
issue-links-stopped = { $count ->
        [one] { $names } s’est arrêtée, car ses liens de tickets ont changé.
       *[other] { $names } se sont arrêtées, car leurs liens de tickets ont changé.
    }
issue-links-share-tip = Donnez ces liens à tous les clones de ce dépôt. Ils ont été choisis avant qu’il ait un dépôt git distant.
issue-links-file-at = Cette page lit la copie dans `{ $path }`, pas celle d’un espace de travail.
