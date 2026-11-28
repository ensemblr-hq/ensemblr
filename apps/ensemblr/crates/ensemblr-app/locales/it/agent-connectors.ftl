## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Connettori della sessione
# What the settings do, under the heading.
agent-connectors-about = Disattivato: l’agente non può usare il connettore. Chiedi prima: approvi ogni chiamata. La modifica vale dalla prossima chiamata a uno strumento della sessione.
# The list when the Harness loads none.
agent-connectors-none = { $harness } non carica connettori in questa sessione.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = I connettori saranno visibili all’avvio della sessione.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = I connettori delle tue impostazioni saranno visibili all’avvio della sessione.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Connettori della sessione
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = .mcp.json di questo repository
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Le tue impostazioni per questo repository
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Le tue impostazioni di Claude Code
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = Plugin
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = La tua organizzazione
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Le tue impostazioni di Codex
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Altro
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Programma su questo computer
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = App su questo computer
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Servizio online
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = Avvio non riuscito: { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Accesso richiesto
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Avvio in corso
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = Disattivato nelle impostazioni dell’harness
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = Lo stato sarà visibile all’avvio della sessione
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } esegue alcuni strumenti senza consultare Ensemblr, quindi qui non puoi modificare l’impostazione.
# What each setting does, in its picker.
agent-connectors-allowed-does = Gli strumenti seguono la modalità di autorizzazione dello spazio di lavoro
# Ask first.
agent-connectors-ask-first-does = Approvi ogni chiamata, in qualsiasi modalità di autorizzazione
# Off.
agent-connectors-off-does = Il connettore si avvia e le chiamate ai suoi strumenti vengono rifiutate

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } connettore nella sessione
       *[other] { $count } connettori nella sessione
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } strumento
       *[other] { $count } strumenti
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = Avvio non riuscito
