## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = 设备群

# The note under the Fleet section's title.
fleet-section-note = 设备群中的计算机无需登录即可互访各自的环境，并共享 Linear、Kaneo 和 Infisical 账户以及密钥。每台计算机都保存自己的身份密钥。

# Heading of the card describing this computer.
fleet-this-title = 此计算机

# Status when this Machine is in no Fleet.
fleet-not-joined = 未加入设备群

# Explains how to join a Fleet.
fleet-not-joined-body = 在通过 SSH 连接的环境上选择「添加到我的设备群」即可加入。两台计算机将各自获得密钥并记录对方的地址。

# Status when this Machine is in a Fleet.
fleet-in-fleet = 已加入设备群

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = 指纹 { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = 监听

# Listening choice: every network interface.
fleet-listen-all = 所有网络接口

# Listening choice: only chosen addresses.
fleet-listen-chosen = 所选地址

# Listening choice: not listening.
fleet-listen-off = 关闭

# Explains the "Every interface" choice.
fleet-listen-all-note = 设备群中的任何计算机都可通过本机所在的任一网络连接。

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = 仅以下地址接受设备群连接。

# Explains the "Off" choice.
fleet-listen-off-note = 本机不接受传入连接，仍可连接其他计算机。

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = 尚未选择地址。至少选择一个地址才会监听。

# Label before the addresses this Machine listens on.
fleet-listening-on = 监听地址

# The disclosure that holds the port and the hostnames.
fleet-reach-title = 端口和主机名

# Label of the port field.
fleet-port = 端口

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = 端口号必须在 1 到 65535 之间。

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = 默认

# Heading of the hostnames list.
fleet-hostnames-title = 主机名

# Explains what hostnames are for.
fleet-hostnames-note = 地址变化时，其他计算机可尝试这些名称，例如 DNS 或 tailnet 中的名称。

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = 添加

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = 移除此主机名

# Shown when no hostname was added.
fleet-hostnames-none = 尚未添加主机名。

# Heading of the list of Machines in the Fleet.
fleet-members-title = 成员

# Shown when the Fleet has no other Machine.
fleet-members-none = 还没有其他计算机。

# Badge on the row that is this Machine; keep it short.
fleet-member-you = 此计算机

# A member's status: it answers.
fleet-member-reachable = 可连接

# A member's status: it doesn't answer.
fleet-member-unreachable = 无法连接

# A member's status while it is being checked.
fleet-member-checking = 正在检查

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = 由 { $name } 添加

# A member's ⋯ button: its tooltip.
fleet-more = 更多操作

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = 添加到我的设备群

# Note shown on a Mac before the first add.
fleet-add-mac-note = 首次连接时，macOS 会询问是否允许传入连接。请选择允许，否则其他计算机无法连接到本机。

# Button label while adding; keep it short.
fleet-adding = 正在添加

# Tooltip of "Add to My Fleet".
fleet-add-tip = 两台计算机都会加入设备群，并记录对方的连接方式。

# Headline when adding failed; a reason may follow.
fleet-add-failed = 无法将其添加到设备群。

# Toast after a Machine was removed.
fleet-removed-from-fleet = 已从设备群移除

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = 已退出此设备群

# Toast when removing failed.
fleet-remove-failed = 无法从设备群移除，请重试。

# Toast when saving a Fleet setting failed.
fleet-save-failed = 无法保存，请重试。

# Cancel button of the Remove dialog.
fleet-cancel = 取消

# Confirm button of the Remove dialog.
fleet-remove-ok = 从设备群移除

# Menu item that adds to My Fleet.
fleet-menu-add = 添加到我的设备群

# Menu item that opens the Remove dialog.
fleet-menu-remove = 从设备群移除…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = 设备群…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = 通过你的设备群

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = 通过你的设备群或 { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = 从设备群移除 { $name }？

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } 需要重新加入，才能访问此处的任何环境。

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = 得知后，它会立即清除设备群共享的内容。

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = 它添加的 { $added } 将继续留在设备群中。

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } 没有可保存设备群密钥的密钥环。请在「设置」的「集成」中选择「{ $choice }」，再重新添加。

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } 没有可保存设备群密钥的密钥环。请在 { $machine } 上运行 `ensemblr secrets use-file-store`，再重新添加。

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = 无法将其添加到设备群。{ $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = 此计算机尚未加入设备群。

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = 尝试通过 { $tried } 连接 { $name }，均未收到响应。

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } 需要更新：其设备群协议版本为 { $theirs }，本机为 { $ours }。

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = 此计算机需要更新：其设备群协议版本为 { $theirs }，本机为 { $ours }。

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = 等待 { $name } 响应超时。

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = 如果 { $name } 丢失

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = 它的副本仍会保留。以下步骤可使副本失效。

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = 断开连接后重新连接。

# The step for every Kaneo account.
fleet-remove-lost-kaneo = 在 Kaneo 中更换 API 密钥或结束会话。

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = 在 Infisical 中更换客户端密钥。

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
       *[other] { $count } 个共享密钥
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
       *[other] 在其来源处更换值。
    }

fleet-shared-notice = 设备群现在共享 Linear、Kaneo 和 Infisical 账户以及密钥。各计算机间值不同的条目会保留在各自计算机上，并标记为“仅此计算机”。
