## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 需要更新

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 无法连接

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 连接中

# The limit picker's first choice.
automation-machines-limit-as-set = 使用各自动接手的上限

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = 无法连接 { $machine }。
automation-machines-held-connecting = 正在连接 { $machine }。

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = { $machine } 上没有这个仓库。

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } 需要更新。

# In "Copy settings to…".
automation-machines-copy-note = 哪些自动化已开启、由哪台计算机运行，保持不变。

# The Fleet's card.
runs-on-title = 默认计算机

# Under it.
runs-on-body = 为所有没有专属计算机的仓库运行自动化。它关机时，这些自动化不会运行。

# Over the repositories with a Machine of their own, under the default.
runs-on-except = 例外

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository }（{ $machine }）

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }（请选择计算机）

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = 没有 git 远程仓库的仓库

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = 正在等待 { $machine } 停止处理此仓库共享的事项。

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = 正在等待 { $machine } 停止处理此仓库共享的事项，但无法连接它。

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = 正在等待 { $machine } 停止处理此仓库共享的事项，但它需要更新。

# The picker while nothing is chosen.
runs-on-choose = 选择计算机

# An alert while automations were on and nothing is chosen.
runs-on-stopped = 你的自动化已停止。请选择运行它们的计算机。

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = 正在等待 { $machine } 停止。那里已开始的工作会运行到结束。

# The same when it can't be reached.
runs-on-waiting-unreachable = 正在等待 { $machine } 停止，但无法连接它。
runs-on-waiting-older = 正在等待 { $machine } 停止，但它需要更新。

# Stops waiting for an unreachable Machine.
runs-on-give-up = 停止等待

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } 运行的是另一个版本的 Ensemblr。更新之前，它仍可能运行在那里开启的内容。

# Opens the four limits.
runs-on-limits = 此选择的局限

# A limit of the one-Machine rule.
runs-on-limit-removed = 你移除或放弃的计算机，在得知此事之前仍会启动新的运行。它已经启动的工作会运行到结束。

# A limit of the one-Machine rule.
runs-on-limit-apart = 尚未相遇的计算机各自运行，相遇时会把正在运行的做完。在彼此无法连接的计算机上做出的两次选择，在相遇之前可能同时运行。

# A limit of the one-Machine rule.
runs-on-limit-again = 切换之后，再次就绪的事项，或你在旧计算机上继续的 Session，可能导致第二次启动。

# A limit of the one-Machine rule.
runs-on-limit-backup = 从旧备份恢复的计算机，在连上设备群之前可能以为自己仍被选中。

# The question's title. $machine is the one given up on.
give-up-title = 停止等待 { $machine }？

# Its body. $selected stops waiting for it.
give-up-body = 如果它不会再回来，请这样做。之后 { $selected } 不再等待它停止。
give-up-body-alone = 如果它不会再回来，请这样做。之后你的设备群不再等待它停止。

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = 如果 { $machine } 仍在某处开着，在重新连上设备群之前，它仍可能启动自动化。它已经启动的工作会运行到结束。

# Its button.
give-up-ok = 停止等待

# Members that can't be reached now. $machines are their names.
give-up-unreachable = 现在无法连接 { $machines }，它稍后才会得知。在此期间请勿在那里选择其他计算机。

# Added to the removal of the selected Machine.
give-up-remove-selected = 在你选择另一台计算机之前，自动化会停止。

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = 在你为 { $repositories } 选择另一台计算机之前，它们的自动化会停止。

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = 在 { $machine } 上运行自动化？

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } 会完成已为 { $repositories } 开始的工作。你的其他仓库保持不变。
       *[other] { $machine } 会完成已为 { $repositories } 开始的工作。你的其他仓库保持不变。
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = 在 { $machine } 上运行 { $repository }？

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = 在默认计算机 { $machine } 上运行 { $repository }？

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = 默认值更改时，{ $repository } 仍在 { $machine } 上。

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = 此后，{ $repository } 跟随默认值。

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = 此后，设备群中的其他计算机不再运行 { $repository }。

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } 仍在其专属计算机 { $machine } 上。

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = 在你为 { $repository } 选择另一台计算机之前，它会保持停止。

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } 不在 { $machine } 上，因此在你在那里新建工作区之前，其自动化不会运行。
       *[other] { $repository } 不在 { $machine } 上，因此在你在那里新建工作区之前，其自动化不会运行。
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } 在 { $machine } 上尚未声明任何自动化。

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } 和 { $second } 从同一个 Linear 团队 { $name } 接手事项。它们必须在同一台计算机上运行。
        [linear-project] { $first } 和 { $second } 从同一个 Linear 项目 { $name } 接手事项。它们必须在同一台计算机上运行。
        [kaneo] { $first } 和 { $second } 从同一个 Kaneo 项目 { $name } 接手事项。它们必须在同一台计算机上运行。
       *[forge] { $first } 和 { $second } 都从 { $name } 接手事项。它们必须在同一台计算机上运行。
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = 为 { $second } 也选择 { $machine }，或在“事项”中更改它的关联。

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] 两者都在 { $machine } 上运行
       *[other] 全部在 { $machine } 上运行
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = { $repository } 的事项

# Its first sentence on a first choice.
choose-machine-first = 此后，设备群中的其他计算机不再运行自动化。

# Over the list of automations.
choose-machine-turn-on = 在那里开启

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = 标记为 { $marker } 的事项

# The button. $machine is the one chosen.
choose-machine-ok = 在 { $machine } 上运行

# The button while it works.
choose-machine-working = 正在开启…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = 正在读取 { $machine } 可以运行的内容…

# The Machine declares none. $machine is it.
choose-machine-empty = { $machine } 上还没有仓库声明自动化。

# The automations couldn't be read. $machine is it.
choose-machine-failed = 无法读取 { $machine } 的自动化。
choose-machine-selected-unread = 无法读取 { $machine } 上当前运行的内容。

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = 查看期间 { $name } 发生了变化。请再检查一次。
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = 打开此窗口后，自动化的运行位置发生了变化，因此未再做任何更改。请关闭窗口，然后重新选择。
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = { $machine } 上的这些开关已经更改：{ $names }。
choose-machine-move-default = { $count ->
        [one] { $machine } 会完成已开始的工作。
       *[other] { $machine } 会完成已开始的工作。
    }
choose-machine-moves = { $count ->
        [one] 将移动的仓库：{ $repositories }。
       *[other] 将移动的仓库：{ $repositories }。
    }
