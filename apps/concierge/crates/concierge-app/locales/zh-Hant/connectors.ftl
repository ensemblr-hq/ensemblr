## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = 連接器為任務提供工具。設為「允許」的連接器可在任何存取層級使用。

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = 這些是每個任務預設可用的連接器。專案、自動化或任務可各自另行設定。

# Settings, before any Claude Code session has reported its servers.
connectors-empty = 任務開始後，代理程式會列出可用的連接器，並顯示在這裡。

# Settings, on a computer without Claude Code.
connectors-no-claude-code = 這部電腦尚未安裝 Claude Code，因此目前無法使用 Claude Code 和 claude.ai 的連接器。安裝後即可使用。

# Under a Program on this computer that isn't Off.
connectors-program-warning = 以你的權限在此電腦執行。任何存取層級的任務都能透過它存取你的檔案。

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = 在 Claude Code 中用 `/mcp` 登入。

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = 用 `codex login` 登入 Codex。

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Concierge 的背景服務版本比此應用程式舊。請重新啟動服務以顯示連接器。

# The row for every Connector a scope doesn't name.
connectors-others = 其他連接器

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = 只放寬連接器的變更會等這一輪結束；其他變更會立即停止此任務中的 { $agent }。送出下一則訊息時，會重新啟動。

# The Automation editor's Connectors section.
connectors-automation-line = 設定每次執行可使用的連接器。關閉「其他連接器」即可只使用指定的連接器。

# A Project's Connectors list, under its title.
connectors-project-line = 這些是此專案中每個任務預設可用的連接器。任務可另行設定，變更會在代理程式下次啟動時生效。

# Tooltip on the Allowed choice.
connectors-hint-allowed = 代理程式可使用此連接器，並遵循任務的核准模式

# Tooltip on the Ask first choice.
connectors-hint-ask-first = 即使核准模式為「自動」，每次呼叫也會先詢問

# Tooltip on the Off choice.
connectors-hint-off = 代理程式無法使用此連接器

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = { $plugin } 外掛程式

# Under a Connector that didn't start.
connectors-couldnt-connect = 無法連線。Concierge 會在下一個任務重試。

# A Connector's status, next to a dot.
connectors-status-connected = 已連線

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = 需要登入

# A Connector's status, next to a dot.
connectors-status-didnt-start = 未啟動

# A Connector's status, next to a dot.
connectors-status-starting = 正在啟動

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = 已在 Codex 中關閉

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = 已在 Claude Code 中關閉

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] 沒有工具
   *[other] { $count } 個工具
    }

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = 執行 `{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = 位於 `{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = 唯讀

# Tag on a tool that can delete things.
connectors-hint-can-delete = 可刪除

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] 沒有連接器
   *[other] { $count } 個連接器
    }

# The first choice of a Connector's setting picker.
connectors-default = 預設

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = 預設 · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = 使用預設值（目前為「{ $setting }」）

# The Other Connectors row, under its title.
connectors-others-line = 包含上方未設定及日後新增的連接器。

# Other Connectors' first choice.
connectors-follow-default = 使用預設值

# Under the first choice of Other Connectors.
connectors-follow-default-detail = 各連接器沿用預設值，與沒有這份清單時相同

# Under the Off choice of Other Connectors.
connectors-off-others-detail = 只使用上方已設定的連接器

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = 「{ $name }」的連接器

# Title of the Task header's Connectors popover.
connectors-task-title = 此任務的連接器

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = 預設值…

# Tooltip on that button.
connectors-defaults-tip = 開啟設定中的「連接器」

# Button that restarts Concierge's background service.
connectors-restart-service = 重新啟動服務

# Tooltip on that button.
connectors-restart-service-tip = 等目前的任務結束後，重新啟動 Concierge 的背景服務

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = 預設關閉。

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = 可啟動並操控在此電腦上執行的 Ensemblr 代理程式。這些代理程式不受沙盒限制，任何存取層級的任務都能透過它們變更你的儲存庫。

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = 接收 Ensemblr 訊息的任務

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Ensemblr 代理程式的訊息會送到啟動過或最近操控過該代理程式工作階段樹的任務。Bridge 任務只接收其餘訊息，在空閒時接收，並開始下一輪處理。

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = 此任務已關閉 Ensemblr 連接器，因此不會收到訊息。在您開啟之前，這些訊息會成為 Ensemblr 中的通知。

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr 正在要求確認。請開啟 Ensemblr 回應。

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Ensemblr 代理程式的訊息會送到啟動過或最近操控過該代理程式工作階段樹的任務。沒有 Bridge 任務時，無人接收的訊息會以通知形式儲存在 Ensemblr。

# The picker's choice of no Task.
connectors-ensemblr-none = 無

# Under that choice.
connectors-ensemblr-none-detail = 只關閉對無人接收訊息的備援

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = 清單以外的任務

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = 無法變更 Ensemblr 訊息的目的地

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr 正在執行

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr 未執行

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr { $ensemblr } 和 Concierge { $concierge } 的版本必須相符。請更新兩者。

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr 未回應

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = 為維護安全，Ensemblr 已遭封鎖

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = 執行中

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = 未執行

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = 此任務中的 Claude 只能在你於此連結的 Ensemblr 專案中啟動並操控代理程式。

# The menu's setting label.
connectors-bridge-setting-label = 適用於此任務

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = 此任務的 Ensemblr 橋接已關閉，因此 Claude 目前無法存取這些專案。

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
# Same as English.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · 關閉

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
connectors-bridge-tip-no-links = Ensemblr 橋接。{ $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = 此任務的 Ensemblr 橋接已關閉。請開啟以存取 { $names }。

connectors-bridge-tip-pending = 已連結 { $names }。

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }。此任務開始執行後即可存取 { $names }。

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = 此任務中的 Claude 可透過 Ensemblr 在 { $names } 中工作，操作前會先詢問。

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = 此任務中的 Claude 可透過 Ensemblr 在 { $names } 中工作。

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first } 和 { $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown } 及其他 { $count } 個

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Ensemblr 專案

# Under that title.
connectors-links-project-line = 此專案中的每個任務都能透過 Ensemblr 橋接存取這些 Ensemblr 專案，以及任務自行連結的專案。

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = 不在此電腦上

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = 由此任務所屬的專案連結。請到該專案中變更。

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = 來自專案

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = 任務和專案

# Shown when nothing is linked.
connectors-links-no-links = 請先連結 Ensemblr 專案。

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr 尚無專案。

# Shown while the list loads.
connectors-links-loading = 正在讀取 Ensemblr 專案…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = 無法讀取 Ensemblr 專案

# Retry button after a failed read. Keep it short.
connectors-links-try-again = 重試

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = 重新整理 Ensemblr 專案

# Starts the notice when a change was refused.
connectors-links-refused = 無法變更已連結的 Ensemblr 專案

# Placeholder of the search field.
connectors-links-search = 連結 Ensemblr 專案…

# Shown when a search finds nothing.
connectors-links-no-match = 沒有其他符合的 Ensemblr 專案。

# Tooltip on a linked Project's remove button.
connectors-links-unlink = 取消連結

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = 取消連結 { $name }

# The tip of the remove button on such a row.
connectors-links-unlink-own = 移除任務的連結。專案的連結會保留。

# The accessible name of that button.
connectors-links-unlink-own-named = 移除此任務與 { $name } 的連結

# Under the offered Projects when more match. $count is a number.
connectors-links-more = 另有 { $count } 個。輸入文字即可搜尋。

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }。之後便可連結另一個 Ensemblr 專案。

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }。請到設定查看原因。

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }。開啟 Ensemblr 即可連結另一個專案。

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = 線上服務

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = 此電腦上的應用程式

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = 此電腦上的程式
