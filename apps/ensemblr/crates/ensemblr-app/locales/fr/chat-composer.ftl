## The composer: placeholders, the send key hint, the tray, the queue, the popups, the model picker and the context gauge.

# The empty field, in a draft tab and a Session's alike.
# $forge is github, gitlab or other; the field names the Project's own request kind.
chat-composer-placeholder = { $forge ->
    [github] Écrivez à l'agent. @ fichier ou discussion, # pour joindre un ticket ou une pull request, / commandes, ! shell
    [gitlab] Écrivez à l'agent. @ fichier ou discussion, # pour joindre un ticket ou une demande de fusion, / commandes, ! shell
   *[other] Écrivez à l'agent. @ fichier ou discussion, # pour joindre un ticket, une pull request ou une demande de fusion, / commandes, ! shell
}

# The line in the box while the draft is a `!` shell command.
chat-composer-shell-cue = S'exécute dans un nouveau terminal du dock. L'agent le surveille.

# Send's tooltip while the draft is a `!` shell command.
chat-composer-run-in-dock = Exécuter dans le dock

# Send with a `!` and no command after it.
chat-composer-shell-empty = Saisissez une commande après le !, puis envoyez.

# The composer's accessible name.
# Same as English.
chat-composer-field = Message

# The Send button.
chat-composer-send = Envoyer

# The Stop button.
chat-composer-stop = Arrêter

# Stop's tooltip.
chat-composer-stop-tooltip = Arrêter le tour

# The attach button's tooltip.
chat-composer-attach = Joindre des fichiers

# A tray item's remove button.
chat-composer-remove = Retirer

# An attachment chip's tooltip while the daemon stores it.
chat-composer-still-attaching = S'ouvrira une fois joint

# The opened tray's way back to two rows.
chat-composer-fewer-attachments = Afficher moins

# The tooltip on the problem strip's close button.
chat-composer-dismiss = Ignorer

# A token's mark while the daemon stores it.
chat-composer-storing = Ajout en cours…

# The `#` popup with neither Linear nor GitHub to ask.
chat-composer-no-tracker = Aucun tracker de tickets connecté

# The `#` popup when no issue or pull request matches.
chat-composer-no-issues = Aucun ticket, pull request ni demande de fusion ne correspond

# The `#` popup while the daemon looks for issues and pull requests.
chat-composer-listing-issues = Recherche de tickets, de pull request et de demandes de fusion…

# The `/` popup when what was typed matches none.
chat-composer-no-commands = Aucune commande slash ne correspond

# The `/` popup when the agent listed none to match.
chat-composer-none-listed = Cet agent n'a listé aucune commande slash

# The `/` popup while the daemon looks up the agent's commands.
chat-composer-listing-commands = Recherche de commandes slash…

# The `@` popup with nothing to list.
chat-composer-no-files = Aucun fichier ne correspond

# The `@` popup when the search failed.
chat-composer-search-failed = Impossible de rechercher les fichiers

# The `@` popup while the index is still being built and nothing matched yet.
chat-composer-indexing-none = Indexation des fichiers : aucun résultat pour l'instant

# The `@` popup while the index is still being built.
chat-composer-indexing = Indexation en cours : d'autres fichiers peuvent correspondre

# The `@` popup past the index's cap.
chat-composer-capped = Seule une partie de ce worktree est indexée

# Why something couldn't go to the daemon.
chat-composer-not-connected = Non connecté au daemon, rien n'a été envoyé.

# Send while an attachment is still on its way.
chat-composer-still-storing = Attendez la fin de l'ajout des pièces jointes, puis envoyez.

# A file on this computer that couldn't be read to send to another one.
chat-composer-unreadable = Impossible de lire ce fichier pour l'envoyer.

# A folder dropped on a chat whose Workspace is on another computer.
chat-composer-folder-remote = Un dossier de cet ordinateur ne peut pas être envoyé vers un espace de travail situé sur un autre. Joignez des fichiers ou choisissez un dossier sur cet autre ordinateur.

# A pasted picture that couldn't be kept.
chat-composer-picture-unkept = Impossible de conserver l'image collée.
# An attachment refused while its Workspace moves to another Environment.
chat-composer-switching = Impossible de joindre quoi que ce soit pendant que l'espace de travail change d'environnement. Réessayez une fois le changement terminé.

# Edit on a queued message that has already left the queue.
chat-composer-queued-gone = Ce message a déjà quitté la file. Votre brouillon reste inchangé.

# A message refused because the Workspace blocks follow-ups.
chat-composer-blocked = Un tour est en cours et les messages de suivi attendent sa fin. Renvoyez-le ensuite, ou utilisez Envoyer maintenant.

# Retry or Edit prompt on a turn whose prompt the window no longer holds.
chat-composer-prompt-gone = Le prompt de ce tour n'est pas chargé. Remontez jusqu'à lui et réessayez.

# The Continue recovery button label.
chat-composer-continue = Continuer

# The strip's word on a queue a stop or a failure held.
chat-composer-parked = En attente : le tour s'est arrêté. Reprendre les envoie dans l'ordre.

# Resume.
chat-composer-resume = Reprendre

# A queued message's buttons.
chat-composer-edit-queued = Modifier

# Send a queued message at once, out of its turn.
chat-composer-send-queued-now = Envoyer maintenant

# A queued message's grip.
chat-composer-drag-queued = Glisser pour réordonner

# The model picker's button when the tab runs on the Harness's default.
chat-composer-default-model = Modèle par défaut

# The model picker's accessible name.
chat-composer-pick-model = Choisir un modèle

# The catalogue not there yet.
chat-composer-no-models = Les modèles se chargent dès que le daemon répond

# The gauge's popover title.
chat-composer-context = Fenêtre de contexte

# The gauge of a window that was never measured.
chat-composer-not-measured = Pas encore mesurée

# Before an empty chat's suggested summaries of the Workspace's earlier chats.
chat-composer-earlier-chats = Discussions précédentes

# An attachment chip's tooltip: what a click on it opens. $name is the attachment.
chat-composer-open-attachment = Ouvrir { $name }
# A folder chip's tooltip: a click shows it in the file manager.
chat-composer-reveal-attachment = Afficher { $name } dans le gestionnaire de fichiers
# A Linear issue chip's tooltip: a click opens it in the Issues view.
chat-composer-open-in-linear = Ouvrir { $name } dans Linear
# A GitHub issue or pull request chip's tooltip.
chat-composer-open-in-browser = Ouvrir { $name } dans le navigateur
# A Session chip's tooltip: a click brings its tab to the front.
chat-composer-show-chat = Aller à { $name }
# A terminal chip's tooltip: a click shows it in the Dock.
chat-composer-show-terminal = Afficher { $name } dans le dock
# The tray's count of the cards past its two rows; keep it short.
chat-composer-more-attachments = +{ $count } de plus
# A `#` row's tag for an issue that is closed. $forge is github, gitlab or other; GitHub and GitLab are product names.
chat-composer-issue-closed-tag = { $forge ->
    [github] Ticket GitHub fermé
    [gitlab] Ticket GitLab fermé
   *[other] Ticket fermé
}

# A `#` row's tag for a Linear issue when its organization has no name; Linear is a product name.
# Same as English.
chat-composer-linear = Linear
# A `#` row's tag for a Linear issue: its organization, a dot and its state as its team names it.
# Same as English.
chat-composer-linear-tag = { $organization } · { $state }
# A `#` row's tag for a pull request, which says its state in words as its mark does in shape.
# Same as English.
chat-composer-pull-request = { $forge ->
    [gitlab] Demande de fusion
   *[other] Pull request
}
chat-composer-pull-request-draft = { $forge ->
    [gitlab] Demande de fusion en brouillon
   *[other] Pull request en brouillon
}
chat-composer-pull-request-merged = { $forge ->
    [gitlab] Demande de fusion fusionnée
   *[other] Pull request fusionnée
}
chat-composer-pull-request-closed = { $forge ->
    [gitlab] Demande de fusion fermée
   *[other] Pull request fermée
}
# An `@` row's tag for another Session: what it is in its delegation tree, and whether its tab is closed.
chat-composer-tag-chat = Discussion
chat-composer-tag-chat-closed = Discussion fermée
# Same as English.
chat-composer-tag-manager = Manager
chat-composer-tag-manager-closed = Manager fermé
chat-composer-tag-leaf = Feuille
chat-composer-tag-leaf-closed = Feuille fermée

# The queue's strip, over its messages. $count is how many.
chat-composer-queued = { $count ->
    [one] { $count } message en attente
   *[other] { $count } messages en attente
}
# Why another Harness's model is disabled once a Session has sent. $model is the model.
chat-composer-other-harness = Démarrez une nouvelle discussion pour utiliser { $model }

# A thinking level's name.
chat-composer-level-low = Faible
chat-composer-level-medium = Moyen
chat-composer-level-high = Élevé
chat-composer-level-xhigh = Très élevé
chat-composer-level-max = Maximum

# The send key's hint when Enter sends.
chat-composer-send-hint-enter = ↵ envoyer · ⇧↵ nouvelle ligne
# The send key's hint when the secondary key sends. $key is the key glyph, ⌘↵ or Ctrl+↵.
chat-composer-send-hint-mod-enter = { $key } envoyer · ↵ nouvelle ligne

# Send's tooltip when a plain click starts a turn.
chat-composer-send-does-start = Envoyer
# Send's tooltip when a plain click steers the running turn.
chat-composer-send-does-steer = Envoyer dans le tour en cours. Mettre en file avec ⌥↵
# Send's tooltip when a plain click queues the message.
chat-composer-send-does-queue = Mettre en file pour après ce tour. Envoyer maintenant avec ⌘⇧↵
# Send's tooltip when follow-ups wait for the turn.
chat-composer-send-does-refuse = Les messages de suivi attendent la fin du tour. Envoyer maintenant avec ⌘⇧↵

# Tokens used of the window's, in the gauge's popover. $used and $window are formatted counts.
chat-composer-tokens = { $used } sur { $window }
# The share used, as the gauge's button shows it; keep it short.
chat-composer-percent = { $percent } %
# The share used, in the gauge's popover.
chat-composer-percent-used = { $percent } % utilisés
# The gauge's tooltip and accessible name when the window was never measured.
chat-composer-gauge-unmeasured = Fenêtre de contexte : pas encore mesurée
# The gauge's tooltip and accessible name. $percent is the share used.
chat-composer-gauge = Fenêtre de contexte : { $percent } % utilisés
# A suggested summary's tooltip. $title is its whole title, $ago how old it is.
chat-composer-attach-summary = Joindre le résumé de « { $title } », enregistré { $ago }

# Send's tooltip. $does is what a click does, $hint the key hint.
# Same as English.
chat-composer-send-tip = { $does } · { $hint }
# A problem strip's sentence with the Harness's reason after it. $sentence has no final full stop.
chat-composer-with-reason = { $sentence } : { $reason }
chat-composer-open-in-kaneo = Ouvrir { $name } dans Kaneo
chat-composer-open-in-issues = Ouvrir { $name } dans la vue Tickets
