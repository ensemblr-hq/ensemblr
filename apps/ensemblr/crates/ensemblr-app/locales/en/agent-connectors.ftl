## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = Connectors for this Session
# What the settings do, under the heading.
agent-connectors-about = Off: the agent can't use it. Ask first: you approve each call. A change applies to this Session from its next tool call.
# The list when the Harness loads none.
agent-connectors-none = { $harness } loads no Connectors in this Session.
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = This Session's Connectors show once it starts.
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = Connectors from your own settings show once the Session starts.
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = Connectors for this Session
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = This repository's .mcp.json
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = Your settings for this repository
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = Your Claude Code settings
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = Plugins
# A group's name, by where its Connectors come from. Case: claude-ai.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = Your organization
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = Your Codex settings
# A group's name, by where its Connectors come from.
agent-connectors-source-other = Other
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = Program on this computer
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = App on this computer
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = Online service
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = Didn't start: { $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = Needs sign-in
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = Starting
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = Turned off in the Harness's settings
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = Status shows once the Session starts
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } runs some tools without asking Ensemblr, so this can't be set here.
# What each setting does, in its picker.
agent-connectors-allowed-does = Its tools run as the Workspace's Permission mode allows
# Ask first.
agent-connectors-ask-first-does = You approve each call, in every Permission mode
# Off.
agent-connectors-off-does = Its tools are refused; it still starts

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = { $count ->
        [one] { $count } Connector in this Session
       *[other] { $count } Connectors in this Session
    }

# How many tools, after the title.
agent-connectors-tools = { $count ->
        [one] { $count } tool
       *[other] { $count } tools
    }

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = Didn't start
