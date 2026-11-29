## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = 运行 Ensemblr 的计算机。每台计算机各自运行一份 Ensemblr。
# The own Environment, on a Mac.
environments-this-machine-mac = 此 Mac
# The own Environment, on Linux.
environments-this-machine-other = 此计算机
# The section holding the list.
environments-list-title = 你的计算机
# The pane's add button.
environments-add = 添加环境…
# Its tooltip.
environments-add-tip = 通过 SSH 连接到另一台计算机
# What the own Environment's route says.
environments-route-own = 在此计算机上
# A fact value when nothing is known yet.
environments-unknown = 尚未确定
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = 重新连接
# The row's ⋯ button: its tooltip.
environments-more = 更多操作
# The ⋯ menu: show the log.
environments-show-log = 显示日志
# Hide it.
environments-hide-log = 隐藏日志
# Edit the entry.
environments-edit = 编辑…
# Remove the entry.
environments-remove = 移除…
# Nothing in the log yet.
environments-log-empty = 没有可显示的内容。对端 Ensemblr 尚未发来消息。
# The empty list, under the own row.
environments-none-added = 还没有其他计算机。添加后即可在对端运行智能体，并在此处操作。
# What it explains.
environments-remove-body = Ensemblr 将不再连接到该计算机。该计算机上的内容不会改变：其工作区和会话仍保留在原处，你也可以再次添加它。
# Its button.
environments-remove-ok = 移除
# The Cancel button.
environments-cancel = 取消
# How an Environment stands, as the chip says.
environments-state-ready = 已连接
# Connecting.
environments-state-connecting = 正在连接
# Can't be reached.
environments-state-unreachable = 无法连接
# Needs an update.
environments-state-update = 需要更新
# Its title.
environments-add-title = 添加环境
# Its title while editing.
environments-edit-title = 编辑环境
# What it is.
environments-add-body = Ensemblr 使用你自己的 SSH 配置登录，可直接使用 ~/.ssh/config 中的主机。目标计算机必须已安装 Ensemblr。
# Field label.
environments-field-host = 主机
# Its placeholder.
environments-field-host-placeholder = build-box 或 build.example.com
# Field label.
environments-field-user = 用户
# Field label.
environments-field-port = 端口
# Placeholder.
environments-field-optional = 可选
# Field label.
environments-field-key = 密钥文件
# The key file's picker.
environments-key-choose = 选择
# No key file.
environments-key-none = 使用默认密钥或 SSH 代理
# The Advanced disclosure.
environments-advanced = 高级
# The remote command.
environments-field-command = 远程命令
# Its note.
environments-field-command-note = 留空可自动查找目标计算机上的 Ensemblr。
# The connect button.
environments-connect = 连接
# While dialing.
environments-connecting = 正在连接…
# After a successful connection: the save button.
environments-save = 添加
# Save after editing.
environments-save-edit = 保存
# Try again after a failure.
environments-try-again = 重试
# The failure's title.
environments-failed = 无法连接
# What a form problem says.
environments-problem-host = 请输入主机名或地址。
# A host that ssh would read as an option.
environments-problem-host-dash = 主机名不能以连字符开头。
# A bad port.
environments-problem-port = 端口号必须在 1 到 65535 之间。
# A user that ssh would read as an option.
environments-problem-user = 用户名不能以连字符开头。
# Their note.
environments-secret-note = Ensemblr 会把输入传给 ssh，只有你选择记住时才会保存。Ensemblr 不会直接向另一台计算机发送这些信息。
# The remember switch.
environments-remember = 存入钥匙串
# The field's placeholder.
environments-secret-placeholder = 密码
# The passphrase's.
environments-passphrase-placeholder = 密钥口令
# Submit.
environments-submit = 继续
# A new host's title.
environments-host-key-title = 信任这台计算机？
# What it says above ssh's text.
environments-host-key-body = 这是你首次连接到此计算机。请确认指纹与预期一致。
# Its button.
environments-host-key-ok = 连接
# Other questions.
environments-other-title = ssh 请求输入
# Their field.
environments-other-placeholder = 回答
# The mismatch screen's title.
environments-mismatch-title = 版本不匹配
# Its action.
environments-mismatch-retry = 重新检查
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = 选择要查看设置的计算机
# A greyed switcher entry's tip.
environments-switch-offline = 未连接
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = 将这些设置复制到另一台计算机
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = 请直接输入目标计算机上的路径。此选择器只能浏览本机。
# The Environments section of the sidebar.
environments-section = 环境
# A greyed row's line.
environments-cant-reach = 无法连接
# Its click.
environments-retry-now = 立即重试

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = 版本 { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = ssh 输出
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count } 个地址
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = 移除 { $name }？
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = 与 { $of } 为同一环境
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = 已连接到 { $machine }，正在运行 Ensemblr { $version }。
# A password prompt's title. `$host` is the computer asking.
environments-password-title = { $host } 的密码
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = { $file } 的密钥口令

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } 上运行的是旧版 Ensemblr。请在该计算机上更新 Ensemblr。
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = 此应用比 { $machine } 上的 Ensemblr 旧。请更新此应用。
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } 运行的 Ensemblr 版本不同。请更新较旧的一方。

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = { $machine } 上的 Ensemblr 比此应用旧。请在该计算机上更新 Ensemblr。
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } 运行的是 Ensemblr 的 { $theirs } 渠道，此应用的渠道为 { $ours }。各渠道只能连接同一渠道的环境。
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh 无法连接到 { $machine }。
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr 无法在 { $machine } 上启动。
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = { $machine } 未响应。

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = 正在读取 { $machine } 的设置…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = 无法连接到 { $machine }。连接后会在这里显示其设置。

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = 其他计算机
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = 使用默认密钥
