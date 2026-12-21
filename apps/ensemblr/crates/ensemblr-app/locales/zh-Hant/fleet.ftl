## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = 裝置群組

# The note under the Fleet section's title.
fleet-section-note = 群組中的裝置無須登入即可連線至彼此的環境，並共用 Linear、Kaneo 與 Infisical 帳號及密鑰。每部裝置保留自己的金鑰。

# Heading of the card describing this computer.
fleet-this-title = 此裝置

# Status when this Machine is in no Fleet.
fleet-not-joined = 未加入裝置群組

# Explains how to join a Fleet.
fleet-not-joined-body = 請在透過 SSH 連線的環境中選擇「加入我的裝置群組」。兩部裝置都會取得金鑰並交換位址。

# Status when this Machine is in a Fleet.
fleet-in-fleet = 已加入裝置群組

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = 指紋 { $fingerprint }

# Heading of the listening choice.
fleet-listen-title = 監聽

# Listening choice: every network interface.
fleet-listen-all = 所有網路介面

# Listening choice: only chosen addresses.
fleet-listen-chosen = 指定的位址

# Listening choice: not listening.
fleet-listen-off = 關閉

# Explains the "Every interface" choice.
fleet-listen-all-note = 裝置群組中的任何裝置都能透過此裝置所在的任何網路連線。

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = 只在這些位址接受裝置群組連線。

# Explains the "Off" choice.
fleet-listen-off-note = 不接受連入。此裝置仍可連線至其他裝置。

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = 尚未選取位址。請至少選取一個位址，才能接受連入。

# Label before the addresses this Machine listens on.
fleet-listening-on = 監聽位址

# The disclosure that holds the port and the hostnames.
fleet-reach-title = 連接埠與主機名稱

# Label of the port field.
fleet-port = 連接埠

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = 連接埠須為 1 至 65535 之間的數字。

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = 預設

# Heading of the hostnames list.
fleet-hostnames-title = 主機名稱

# Explains what hostnames are for.
fleet-hostnames-note = 位址變更時，其他裝置可嘗試使用這些名稱，例如 DNS 或 tailnet 的名稱。

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = 新增

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = 移除此主機名稱

# Shown when no hostname was added.
fleet-hostnames-none = 尚未加入主機名稱。

# Heading of the list of Machines in the Fleet.
fleet-members-title = 成員

# Shown when the Fleet has no other Machine.
fleet-members-none = 目前沒有其他裝置。

# Badge on the row that is this Machine; keep it short.
fleet-member-you = 此裝置

# A member's status: it answers.
fleet-member-reachable = 可連線

# A member's status: it doesn't answer.
fleet-member-unreachable = 無法連線

# A member's status while it is being checked.
fleet-member-checking = 正在檢查

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = 由 { $name } 加入

# A member's ⋯ button: its tooltip.
fleet-more = 更多操作

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = 加入我的裝置群組

# Note shown on a Mac before the first add.
fleet-add-mac-note = macOS 第一次會詢問是否允許連入連線。請選擇允許，其他裝置才能連線到此裝置。

# Button label while adding; keep it short.
fleet-adding = 正在加入

# Tooltip of "Add to My Fleet".
fleet-add-tip = 兩部裝置都會加入群組，並取得彼此的連線資訊。

# Headline when adding failed; a reason may follow.
fleet-add-failed = 無法加入裝置群組。

# Toast after a Machine was removed.
fleet-removed-from-fleet = 已從裝置群組移除

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = 已不在此裝置群組中

# Toast when removing failed.
fleet-remove-failed = 無法從裝置群組移除。請重試。

# Toast when saving a Fleet setting failed.
fleet-save-failed = 無法儲存。請重試。

# Cancel button of the Remove dialog.
fleet-cancel = 取消

# Confirm button of the Remove dialog.
fleet-remove-ok = 從裝置群組移除

# Menu item that adds to My Fleet.
fleet-menu-add = 加入我的裝置群組

# Menu item that opens the Remove dialog.
fleet-menu-remove = 從裝置群組移除…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = 裝置群組…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = 透過你的裝置群組

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = 透過你的裝置群組，或 { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = 要從裝置群組移除 { $name } 嗎？

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } 必須重新加入後，才能再次連線至這裡的環境。

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = 得知後，它會立即清除群組共用的內容。

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = 它加入的 { $added } 仍會保留為群組成員。

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } 沒有可儲存裝置群組金鑰的鑰匙圈。請開啟設定中的整合頁面並選擇「{ $choice }」，再重新加入。

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } 沒有可儲存裝置群組金鑰的鑰匙圈。請在 { $machine } 上執行 `ensemblr secrets use-file-store`，再重新加入。

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = 無法加入裝置群組。{ $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = 此裝置尚未加入裝置群組。

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = 嘗試於 { $tried } 連線至 { $name }，未收到回應。

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } 需要更新：它使用裝置群組通訊協定版本 { $theirs }，此端為 { $ours }。

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = 此裝置需要更新：另一端使用裝置群組通訊協定版本 { $theirs }，此端為 { $ours }。

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = 等候 { $name } 回應逾時。

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = 如果 { $name } 遺失

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = 它的副本仍會保留。以下步驟可讓副本失效。

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = 中斷連線後重新連線。

# The step for every Kaneo account.
fleet-remove-lost-kaneo = 在 Kaneo 中更換 API 金鑰或結束工作階段。

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = 在 Infisical 中更換用戶端密鑰。

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
       *[other] { $count } 個共用密鑰
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
       *[other] 在其來源處更換值。
    }

fleet-shared-notice = 群組現在會共用 Linear、Kaneo 與 Infisical 帳號及密鑰。各裝置間內容不同的項目會保留在各自裝置上，並標示為「僅限此裝置」。
