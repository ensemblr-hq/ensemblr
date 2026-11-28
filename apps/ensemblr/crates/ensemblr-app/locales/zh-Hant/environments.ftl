## Environments: Settings' pane, the Add dialog, ssh's questions, the version-mismatch screens and the sidebar's section.

# The line under the pane's title.
environments-pane-line = Ensemblr 可在這些電腦上工作。每部電腦各自執行一份 Ensemblr。
# The own Environment, on a Mac.
environments-this-machine-mac = 這部 Mac
# The own Environment, on Linux.
environments-this-machine-other = 這部電腦
# The section holding the list.
environments-list-title = 你的電腦
# The pane's add button.
environments-add = 新增環境…
# Its tooltip.
environments-add-tip = 透過 SSH 連線至另一部電腦
# What the own Environment's route says.
environments-route-own = 在此電腦上
# A fact value when nothing is known yet.
environments-unknown = 尚未得知
# The row's Reconnect button, an icon: its tooltip.
environments-reconnect = 重新連線
# The row's ⋯ button: its tooltip.
environments-more = 更多操作
# The ⋯ menu: show the log.
environments-show-log = 顯示記錄
# Hide it.
environments-hide-log = 隱藏記錄
# Edit the entry.
environments-edit = 編輯…
# Remove the entry.
environments-remove = 移除…
# Nothing in the log yet.
environments-log-empty = 沒有可顯示的記錄。該電腦上的 Ensemblr 尚未輸出任何內容。
# The empty list, under the own row.
environments-none-added = 尚未加入其他電腦。加入後，即可從這裡在該電腦上執行代理程式並工作。
# What it explains.
environments-remove-body = Ensemblr 會停止連線至該電腦。該電腦上的所有內容都會保留，包括工作區和工作階段。你可以再次加入它。
# Its button.
environments-remove-ok = 移除
# The Cancel button.
environments-cancel = 取消
# How an Environment stands, as the chip says.
environments-state-ready = 已連線
# Connecting.
environments-state-connecting = 連線中
# Can't be reached.
environments-state-unreachable = 無法連線
# Needs an update.
environments-state-update = 需要更新
# Its title.
environments-add-title = 新增環境
# Its title while editing.
environments-edit-title = 編輯環境
# What it is.
environments-add-body = Ensemblr 會使用你自己的 SSH 設定登入，可以直接使用 ~/.ssh/config 中的主機。該電腦必須已安裝 Ensemblr。
# Field label.
environments-field-host = 主機
# Its placeholder.
environments-field-host-placeholder = build-box 或 build.example.com
# Field label.
environments-field-user = 使用者
# Field label.
environments-field-port = 連接埠
# Placeholder.
environments-field-optional = 選填
# Field label.
environments-field-key = 金鑰檔案
# The key file's picker.
environments-key-choose = 選擇
# No key file.
environments-key-none = 使用預設金鑰或 SSH 代理程式
# The Advanced disclosure.
environments-advanced = 進階
# The remote command.
environments-field-command = 遠端指令
# Its note.
environments-field-command-note = 留空即可自動在該電腦上尋找 Ensemblr。
# The connect button.
environments-connect = 連線
# While dialing.
environments-connecting = 連線中…
# After a successful connection: the save button.
environments-save = 新增
# Save after editing.
environments-save-edit = 儲存
# Try again after a failure.
environments-try-again = 重試
# The failure's title.
environments-failed = 無法連線
# What a form problem says.
environments-problem-host = 請輸入主機名稱或位址。
# A host that ssh would read as an option.
environments-problem-host-dash = 主機名稱不得以連字號開頭。
# A bad port.
environments-problem-port = 連接埠須為 1 至 65535 之間的數字。
# A user that ssh would read as an option.
environments-problem-user = 使用者名稱不得以連字號開頭。
# Their note.
environments-secret-note = Ensemblr 會將資料交給 ssh，只有在你選擇儲存時才會保留。Ensemblr 本身不會將資料送往另一部電腦。
# The remember switch.
environments-remember = 儲存到鑰匙圈
# The field's placeholder.
environments-secret-placeholder = 密碼
# The passphrase's.
environments-passphrase-placeholder = 通關密語
# Submit.
environments-submit = 繼續
# A new host's title.
environments-host-key-title = 要信任這部電腦嗎？
# What it says above ssh's text.
environments-host-key-body = 你尚未連線過這部電腦。請確認指紋是否正確。
# Its button.
environments-host-key-ok = 連線
# Other questions.
environments-other-title = ssh 要求輸入
# Their field.
environments-other-placeholder = 回答
# The mismatch screen's title.
environments-mismatch-title = 版本不相符
# Its action.
environments-mismatch-retry = 再次檢查
# The switcher's tooltip; its label is the Environment's name.
environments-switch-tip = 選擇這些設定所屬的電腦
# A greyed switcher entry's tip.
environments-switch-offline = 未連線
# The Copy button's tooltip, beside the switcher.
environments-copy-tip = 將這些設定複製到另一部電腦
# The tooltip of a control that picks a file or folder on this computer,
# off while Settings edits another.
environments-pick-elsewhere = 此選擇器只能瀏覽本機。請輸入該電腦上的路徑。
# The Environments section of the sidebar.
environments-section = 環境
# A greyed row's line.
environments-cant-reach = 無法連線
# Its click.
environments-retry-now = 立即重試

## Sentences with names and counts.

# The row's Details disclosure, first part: the version, as in "Version 0.3.0 · 4 addresses · What ssh said". `$version` is the Environment's version.
environments-details-version = 版本 { $version }
# The row's Details disclosure, last part: a link to what ssh printed.
environments-details-said = ssh 輸出
# How many network addresses a Machine has, as in "1 address", "4 addresses".
environments-addresses = { $count } 個位址
# What the Remove dialog asks. `$name` is the Environment's name.
environments-remove-title = 要移除 { $name } 嗎？
# The Duplicate state's chip. `$of` is the name of the Environment it repeats.
environments-state-duplicate = 與 { $of } 是同一個環境
# The line after a good connection: what answered. `$machine` is its name, `$version` Ensemblr's version there.
environments-connected-line = 已連線至 { $machine }，該裝置正在執行 Ensemblr { $version }。
# A password prompt's title. `$host` is the computer asking.
environments-password-title = { $host } 的密碼
# A passphrase prompt's title. `$file` is the key file.
environments-passphrase-title = { $file } 的通關密語

## The version-mismatch message, naming the older side.

# The other computer runs the older Ensemblr. `$machine` is its name.
environments-mismatch-environment = { $machine } 的 Ensemblr 版本較舊。請在該裝置上更新 Ensemblr。
# This app is the older side. `$machine` is the other computer's name.
environments-mismatch-app = 此應用程式比 { $machine } 上的 Ensemblr 舊。請更新此應用程式。
# The other side said nothing about its version. `$machine` is its name.
environments-mismatch-unknown = { $machine } 正在執行不同版本的 Ensemblr。請更新較舊的一方。

## What a failed dial says, in words; ssh's own text goes under it verbatim.

# The other computer's Ensemblr is older than this app. `$machine` is its name.
environments-dial-no-pipe = { $machine } 上的 Ensemblr 比此應用程式舊。請在該裝置上更新 Ensemblr。
# The two sides are on different release channels. `$theirs` and `$ours` are channel names.
environments-dial-channel = { $machine } 使用 Ensemblr 的 { $theirs } 發佈管道，此應用程式使用 { $ours }。只有相同發佈管道才能彼此連線。
# ssh could not reach the computer. `$machine` is its name.
environments-dial-ssh = ssh 無法連線至 { $machine }。
# Ensemblr would not start on the computer. `$machine` is its name.
environments-dial-pipe = Ensemblr 無法在 { $machine } 上啟動。
# Nothing listens on the computer's socket. `$machine` is its name.
environments-dial-socket = { $machine } 沒有回應。

## Settings' header and panes.

# In place of a pane while another Environment's settings are on their way. `$machine` is its name.
environments-reading = 正在讀取 { $machine } 的設定…
# In place of a pane while that Environment can't be reached. `$machine` is its name.
environments-unreachable = 無法連線至 { $machine }。連線後，其設定會顯示在這裡。

## Fallbacks.

# The name of a Machine that has none yet.
environments-another-machine = 其他裝置
# The tooltip of the key file's clear button in the Add dialog.
environments-key-clear-tip = 使用預設金鑰
