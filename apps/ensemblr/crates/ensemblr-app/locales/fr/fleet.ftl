## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = Flotte

# The note under the Fleet section's title.
fleet-section-note = Les machines de votre flotte accèdent aux environnements des autres sans identifiants et partagent leurs comptes Linear, Kaneo et Infisical, leurs secrets et les liens de tickets de chaque dépôt. Chaque machine garde sa propre clé.

# Heading of the card describing this computer.
fleet-this-title = Cette machine

# Status when this Machine is in no Fleet.
fleet-not-joined = Dans aucune flotte

# Explains how to join a Fleet.
fleet-not-joined-body = Rejoignez-en une depuis un environnement joint via SSH avec Ajouter à ma flotte. Les deux machines reçoivent une clé et apprennent les adresses l'une de l'autre.

# Status when this Machine is in a Fleet.
fleet-in-fleet = Dans la flotte

# Label before this Machine's key fingerprint.
fleet-fingerprint = Empreinte : { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = Écoute

# Listening choice: every network interface.
fleet-listen-all = Toutes les interfaces

# Listening choice: only chosen addresses.
fleet-listen-chosen = Adresses choisies

# Listening choice: not listening.
fleet-listen-off = Désactivée

# Explains the "Every interface" choice.
fleet-listen-all-note = Toute machine de la flotte peut se connecter, sur n'importe quel réseau où se trouve cette machine.

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = Seules ces adresses acceptent les connexions de la flotte.

# Explains the "Off" choice.
fleet-listen-off-note = Rien ne se connecte ici. Cette machine peut toujours joindre les autres.

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = Aucune adresse pour l'instant. Choisissez-en au moins une, sinon rien n'écoute.

# Label before the addresses this Machine listens on.
fleet-listening-on = À l'écoute sur

# The disclosure that holds the port and the hostnames.
fleet-reach-title = Port et noms d'hôte

# Label of the port field.
# Same as English.
fleet-port = Port

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = Un port est un nombre de 1 à 65535.

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = Par défaut

# Heading of the hostnames list.
fleet-hostnames-title = Noms d'hôte

# Explains what hostnames are for.
fleet-hostnames-note = Des noms que les autres machines peuvent essayer quand une adresse change, comme un nom DNS ou de tailnet.

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = Ajouter

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = Retirer ce nom d'hôte

# Shown when no hostname was added.
fleet-hostnames-none = Aucun nom d'hôte ajouté.

# Heading of the list of Machines in the Fleet.
fleet-members-title = Membres

# Shown when the Fleet has no other Machine.
fleet-members-none = Aucune autre machine pour l'instant.

# Badge on the row that is this Machine; keep it short.
fleet-member-you = Cette machine

# A member's status: it answers.
fleet-member-reachable = Joignable

# A member's status: it doesn't answer.
fleet-member-unreachable = Injoignable

# A member's status while it is being checked.
fleet-member-checking = Vérification

# Label before the name of the Machine that added a member.
fleet-added-by = Ajouté par { $name }

# A member's ⋯ button: its tooltip.
fleet-more = Plus d'actions

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = Ajouter à ma flotte

# Note shown on a Mac before the first add.
fleet-add-mac-note = La première fois, macOS demande s'il faut autoriser les connexions entrantes. Autorisez-les, sinon les autres machines ne pourront pas joindre celle-ci.

# Button label while adding; keep it short.
fleet-adding = Ajout

# Tooltip of "Add to My Fleet".
fleet-add-tip = Les deux machines rejoignent la flotte, et chacune apprend à joindre l'autre.

# Headline when adding failed; a reason may follow.
fleet-add-failed = Impossible de l'ajouter à la flotte.

# Toast after a Machine was removed.
fleet-removed-from-fleet = Retirée de la flotte

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = N'est plus dans cette flotte

# Toast when removing failed.
fleet-remove-failed = Impossible de la retirer de la flotte. Réessayez.

# Toast when saving a Fleet setting failed.
fleet-save-failed = Impossible d'enregistrer. Réessayez.

# Confirm button of the Remove dialog.
fleet-remove-ok = Retirer de la flotte

# Menu item that adds to My Fleet.
fleet-menu-add = Ajouter à ma flotte

# Menu item that opens the Remove dialog.
fleet-menu-remove = Retirer de la flotte…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = Flotte…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = Via votre flotte

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = Via votre flotte, ou { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = Retirer { $name } de la flotte ?

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } ne pourra plus joindre aucun environnement d'ici tant qu'elle n'aura pas rejoint la flotte à nouveau.

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = Elle oublie ce que partage votre flotte dès qu'elle l'apprend.

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = Elle a ajouté { $added }. Ils restent, et la flotte les compte toujours.

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } n'a pas de trousseau capable de conserver sa clé de flotte. Ouvrez Réglages, Intégrations et choisissez { $choice }, puis ajoutez-la à nouveau.

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } n'a pas de trousseau capable de conserver sa clé de flotte. Sur { $machine }, exécutez `ensemblr secrets use-file-store`, puis ajoutez-la à nouveau.

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = Impossible de l'ajouter à la flotte. { $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = Cette machine n'est pas encore dans une flotte.

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = Aucune réponse de { $name } à { $tried }.

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } doit être mise à jour : elle parle la version { $theirs } de la flotte, ce côté la version { $ours }.

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = cette machine doit être mise à jour : elle parle la version { $theirs } de la flotte, ce côté la version { $ours }.

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } a mis trop de temps à répondre.

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = Si { $name } est perdue

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = Elle garde ses copies. Ces étapes les rendent inutilisables.

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = Déconnectez puis reconnectez.

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Remplacez la clé d’API ou fermez la session dans Kaneo.

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Remplacez les secrets client dans Infisical.

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
        [one] { $count } secret partagé
       *[other] { $count } secrets partagés
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
        [one] Remplacez sa valeur à la source.
       *[other] Remplacez leurs valeurs à la source.
    }

fleet-shared-notice = Votre flotte partage désormais les comptes Linear, Kaneo et Infisical, les secrets et les liens de tickets de chaque dépôt. Les secrets qui différaient d’une machine à l’autre restent sur chacune, marqués « Uniquement sur cette machine ».
