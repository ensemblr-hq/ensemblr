## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = 代理程式目前無法連線至 Ensemblr。
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = 該要求已回覆或撤回。

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = 代理程式
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = 終端機中的代理程式

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who }想要{ $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who }想要開啟同層對話
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who }想要使用 { $model }
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who }想要變更 Ensemblr 的設定

# Why Ensemblr asks, under the title.
control-why-write = 此工作區會在代理程式變更任何內容前詢問你。
# Why Ensemblr asks about a peer, under the title.
control-why-peer = 同層代理程式會在同一份 Git 工作副本上工作，因此 Ensemblr 一律會先詢問。
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier = 這是費用較高的前沿模型。如果你核准，此工作區的代理程式可以使用該模型，直到 Ensemblr 重新啟動。
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = 代理程式變更設定前，Ensemblr 一律會先詢問。

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = 來自「{ $tab }」分頁

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = 將 { $branch } 合併至其基底分支
# What a merge reaches: the branch and the base it merges into.
# Same as English.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = 合併
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = 變更設定
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = 變更 { $count } 項設定

# The permission card's primary answer; keep it short.
control-allow = 允許
# The permission card's secondary answer; keep it short.
control-deny = 拒絕

# The answer didn't reach the daemon.
control-not-sent = 無法傳送你的回答，請重試。

# A setting's new value: its default.
control-value-default = 預設
# A switch's new value.
control-value-on = 開啟
# A switch's new value.
control-value-off = 關閉

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = 變更此工作區的內容
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = 開啟聊天分頁
control-action-start-conversation = 開始對話
control-action-send-follow-up = 傳送後續訊息到另一個聊天
control-action-message-concierge = 傳訊息給 Concierge
control-action-close-tab = 關閉聊天分頁
control-action-start-terminal = 啟動終端機
control-action-stop-terminal = 停止終端機
control-action-write-terminal = 在終端機輸入內容
control-action-run-queued = 透過運算佇列執行指令
control-action-cancel-job = 取消運算佇列中的作業
control-action-open-tab = 開啟分頁
control-action-focus-tab = 切換至聊天分頁
control-action-focus-dock-tab = 切換至終端機
control-action-focus-panel = 切換至面板
control-action-focus-workspace = 切換至另一個工作區
control-action-create-workspace = 建立工作區
control-action-set-workspace-status = 在看板上移動此工作區
control-action-merge-pull-request = 合併拉取請求或合併請求
control-action-set-name = 重新命名自己的聊天
control-action-set-branch-name = 重新命名分支
control-action-set-summary = 設定自己聊天的摘要
control-action-add-diff-comments = 新增審查留言
control-action-resolve-diff-comments = 將審查留言標為已解決
control-action-start-review = 開始審查
control-action-linear-create-comment = 在 Linear 議題留言
control-action-linear-create-issue = 建立 Linear 議題
control-action-linear-update-issue = 更新 Linear 議題

# A settings section's name, as Settings names it.
control-section-general = 一般
control-section-models = 模型
control-section-providers = 供應商
# Same as English.
control-section-git = Git
control-section-appearance = 外觀
# Same as English.
control-section-concierge = Concierge
control-section-experimental = 實驗性功能
