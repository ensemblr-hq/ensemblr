## The Connectors panel's words (ADR 0145): the trigger's tooltip, the panel's heading and note, each group's name, each status, and why a setting can't change.

# The panel's heading.
agent-connectors-heading = 此会话的连接器
# What the settings do, under the heading.
agent-connectors-about = 关闭：智能体无法使用连接器。先询问：每次调用都需要你批准。更改从此会话的下一次工具调用起生效。
# The list when the Harness loads none.
agent-connectors-none = { $harness } 未在此会话中加载连接器。
# The list before the daemon said which Connectors the Session gets.
agent-connectors-listing = 会话启动后会显示其连接器。
# Under a list read from the repository, before the Harness reported.
agent-connectors-rest-later = 会话启动后会显示个人设置中的连接器。
# The trigger's tooltip: how many the Session gets, once listed. Case: none.
agent-connectors-count-tip-none = 此会话的连接器
# A group's name, by where its Connectors come from. Case: project.
agent-connectors-source-project = 此仓库的 .mcp.json
# A group's name, by where its Connectors come from. Case: local.
agent-connectors-source-local = 你为此仓库指定的设置
# A group's name, by where its Connectors come from. Case: user.
agent-connectors-source-user = 你的 Claude Code 设置
# A group's name, by where its Connectors come from. Case: plugin.
agent-connectors-source-plugin = 插件
# A group's name, by where its Connectors come from. Case: claude-ai.
# Same as English.
agent-connectors-source-claude-ai = claude.ai
# A group's name, by where its Connectors come from. Case: managed.
agent-connectors-source-managed = 你的组织
# A group's name, by where its Connectors come from. Case: codex.
agent-connectors-source-codex = 你的 Codex 设置
# A group's name, by where its Connectors come from.
agent-connectors-source-other = 其他
# A kind, in the icon's tooltip. Case: program-on-this-computer.
agent-connectors-kind-program-on-this-computer = 本机程序
# A kind, in the icon's tooltip. Case: app-on-this-computer.
agent-connectors-kind-app-on-this-computer = 本机应用
# A kind, in the icon's tooltip. Case: online-service.
agent-connectors-kind-online-service = 在线服务
# A status, under the title, for one that isn't connected.
agent-connectors-status-failed-with-error = 启动失败：{ $error }
# A status, under the title, for one that isn't connected. Case: needs-auth.
agent-connectors-status-needs-auth = 需要登录
# A status, under the title, for one that isn't connected. Case: pending.
agent-connectors-status-pending = 正在启动
# A status, under the title, for one that isn't connected. Case: disabled.
agent-connectors-status-disabled = 已在智能体程序的设置中关闭
# A status, under the title, for one that isn't connected. Case: unknown.
agent-connectors-status-unknown = 会话启动后显示状态
# Why a setting can't change, for `agent`'s Connectors.
agent-connectors-locked-harness-skips-gate = { $harness } 运行部分工具时不会征求 Ensemblr 的许可，因此无法在此设置。
# What each setting does, in its picker.
agent-connectors-allowed-does = 工具按工作区的权限模式运行
# Ask first.
agent-connectors-ask-first-does = 无论何种权限模式，每次调用都需要你批准
# Off.
agent-connectors-off-does = 连接器仍会启动，但其工具调用会被拒绝

# The trigger's tooltip: how many the Session gets, once listed.
agent-connectors-count-tip = 此会话有 { $count } 个连接器

# How many tools, after the title.
agent-connectors-tools = { $count } 个工具

# A status, under the title, for a Connector that didn't start, when no error is known.
agent-connectors-status-failed = 启动失败
