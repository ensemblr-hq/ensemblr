## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Connecteurs de cette session
# What the settings do, under the heading.
agent-connectors-about = Désactivé : l'agent ne peut pas l'utiliser. Demander d'abord : vous approuvez chaque appel. Un changement s'applique à cette session dès son prochain appel d'outil.
# The list when the Harness loads none.
agent-connectors-none = { $harness } ne charge aucun connecteur dans cette session.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = Les connecteurs de cette session s'affichent une fois qu'elle a démarré.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = Les connecteurs de vos propres réglages s'affichent une fois la session démarrée.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Connecteurs de cette session
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = Le .mcp.json de ce dépôt
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Vos réglages pour ce dépôt
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Vos réglages Claude Code
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = Extensions
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = Votre organisation
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Vos réglages Codex
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Autres
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Programme sur cet ordinateur
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = App sur cet ordinateur
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Service en ligne
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = N'a pas démarré : { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Connexion requise
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Démarrage
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = Désactivé dans les réglages du harnais
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = L'état s'affiche une fois la session démarrée
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } exécute certains outils sans demander à Ensemblr, ce réglage n'est donc pas modifiable ici.
# What each setting does, in its picker.
agent-connectors-allowed-does = Ses outils s'exécutent selon le mode d'autorisation de l'espace de travail
# Ask first.
agent-connectors-ask-first-does = Vous approuvez chaque appel, quel que soit le mode d'autorisation
# Off.
agent-connectors-off-does = Ses outils sont refusés ; il démarre quand même

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } connecteur dans cette session
       *[other] { $count } connecteurs dans cette session
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } outil
       *[other] { $count } outils
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = N'a pas démarré
