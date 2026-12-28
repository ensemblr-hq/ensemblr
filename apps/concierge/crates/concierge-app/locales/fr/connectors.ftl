## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = Les connecteurs donnent leurs outils aux tâches. Un connecteur autorisé fonctionne à tous les niveaux d’accès.

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = Ce que reçoit chaque tâche, sauf si son projet, son automatisation ou la tâche elle-même en décide autrement.

# Settings, before any Claude Code session has reported its servers.
connectors-empty = Vos connecteurs s’affichent ici dès qu’une tâche a démarré et que son agent les a listés.

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Les connecteurs propres à Claude Code et ceux de claude.ai sont désactivés ici : Claude Code n’est pas installé sur cet ordinateur. Installez-le pour les utiliser.

# Under a Program on this computer that isn't Off.
connectors-program-warning = S’exécute sur cet ordinateur avec vos permissions. Les tâches, à tout niveau d’accès, peuvent s’en servir pour atteindre vos fichiers.

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Connectez-vous avec `/mcp` dans Claude Code.

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = Connectez-vous à Codex avec `codex login`.

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Le service d’arrière-plan de Concierge est plus ancien que cette app. Redémarrez-le pour voir vos connecteurs ici.

# The row for every Connector a scope doesn't name.
connectors-others = Autres connecteurs

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = Ouvrir davantage les connecteurs attend la fin du tour ; tout autre changement arrête { $agent } dans cette tâche aussitôt. Votre prochain message le relance.

# The Automation editor's Connectors section.
connectors-automation-line = Ce que reçoit chaque exécution. Désactivez « Autres connecteurs » pour limiter une exécution à ceux dont elle a besoin.

# A Project's Connectors list, under its title.
connectors-project-line = Ce que reçoit chaque tâche de ce projet, sauf si la tâche en décide autrement. Chaque tâche prend en compte un changement au prochain démarrage de son agent.

# Tooltip on the Allowed choice.
connectors-hint-allowed = L’agent l’utilise, et le mode d’approbation de la tâche s’applique

# Tooltip on the Ask first choice.
connectors-hint-ask-first = Chaque appel demande d’abord, même en Auto

# Tooltip on the Off choice.
connectors-hint-off = L’agent ne l’a pas

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = Plugin { $plugin }

# Under a Connector that didn't start.
connectors-couldnt-connect = Connexion impossible. Concierge réessaiera à la prochaine tâche.

# A Connector's status, next to a dot.
connectors-status-connected = Connecté

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = Connexion requise

# A Connector's status, next to a dot.
connectors-status-didnt-start = Non démarré

# A Connector's status, next to a dot.
connectors-status-starting = Démarrage

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Désactivé dans Codex

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Désactivé dans Claude Code

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] Aucun outil
    [one] 1 outil
   *[other] { $count } outils
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = Exécute `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = À `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = Lecture seule

# Tag on a tool that can delete things.
connectors-hint-can-delete = Peut supprimer

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] Aucun connecteur
    [one] 1 connecteur
   *[other] { $count } connecteurs
}

# The first choice of a Connector's setting picker.
connectors-default = Par défaut

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = Par défaut · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = Suit le réglage par défaut, actuellement « { $setting } »

# The Other Connectors row, under its title.
connectors-others-line = Chaque connecteur non défini ci-dessus, et tout connecteur ajouté plus tard.

# Other Connectors' first choice.
connectors-follow-default = Suivre le réglage par défaut

# Under the first choice of Other Connectors.
connectors-follow-default-detail = Chacun suit le réglage par défaut, comme sans cette liste

# Under the Off choice of Other Connectors.
connectors-off-others-detail = Seulement les connecteurs définis ci-dessus, et aucun ajouté plus tard

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = Connecteurs de « { $name } »

# Title of the Task header's Connectors popover.
connectors-task-title = Connecteurs de cette tâche

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = Réglages par défaut…

# Tooltip on that button.
connectors-defaults-tip = Ouvrir la section Connecteurs des réglages

# Button that restarts Concierge's background service.
connectors-restart-service = Redémarrer le service

# Tooltip on that button.
connectors-restart-service-tip = Redémarre le service d’arrière-plan de Concierge, après toute tâche en cours

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = Désactivé tant que vous ne l’activez pas.

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = Démarre et pilote des agents Ensemblr sur cet ordinateur, qui s’exécutent sans bac à sable. Une tâche, à tout niveau d’accès, peut s’en servir pour modifier vos dépôts.

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Les messages d’Ensemblr vont à

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Les messages des agents Ensemblr vont à la tâche qui a lancé ou dirigé en dernier l’arbre de sessions de l’agent. La tâche Bridge ne reçoit que le reste, quand elle est libre, et lance son prochain tour.

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = Le connecteur Ensemblr est désactivé pour cette tâche, elle ne reçoit donc aucun message. Tant que vous ne l’activez pas, ils deviennent des notifications dans Ensemblr.

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr demande une confirmation. Ouvrez Ensemblr pour répondre.

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Les messages des agents Ensemblr vont à la tâche qui a lancé ou dirigé en dernier l’arbre de sessions de l’agent. Sans tâche Bridge, un message que personne ne reçoit est enregistré dans Ensemblr comme notification.

# The picker's choice of no Task.
connectors-ensemblr-none = Aucune

# Under that choice.
connectors-ensemblr-none-detail = Désactive seulement le repli pour les messages qu’aucune tâche ne reçoit

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = Une tâche absente de cette liste

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Impossible de changer la destination des messages d’Ensemblr

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr est en marche

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr n’est pas en marche

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr { $ensemblr } et Concierge { $concierge } doivent correspondre. Mettez les deux à jour.

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr n’a pas répondu

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = Ensemblr est bloqué par mesure de sécurité

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = En marche

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = N’est pas en marche

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = Claude, dans cette tâche, peut démarrer et piloter les agents d’Ensemblr dans les projets Ensemblr que vous liez ici, et dans aucun autre.

# The menu's setting label.
connectors-bridge-setting-label = Pour cette tâche

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = Ensemblr Bridge est désactivé pour cette tâche : Claude ne peut donc pas encore les atteindre.

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · Désactivé

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
# Same as English.
connectors-bridge-tip-no-links = Ensemblr Bridge. { $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = Ensemblr Bridge est désactivé pour cette tâche. Activez-le pour atteindre { $names }.

connectors-bridge-tip-pending = Liée à { $names }.

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }. Cette tâche atteint { $names } dès qu’il tourne.

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = Claude, dans cette tâche, peut travailler dans { $names } via Ensemblr, en vous demandant d’abord.

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = Claude, dans cette tâche, peut travailler dans { $names } via Ensemblr.

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } et { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } et { $count } de plus

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Projets Ensemblr

# Under that title.
connectors-links-project-line = Chaque tâche de ce projet peut atteindre ces projets Ensemblr via Ensemblr Bridge, en plus de ceux que la tâche lie elle-même.

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = Absent de cet ordinateur

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = Lié par le projet de cette tâche. Modifiez-le là-bas.

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = Du projet

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = Tâche et projet

# Shown when nothing is linked.
connectors-links-no-links = Liez un projet Ensemblr pour l’utiliser.

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr n’a pas encore de projet.

# Shown while the list loads.
connectors-links-loading = Lecture des projets d’Ensemblr…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Impossible de lire les projets d’Ensemblr

# Retry button after a failed read. Keep it short.
connectors-links-try-again = Réessayer

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Actualiser les projets Ensemblr

# Starts the notice when a change was refused.
connectors-links-refused = Impossible de modifier les projets Ensemblr liés

# Placeholder of the search field.
connectors-links-search = Lier un projet Ensemblr…

# Shown when a search finds nothing.
connectors-links-no-match = Aucun autre projet Ensemblr ne correspond.

# Tooltip on a linked Project's remove button.
connectors-links-unlink = Délier

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = Délier { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = Retirer le lien de la tâche. Le lien du projet restera.

# The accessible name of that button.
connectors-links-unlink-own-named = Retirer le lien de cette tâche vers { $name }

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
    [one] 1 de plus. Saisissez pour le trouver.
   *[other] { $count } de plus. Saisissez pour les trouver.
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }. Vous pourrez ensuite lier un autre de ses projets.

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }. Les réglages en donnent la raison.

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }. Ouvrez-le pour lier un autre de ses projets.

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = Service en ligne

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = App sur cet ordinateur

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = Programme sur cet ordinateur
