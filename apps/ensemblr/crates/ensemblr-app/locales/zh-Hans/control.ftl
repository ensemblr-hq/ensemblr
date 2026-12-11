## Agent control: failure notices and the confirmation card an agent's request opens.

# What the daemon says when agents can't reach Ensemblr's control layer.
control-failure-unavailable = 智能体目前无法连接 Ensemblr。
# A confirmation answered or withdrawn before the user's answer arrived.
control-failure-unknown-confirmation = 该请求已回答或撤回。

# Who asks, as a sentence's subject: an agent whose tab the app doesn't know yet.
control-asker-unknown-tab = 智能体
# Who asks, as a sentence's subject: an agent running in a Workspace terminal.
control-asker-terminal = 终端中的智能体

# The card's title. $who is the asker, $action what it wants to do ("merge the pull request").
control-title-write = { $who } 想要{ $action }
# The card's title for a peer request. $who is the asker.
control-title-peer = { $who } 想要发起并行会话
# The card's title for a frontier model. $who is the asker, $model the model's name.
control-title-frontier = { $who } 想要使用 { $model }
# The card's title for a settings change. $who is the asker.
control-title-settings = { $who } 想要修改 Ensemblr 设置

# Why Ensemblr asks, under the title.
control-why-write = 智能体在此工作区中进行更改前需要你的批准。
# Why Ensemblr asks about a peer, under the title.
control-why-peer = 并行会话会让另一个智能体在同一份检出副本中工作，因此 Ensemblr 始终会征求你的批准。
# Why Ensemblr asks about a frontier model, under the title.
control-why-frontier = 这是使用费用较高的前沿模型。批准后，此工作区的智能体可使用该模型，直到 Ensemblr 重启。
# Why Ensemblr asks about a settings change, under the title.
control-why-settings = 智能体修改 Ensemblr 设置前始终需要你的批准。

# The line that says which tab asked, when it isn't the one in front. $tab is the tab's title.
control-from-tab = 来自标签页「{ $tab }」

# What a merge reaches when its base isn't known. $branch is the branch's name.
control-target-into-base = 将 { $branch } 合并到其基准分支
# What a merge reaches: the branch and the base it merges into.
# Same as English.
control-target-merge = { $branch } → { $base }

# The primary answer on a merge's card; keep it short.
control-approve-merge = 合并
# The primary answer when one setting changes; keep it short.
control-approve-change-setting = 更改设置
# The primary answer when several settings change; keep it short. $count is more than one.
control-approve-change-settings = 更改 { $count } 项设置

# The permission card's primary answer; keep it short.
control-allow = 允许
# The permission card's secondary answer; keep it short.
control-deny = 拒绝

# The answer didn't reach the daemon.
control-not-sent = 无法发送你的答复，请重试。

# A setting's new value: its default.
control-value-default = 默认
# A switch's new value.
control-value-on = 开启
# A switch's new value.
control-value-off = 关闭

# What an op does, as the rest of "wants to …": the op isn't in the table.
control-action-unknown = 更改此工作区中的内容
# What an agent wants to do, as the rest of "wants to …".
control-action-spawn-chat-tab = 打开聊天标签页
control-action-start-conversation = 开始会话
control-action-send-follow-up = 向另一聊天发送后续消息
control-action-message-concierge = 给 Concierge 发消息
control-action-close-tab = 关闭聊天标签页
control-action-start-terminal = 启动终端
control-action-stop-terminal = 停止终端
control-action-write-terminal = 在终端中输入内容
control-action-run-queued = 通过计算队列运行命令
control-action-cancel-job = 取消计算队列中的作业
control-action-open-tab = 打开标签页
control-action-focus-tab = 切到聊天标签页
control-action-focus-dock-tab = 切到终端
control-action-focus-panel = 切到面板
control-action-focus-workspace = 切换到其他工作区
control-action-create-workspace = 创建工作区
control-action-set-workspace-status = 在看板上移动此工作区
control-action-merge-pull-request = 合并拉取请求或合并请求
control-action-set-name = 重命名其聊天
control-action-set-branch-name = 重命名分支
control-action-set-summary = 设置其会话摘要
control-action-add-diff-comments = 添加审查评论
control-action-resolve-diff-comments = 解决审查评论
control-action-start-review = 发起审查
control-action-linear-create-comment = 在 Linear 事项中发表评论
control-action-linear-create-issue = 创建 Linear 事项
control-action-linear-update-issue = 更新 Linear 事项

# A settings section's name, as Settings names it.
control-section-general = 常规
control-section-models = 模型
control-section-providers = 服务提供方
# Same as English.
control-section-git = Git
control-section-appearance = 外观
# Same as English.
control-section-concierge = Concierge
control-section-experimental = 实验性
