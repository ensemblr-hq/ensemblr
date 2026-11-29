## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Conectores de esta sesión
# What the settings do, under the heading.
agent-connectors-about = «Desactivado» impide que el agente use el conector. Con «Preguntar primero», apruebas cada llamada. Los cambios se aplican a esta sesión a partir de la siguiente llamada a una herramienta.
# The list when the Harness loads none.
agent-connectors-none = { $harness } no carga conectores en esta sesión.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = Los conectores se muestran al iniciar la sesión.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = Los conectores de tu configuración se muestran al iniciar la sesión.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Conectores de esta sesión
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = .mcp.json de este repositorio
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Tu configuración para este repositorio
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Tu configuración de Claude Code
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = Complementos
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = Tu organización
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Tu configuración de Codex
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Otro
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Programa en este equipo
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = Aplicación en este equipo
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Servicio en línea
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = No se inició: { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Requiere iniciar sesión
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Iniciando
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = Desactivado en la configuración del ejecutor
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = El estado se muestra al iniciar la sesión
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } ejecuta algunas herramientas sin consultar a Ensemblr, por lo que esta opción no se puede cambiar aquí.
# What each setting does, in its picker.
agent-connectors-allowed-does = Sus herramientas se ejecutan según el modo de permisos del espacio de trabajo
# Ask first.
agent-connectors-ask-first-does = Apruebas cada llamada en todos los modos de permisos
# Off.
agent-connectors-off-does = El conector se inicia, pero se bloquean sus herramientas

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } conector en esta sesión
       *[other] { $count } conectores en esta sesión
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } herramienta
       *[other] { $count } herramientas
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = No se inició
