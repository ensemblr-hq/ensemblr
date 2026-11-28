## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = 此工作階段的連接器
# What the settings do, under the heading.
agent-connectors-about = 關閉：代理程式無法使用。先詢問：每次呼叫都由你核准。變更會從此工作階段的下一次工具呼叫生效。
# The list when the Harness loads none.
agent-connectors-none = { $harness } 在此工作階段未載入任何連接器。
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = 工作階段開始後會顯示其中的連接器。
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = 工作階段開始後會顯示你自行設定的連接器。
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = 此工作階段的連接器
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = 此儲存庫的 .mcp.json
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = 你對此儲存庫的設定
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = 你的 Claude Code 設定
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = 外掛程式
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = 你的組織
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = 你的 Codex 設定
# A group's name, by where its Connectors come from.
agent-connectors-source-other = 其他
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = 此電腦上的程式
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = 此電腦上的應用程式
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = 線上服務
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = 啟動失敗：{ $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = 需要登入
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = 正在啟動
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = 已在代理程式執行工具的設定中關閉
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = 工作階段開始後會顯示狀態
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } 執行部分工具時不會詢問 Ensemblr，因此無法在此設定。
# What each setting does, in its picker.
agent-connectors-allowed-does = 工具依工作區的權限模式執行
# Ask first.
agent-connectors-ask-first-does = 所有權限模式下，每次呼叫都由你核准
# Off.
agent-connectors-off-does = 連接器仍會啟動，工具呼叫會被拒絕

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = 此工作階段有 { $count } 個連接器

# How many tools, after the title.
agent-connectors-tools = { $count } 個工具

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = 啟動失敗
