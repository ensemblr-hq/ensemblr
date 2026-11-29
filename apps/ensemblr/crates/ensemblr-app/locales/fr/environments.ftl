## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = Les ordinateurs sur lesquels Ensemblr travaille. Chacun exécute sa propre copie d'Ensemblr.
# The own Environment, on a Mac.
environments-this-machine-mac = Ce Mac
# The own Environment, on Linux.
environments-this-machine-other = Cet ordinateur
# The section holding the list.
environments-list-title = Vos ordinateurs
# The pane's add button.
environments-add = Ajouter un environnement…
# Its tooltip.
environments-add-tip = Se connecter à un autre ordinateur via SSH
# What the own Environment's route says.
environments-route-own = Sur cet ordinateur
# A fact value when nothing is known yet.
environments-unknown = Pas encore connu
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = Se reconnecter
# The row's ⋯ button: its tooltip.
environments-more = Plus d'actions
# The ⋯ menu: show the log.
environments-show-log = Afficher le journal
# Hide it.
environments-hide-log = Masquer le journal
# Edit the entry.
environments-edit = Modifier…
# Remove the entry.
environments-remove = Retirer…
# Nothing in the log yet.
environments-log-empty = Ensemblr n'a encore rien écrit dans le journal de cet ordinateur.
# The empty list, under the own row.
environments-none-added = Aucun autre ordinateur pour l'instant. Ajoutez-en un pour y exécuter des agents, puis travaillez dessus d'ici.
# What it explains.
environments-remove-body = Ensemblr cesse de s'y connecter. Rien ne change sur cet ordinateur : ses espaces de travail et ses sessions restent où ils sont, et vous pouvez le rajouter.
# Its button.
environments-remove-ok = Retirer
# The Cancel button.
environments-cancel = Annuler
# How an Environment stands, as the chip says.
environments-state-ready = Connecté
# Connecting.
environments-state-connecting = Connexion
# Can't be reached.
environments-state-unreachable = Injoignable
# Needs an update.
environments-state-update = Mise à jour requise
# Its title.
environments-add-title = Ajouter un environnement
# Its title while editing.
environments-edit-title = Modifier l'environnement
# What it is.
environments-add-body = Ensemblr se connecte avec votre propre configuration SSH, donc un hôte de votre ~/.ssh/config fonctionne tel quel. Ensemblr doit être installé sur cet ordinateur.
# Field label.
environments-field-host = Hôte
# Its placeholder.
environments-field-host-placeholder = build-box ou build.example.com
# Field label.
environments-field-user = Utilisateur
# Field label.
# Same as English.
environments-field-port = Port
# Placeholder.
environments-field-optional = Facultatif
# Field label.
environments-field-key = Fichier de clé
# The key file's picker.
environments-key-choose = Choisir
# No key file.
environments-key-none = Utiliser la clé par défaut ou l'agent SSH
# The Advanced disclosure.
environments-advanced = Avancé
# The remote command.
environments-field-command = Commande distante
# Its note.
environments-field-command-note = Laissez vide pour qu'Ensemblr se trouve tout seul sur cet ordinateur.
# The connect button.
environments-connect = Se connecter
# While dialing.
environments-connecting = Connexion…
# After a successful connection: the save button.
environments-save = Ajouter
# Save after editing.
environments-save-edit = Enregistrer
# Try again after a failure.
environments-try-again = Réessayer
# The failure's title.
environments-failed = Impossible de se connecter
# What a form problem says.
environments-problem-host = Saisissez un nom d'hôte ou une adresse.
# A host that ssh would read as an option.
environments-problem-host-dash = Un hôte ne peut pas commencer par un tiret.
# A bad port.
environments-problem-port = Le port est un nombre de 1 à 65535.
# A user that ssh would read as an option.
environments-problem-user = Un utilisateur ne peut pas commencer par un tiret.
# Their note.
environments-secret-note = Ensemblr le transmet à ssh et ne garde rien sauf si vous le demandez. Ensemblr n'envoie rien à l'autre ordinateur.
# The remember switch.
environments-remember = Mémoriser dans le trousseau
# The field's placeholder.
environments-secret-placeholder = Mot de passe
# The passphrase's.
environments-passphrase-placeholder = Phrase secrète
# Submit.
environments-submit = Continuer
# A new host's title.
environments-host-key-title = Faire confiance à cet ordinateur ?
# What it says above ssh's text.
environments-host-key-body = Vous ne vous êtes jamais connecté à cet ordinateur. Vérifiez que l'empreinte est bien celle attendue.
# Its button.
environments-host-key-ok = Se connecter
# Other questions.
environments-other-title = ssh demande
# Their field.
environments-other-placeholder = Réponse
# The mismatch screen's title.
environments-mismatch-title = Les versions ne correspondent pas
# Its action.
environments-mismatch-retry = Vérifier à nouveau
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = Choisir l'ordinateur dont ce sont les réglages
# A greyed switcher entry's tip.
environments-switch-offline = Non connecté
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = Copier ces réglages vers un autre ordinateur
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = Saisissez le chemin sur cet ordinateur : ce sélecteur ne parcourt que celui-ci.
# The Environments section of the sidebar.
environments-section = Environnements
# A greyed row's line.
environments-cant-reach = Injoignable
# Its click.
environments-retry-now = Réessayer maintenant

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
# Same as English.
environments-details-version = Version { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = Ce qu'a dit ssh
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count ->
    [one] { $count } adresse
   *[other] { $count } adresses
}
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = Retirer { $name } ?
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = Même environnement que { $of }
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = Connecté à { $machine }, qui exécute Ensemblr { $version }.
# A password prompt's title. `$host` is the computer asking.
environments-password-title = Mot de passe pour { $host }
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = Phrase secrète pour { $file }

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } exécute un Ensemblr plus ancien. Mettez Ensemblr à jour là-bas.
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = Cette app est plus ancienne que l'Ensemblr de { $machine }. Mettez cette app à jour.
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } exécute une autre version d'Ensemblr. Mettez à jour la plus ancienne.

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = L'Ensemblr de { $machine } est plus ancien que cette app. Mettez Ensemblr à jour là-bas.
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } exécute le canal { $theirs } d'Ensemblr et cette app est en { $ours }. Chaque canal ne joint que le sien.
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh n'a pas pu joindre { $machine }.
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr n'a pas pu démarrer sur { $machine }.
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = Rien ne répond sur { $machine }.

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = Lecture des réglages de { $machine }…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = { $machine } est injoignable. Ses réglages s'afficheront ici une fois connecté.

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = Une autre machine
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = Utiliser la clé par défaut
