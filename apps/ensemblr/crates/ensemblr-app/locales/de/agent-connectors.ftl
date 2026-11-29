## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Connectors dieser Sitzung
# What the settings do, under the heading.
agent-connectors-about = Aus: Der Agent kann ihn nicht nutzen. Erst fragen: Sie genehmigen jeden Aufruf. Eine Änderung gilt ab dem nächsten Tool-Aufruf dieser Sitzung.
# The list when the Harness loads none.
agent-connectors-none = { $harness } lädt in dieser Sitzung keine Connectors.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = Die Connectors dieser Sitzung erscheinen nach dem Start.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = Connectors aus Ihren eigenen Einstellungen erscheinen nach dem Start der Sitzung.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Connectors dieser Sitzung
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = .mcp.json dieses Repositorys
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Ihre Einstellungen für dieses Repository
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Ihre Claude-Code-Einstellungen
# A group's name, by where its Connectors come from. Case: plugin.
# Same as English.
agent-connectors-source-plugin = Plugins
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = Ihre Organisation
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Ihre Codex-Einstellungen
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Andere
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Programm auf diesem Computer
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = App auf diesem Computer
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Online-Dienst
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = Start fehlgeschlagen: { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Anmeldung nötig
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Startet
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = In den Einstellungen des Harness ausgeschaltet
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = Status erscheint nach dem Start der Sitzung
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } führt manche Tools ohne Rückfrage bei Ensemblr aus, daher lässt sich das hier nicht einstellen.
# What each setting does, in its picker.
agent-connectors-allowed-does = Seine Tools laufen, soweit der Berechtigungsmodus des Workspace es erlaubt
# Ask first.
agent-connectors-ask-first-does = Sie genehmigen jeden Aufruf, in jedem Berechtigungsmodus
# Off.
agent-connectors-off-does = Seine Tools werden abgelehnt; er startet trotzdem

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } Connector in dieser Sitzung
       *[other] { $count } Connectors in dieser Sitzung
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } Tool
       *[other] { $count } Tools
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = Start fehlgeschlagen
