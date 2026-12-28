## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = 连接器为任务提供工具。设为「允许」的连接器在任何访问级别都可使用。

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = 适用于所有任务，项目、自动化或任务本身另有设置时除外。

# Settings, before any Claude Code session has reported its servers.
connectors-empty = 任务启动且智能体列出连接器后，连接器会显示在这里。

# Settings, on a computer without Claude Code.
connectors-no-claude-code = 此计算机未安装 Claude Code，因此其自带和 claude.ai 上的连接器均已关闭。安装 Claude Code 后即可使用。

# Under a Program on this computer that isn't Off.
connectors-program-warning = 程序以你的权限在本机运行。任何访问级别的任务都可通过它访问你的文件。

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = 在 Claude Code 中使用 `/mcp` 登录此连接器。

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = 使用 `codex login` 登录 Codex。

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Concierge 后台服务的版本早于此应用。重启服务后即可在这里看到连接器。

# The row for every Connector a scope doesn't name.
connectors-others = 其他连接器

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = 仅放宽连接器的更改会等本轮结束；其他更改会立即停止此任务中的 { $agent }。发送下一条消息时，它将重新启动。

# The Automation editor's Connectors section.
connectors-automation-line = 每次运行使用的连接器。关闭「其他连接器」，可仅保留运行所需的连接器。

# A Project's Connectors list, under its title.
connectors-project-line = 适用于此项目中的所有任务，任务另有设置时除外。每个任务的智能体下次启动时会应用变更。

# Tooltip on the Allowed choice.
connectors-hint-allowed = 智能体可使用此连接器，并遵循任务的审批模式

# Tooltip on the Ask first choice.
connectors-hint-ask-first = 每次调用前都询问，即使在自动模式下也是如此

# Tooltip on the Off choice.
connectors-hint-off = 智能体无法使用此连接器

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = { $plugin } 插件

# Under a Connector that didn't start.
connectors-couldnt-connect = 无法连接。Concierge 会在下一个任务中重试。

# A Connector's status, next to a dot.
connectors-status-connected = 已连接

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = 需要登录

# A Connector's status, next to a dot.
connectors-status-didnt-start = 未能启动

# A Connector's status, next to a dot.
connectors-status-starting = 正在启动

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = 已在 Codex 中关闭

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = 已在 Claude Code 中关闭

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] 无工具
   *[other] { $count } 个工具
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = 运行 `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = 位于 `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = 只读

# Tag on a tool that can delete things.
connectors-hint-can-delete = 可删除

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] 无连接器
   *[other] { $count } 个连接器
}

# The first choice of a Connector's setting picker.
connectors-default = 默认

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = 默认 · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = 使用默认设置，当前为{ $setting }

# The Other Connectors row, under its title.
connectors-others-line = 包含上方未单独设置的连接器，以及以后添加的连接器。

# Other Connectors' first choice.
connectors-follow-default = 使用默认设置

# Under the first choice of Other Connectors.
connectors-follow-default-detail = 每个连接器均使用默认设置

# Under the Off choice of Other Connectors.
connectors-off-others-detail = 仅使用上方已设置的连接器，之后新增的连接器也不会启用

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = 「{ $name }」的连接器

# Title of the Task header's Connectors popover.
connectors-task-title = 此任务的连接器

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = 默认设置…

# Tooltip on that button.
connectors-defaults-tip = 打开设置中的连接器

# Button that restarts Concierge's background service.
connectors-restart-service = 重启服务

# Tooltip on that button.
connectors-restart-service-tip = 等待正在运行的任务结束后，重启 Concierge 后台服务

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = 默认关闭，可手动开启。

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = 在本机启动和操控 Ensemblr 智能体，这些智能体在沙箱外运行。任何访问级别的任务都可借此更改你的仓库。

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = 将 Ensemblr 消息发送到

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Ensemblr 智能体的消息会发给启动过或最近操控过该智能体会话树的任务。Bridge 任务只接收其余的消息，在空闲时接收，并启动下一轮。

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = 此任务已关闭 Ensemblr 连接器，因此不会收到消息。在您开启之前，这些消息会成为 Ensemblr 中的通知。

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr 正在请求确认。请打开 Ensemblr 回应。

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Ensemblr 智能体的消息会发给启动过或最近操控过该智能体会话树的任务。没有 Bridge 任务时，无人接收的消息会作为通知保存在 Ensemblr 中。

# The picker's choice of no Task.
connectors-ensemblr-none = 无

# Under that choice.
connectors-ensemblr-none-detail = 只关闭对无人接收消息的兜底

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = 未列出的任务

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = 无法更改 Ensemblr 消息的接收位置

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr 正在运行

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr 未运行

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr { $ensemblr } 和 Concierge { $concierge } 的版本必须一致，请更新两者。

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr 未响应

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = 出于安全考虑，已阻止 Ensemblr

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = 正在运行

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = 未运行

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = 此任务中的 Claude 可在此处关联的 Ensemblr 项目中启动和操控 Ensemblr 智能体。

# The menu's setting label.
connectors-bridge-setting-label = 用于此任务

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = 此任务的 Ensemblr 桥接已关闭，Claude 暂时无法访问这些项目。

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
# Same as English.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · 已关闭

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
connectors-bridge-tip-no-links = Ensemblr 桥接。{ $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = 此任务的 Ensemblr 桥接已关闭。开启后即可访问 { $names }。

connectors-bridge-tip-pending = 已关联 { $names }。

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }。Ensemblr 运行后，此任务即可访问 { $names }。

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = 此任务中的 Claude 可在征得你的同意后，通过 Ensemblr 在 { $names } 中工作。

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = 此任务中的 Claude 可通过 Ensemblr 在 { $names } 中工作。

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first }和{ $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown }及另外 { $count } 项

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Ensemblr 项目

# Under that title.
connectors-links-project-line = 除任务自行关联的 Ensemblr 项目外，此项目中的所有任务都可通过 Ensemblr 桥接访问这些项目。

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = 不在此计算机上

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = 由此任务所属项目关联。请前往该项目更改。

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = 来自项目

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = 任务和项目

# Shown when nothing is linked.
connectors-links-no-links = 关联一个 Ensemblr 项目后即可使用。

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr 暂无项目。

# Shown while the list loads.
connectors-links-loading = 正在读取 Ensemblr 项目…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = 无法读取 Ensemblr 项目

# Retry button after a failed read. Keep it short.
connectors-links-try-again = 重试

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = 刷新 Ensemblr 项目

# Starts the notice when a change was refused.
connectors-links-refused = 无法更改关联的 Ensemblr 项目

# Placeholder of the search field.
connectors-links-search = 关联 Ensemblr 项目…

# Shown when a search finds nothing.
connectors-links-no-match = 没有其他符合条件的 Ensemblr 项目。

# Tooltip on a linked Project's remove button.
connectors-links-unlink = 取消关联

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = 取消关联 { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = 移除任务的关联。项目的关联将保留。

# The accessible name of that button.
connectors-links-unlink-own-named = 移除此任务与 { $name } 的关联

# Under the offered Projects when more match. $count is a number.
connectors-links-more = 还有 { $count } 项。输入名称查找。

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }。之后即可关联另一个 Ensemblr 项目。

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }。可在设置中查看原因。

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }。打开 Ensemblr 后可关联其另一个项目。

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = 在线服务

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = 本机应用

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = 本机程序
