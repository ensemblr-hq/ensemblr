## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = 自动化在哪里运行

# Opens the Fleet section of Settings.
automation-machines-change = 更改

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = 选择计算机

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = 所有仓库的自动化都在 { $machine } 上运行。

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] { $stopping } 停止后，自动化会转到 { $machine }。那里已开始的工作会运行到结束。
   *[other] { $stopping } 停止后，自动化会转到 { $machine }。那里已开始的工作会运行到结束。
}

# Over the rows while nothing is chosen.
automation-machines-line-none = 尚未选择计算机，因此没有自动化会运行。

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 需要更新

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 无法连接

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 连接中

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = 没有仓库

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = 正在停止

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = 等待中

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = 检查中

# Under a row of another version.
automation-machines-note-older = 在更新之前，它仍可能运行在那里开启的内容。

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = 在它恢复连接之前，什么都不会运行。

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } 正在等待它。

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = 它上面没有这个仓库。在那里创建一个 Workspace 即可克隆。

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = 它不再开始新工作。它的工作结束后，由 { $machine } 接手。

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = 正在等待 { $stopping } 停止。

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = 它会先询问设备群，然后开始。

# Under a Machine reached over SSH only.
automation-machines-outside = 不在你的设备群中：无论选择哪台计算机，它都会运行在那里开启的内容。

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } 不在你的设备群中，因此可能与 { $selected } 运行相同的自动化。

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } 不在你的设备群中，因此会自行运行你在此开启的内容。

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = 那里未登录 { $tracker }。请在“设置”的“集成”中连接。

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = 需要登录 { $forge } 才能领取 issue。

# The label of a Machine's limit picker.
automation-machines-limit-label = 同时

# The limit picker's first choice.
automation-machines-limit-as-set = 按设定

# What the first choice means.
automation-machines-limit-as-set-detail = 以各仓库的设定为准

# Under the rows.
automation-machines-limit-hint = 同时：一台计算机在一个仓库中同时处理的 issue 数量。适用于该计算机上的所有仓库，不会修改任何文件。

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = 无法连接 { $machine }。
automation-machines-held-connecting = 正在连接 { $machine }。

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = { $machine } 上没有这个仓库。

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } 需要更新。

# The notice shown once after the upgrade.
automation-machines-notice = 你的自动化已停止：设备群现在只在一台计算机上运行它们。

# The notice's button.
automation-machines-notice-button = 选择计算机

# In "Copy settings to…".
automation-machines-copy-note = 哪些自动化已开启、由哪台计算机运行，保持不变。

# The Fleet's card.
runs-on-title = 自动化运行于

# Under it.
runs-on-body = 只有这台计算机为所有仓库运行自动化并领取 issue。它关机时，什么都不会运行。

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
runs-on-give-up = 它不会回来了

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } 运行的是另一个版本的 Ensemblr，仍可能运行在那里开启的内容。更新后此规则才对它生效。

# Opens the four limits.
runs-on-limits = 此选择的局限

# A limit of the one-Machine rule.
runs-on-limit-removed = 你移除或放弃的计算机，在得知此事之前仍会启动新的运行。它已经启动的工作会运行到结束。

# A limit of the one-Machine rule.
runs-on-limit-apart = 尚未相遇的计算机各自运行，相遇时会把正在运行的做完。在彼此无法连接的计算机上做出的两次选择，在相遇之前可能同时运行。

# A limit of the one-Machine rule.
runs-on-limit-again = 切换之后，再次就绪的 issue，或你在旧计算机上继续的 Session，可能导致第二次启动。

# A limit of the one-Machine rule.
runs-on-limit-backup = 从旧备份恢复的计算机，在连上设备群之前可能以为自己仍被选中。

# The question's title. $machine is the one given up on.
give-up-title = { $machine } 不会回来了？

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } 将不再等待它。如果 { $machine } 仍在某处开着，在重新连上设备群之前，它也可能启动自动化。它已经启动的工作会运行到结束。
give-up-body-alone = 你的设备群将不再等待它。如果 { $machine } 仍在某处开着，在重新连上设备群之前，它也可能启动自动化。它已经启动的工作会运行到结束。

# Its button.
give-up-ok = 不再等待它

# Members that can't be reached now. $machines are their names.
give-up-unreachable = 现在无法连接 { $machines }，它稍后才会得知。在此期间请勿在那里选择其他计算机。

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = 自动化正在它上面运行，在你选择另一台计算机之前会停止。如果 { $machine } 仍在某处开着，在重新连上设备群之前，它可能继续启动自动化。它已经启动的工作会运行到结束。

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = 在 { $machine } 上运行自动化？

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $machine } 会先停止。那里已开始的工作会运行到结束。

# Its first sentence on a first choice.
choose-machine-first = 此后，设备群中的其他计算机不再运行自动化。

# Over the list of automations.
choose-machine-turn-on = 在那里开启

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = 标记为 { $marker } 的 issue

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = { $machine } 上没有：{ $repositories }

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
