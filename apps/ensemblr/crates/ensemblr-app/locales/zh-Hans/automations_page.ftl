automations-page-add = 添加
automations-page-add-pickup = 事项自动接手…
automations-page-add-command = 定时命令…
automations-page-add-pickup-button = 添加自动接手
automations-page-add-command-button = 添加定时命令
automations-page-add-own = 或添加你自己的
automations-page-factory = 设置工厂
automations-page-add-factory = 设置工厂
automations-page-factory-button = 设置
automations-page-factory-body = 智能体会分诊你的事项，并为每个已就绪的事项创建拉取请求。设置时会在新工作区中打开一个聊天，消息已写好：发送它，合并该分支，然后在这里开启自动接手。
automations-page-creating = 正在创建工作区…
automations-page-runs-on = 运行于
automations-page-use-default = 使用默认值（{ $machine }）
automations-page-not-cloned-there = 那里未克隆
automations-page-change-default = 更改默认值…
automations-page-line-follows = 使用你的默认计算机。可以只为此仓库另选一台。
automations-page-line-own = 仅为此仓库选择。你的默认计算机是 { $machine }。
automations-page-line-own-alone = 仅为此仓库选择。
automations-page-line-no-remote = 没有 git 远程仓库时，此仓库始终使用默认值。
automations-page-line-no-remote-elsewhere = 没有 git 远程仓库时，此仓库始终使用默认值。{ $machine } 上没有它，因此不会运行任何内容。
automations-page-line-same-issues = { $first } 和 { $second } 接手相同的事项，但 { $second } 在 { $machine } 上运行。两者在同一台计算机上运行之前，不会启动任何新工作。
automations-page-line-stopping-shared = { $count ->
        [one] { $from } 完成处理此仓库共享的事项后，将在 { $to } 上启动。
       *[other] { $from } 完成处理此仓库共享的事项后，将在 { $to } 上启动。
    }
automations-page-line-no-fleet = 在此计算机上运行。
automations-page-line-outside = { $machine } 不在你的设备群中。无论你为其他计算机选择什么，它都会运行你在此开启的内容。
automations-page-line-none = 未选择计算机，因此不会运行任何内容。

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = 为此仓库选择的计算机已离开你的设备群。请另选一台。
automations-page-line-unreachable = 无法连接 { $machine }。它可能仍在运行自动化。
automations-page-line-outdated = { $machine } 需要更新 Ensemblr 才能运行。
automations-page-line-stopping = { $count ->
       *[other] 待 { $from } 完成在此的工作后，在 { $to } 上开始。
    }
automations-page-line-asking = { $machine } 会先询问设备群，然后开始。
automations-page-line-not-cloned = 此仓库不在 { $machine } 上。在那里新建工作区即可克隆。
automations-page-new-workspace = 新建工作区
automations-page-issues-from = 事项来源
automations-page-edit-in-issues = 在“事项”中编辑
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = 事项自动接手
automations-page-commands = 定时命令
automations-page-marked = 标记为 { $marker } 的事项
automations-page-not-merged = 尚未合并。请提交并合并 { $workspace }，然后开启。
automations-page-open = 打开 { $workspace }
automations-page-off = 已关闭。开启后运行。
automations-page-off-no-machine = 已关闭。请先选择计算机。
automations-page-off-connecting = 已关闭。正在连接 { $machine }。
automations-page-off-unreachable = 已关闭。
automations-page-off-outdated = 已关闭。{ $machine } 需要更新。
automations-page-off-not-cloned = 已关闭。此仓库不在 { $machine } 上。
automations-page-command-changed = 命令已更改。请检查后开启。
automations-page-prompt-changed = 状态或提示词已更改。请检查后开启。
automations-page-links-changed = 事项关联已更改。请在上方检查后开启。
automations-page-repository-changed = 仓库已更改。请检查后开启。
automations-page-no-machine = 未选择计算机。
automations-page-connecting = 正在连接 { $machine }。
automations-page-unreachable = 无法连接 { $machine }。
automations-page-outdated = { $machine } 需要更新。
automations-page-waiting = 正在等待 { $machines } 停止。
automations-page-held = 等待中：请查看“运行于”。
automations-page-not-cloned = 此仓库不在 { $machine } 上。
automations-page-signed-out = { $machine } 未登录 { $tracker }。
automations-page-signed-out-command = { $machine } 未登录 { $tracker }。请在 { $machine } 上运行：
automations-page-connect = 连接 { $tracker }
automations-page-cli-missing = { $machine } 上未安装 { $cli }。
automations-page-install-cli = 安装 { $cli }
automations-page-no-source = 没有可接手的事项：未关联任何内容。
automations-page-link-issues = 关联事项
automations-page-unknown-marker = 没有名为 { $marker } 的状态或标签。
automations-page-failed = { $ago }前失败。
automations-page-failed-exit = { $ago }前失败：退出码 { $code }。
automations-page-failed-reason = { $ago }前失败：{ $reason }
automations-page-running = 已运行 { $span }。
automations-page-started = { $ago }前：已开始 { $count } 个
automations-page-none-ready = { $ago }前：没有就绪的事项
automations-page-checked = { $ago }前：已检查可归档项
automations-page-next = { $span }后下次运行
automations-page-edit = 编辑…
automations-page-show-run = 显示运行
automations-page-runs = 运行记录…
automations-page-took = 耗时 { $span }
automations-page-remove-body = 这会将它从 { $workspace } 的 settings.toml 中移除。该分支合并前它仍会运行。
automations-page-remove-body-new = 这会在新工作区中将它从 settings.toml 移除。该分支合并前它仍会运行。
automations-page-form-command-title = 添加定时命令
automations-page-form-command = 命令
automations-page-form-timeout = 超时停止
automations-page-form-save-in = 保存到
automations-page-form-new-workspace = 新建工作区
automations-page-form-next = 下一步：提交并合并该分支，然后在这里开启。
automations-page-form-next-in = 下一步：提交并合并 { $workspace }，然后在这里开启。
automations-page-form-again = 下一步：提交并合并该分支，然后在这里重新开启。在此之前保持关闭。
automations-page-form-again-in = 下一步：提交并合并 { $workspace }，然后在这里重新开启。在此之前保持关闭。
automations-page-problem-command = 请输入命令。
automations-page-problem-timeout = 请输入整数加 s、m 或 h，例如 1h。
automations-page-busy = 正在创建此仓库的工作区。请稍后重试。
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = 打开此窗口后，基准分支上的 { $name } 发生了变化。未保存任何内容。再次保存即可用你的版本替换该更改。
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } 中的 { $name } 是另一个版本。未保存任何内容。请改为保存到“新建工作区”。
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } 已归档或移除，因此未做任何更改。
automations-page-at-once = 同时处理的事项数
automations-page-at-once-line = 一台计算机同时处理一个仓库的事项数。
automations-page-repositories = 仓库
automations-page-cant-run = 无法运行：{ $cause }
automations-page-failing = 持续失败
automations-page-at-work = { $count } 个进行中
automations-page-turned-off = 已关闭
automations-page-idle = 空闲
automations-page-missing = 无法连接 { $machines }。仅存在于其上的仓库未列出。
automations-page-none = 还没有仓库设置了自动化。
automations-page-none-hint = 请在某个仓库的“自动化”页面中添加。
automations-page-runs-title = { $name } 的运行记录
automations-page-runs-reading = 正在读取运行记录…
automations-page-runs-kept = 保留最近 50 次运行。
automations-page-runs-log = 显示日志
automations-page-today = 今天
automations-page-yesterday = 昨天
automations-page-runs-span = { $from } 至 { $to }
automations-page-runs-empty =
    { $count ->
       *[other] { $count } 次运行，没有就绪的事项
    }
automations-page-runs-started = 已开始 { $count } 个
automations-page-runs-left-out = 已跳过 { $count } 个事项
automations-page-runs-ended = { $outcome }：{ $reason }
automations-page-source-file = { $names } · { $tracker } · 来自 `settings.toml`
automations-page-source-own = { $names } · { $tracker } · 你自己的列表
automations-page-stopped = 已停止：请查看“运行于”。
automations-page-cant-run-see = 无法运行：打开以查看原因
automations-page-signed-out-skipped = { $machine } 未登录 { $tracker }，因此会跳过其中的事项。
automations-page-signed-out-skipped-command = { $machine } 未登录 { $tracker }，因此会跳过其中的事项。请在 { $machine } 上运行：
automations-page-cli-missing-skipped = { $machine } 上未安装 { $cli }，因此会跳过 { $tracker } 事项。
automations-page-repositories-line = 打开某个仓库，即可更改其自动化的运行位置。
automations-page-open-automations-of = 打开 { $repository } 的自动化
automations-page-show-all = 全部显示
automations-page-show-less = 收起
automations-page-started-of = { $ago }前：已开始 { $started } 个，共 { $count } 个
automations-page-runs-started-of = 已开始 { $started } 个，共 { $count } 个
automations-page-shares-issues = 它与在 { $machine } 上运行的 { $repository } 接手相同的事项。
automations-page-form-issues-from = 事项来自：{ $sources }
automations-page-form-no-source = 尚未关联任何事项。
