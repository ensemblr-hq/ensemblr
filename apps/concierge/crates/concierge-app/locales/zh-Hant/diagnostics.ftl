## Settings > Diagnostics: the daemon, the agents, this machine, storage and logs.

# Line under the pane's top, beside the Refresh button.
diagnostics-intro = 查看 Concierge、代理程式執行工具和此裝置的目前狀態。

# Button that reads the diagnostics again; keep it short.
diagnostics-refresh = 重新整理

# Alert when the diagnostics couldn't be read. { $reason } is why.
diagnostics-read-failed = 無法讀取診斷資訊：{ $reason }

# Row label: the daemon (the background service) and, in Logs, where its log goes.
diagnostics-row-daemon = 背景服務程式

# Row label: a version number.
diagnostics-row-version = 版本

# Row label: how long the daemon has run.
diagnostics-row-running-for = 執行時間

# Row label: the daemon's process.
diagnostics-row-process = 處理程序

# Row value: the daemon's process id. { $pid } is the number.
# Same as English.
diagnostics-process-pid = pid { $pid }

# Row label: the daemon's socket path.
diagnostics-row-socket = 通訊端

# Button that restarts the daemon's service; keep it short.
diagnostics-restart-service = 重新啟動服務

# Button that cancels a restart waiting for working Tasks; keep it short.
diagnostics-cancel = 取消

# Note above the command that restarts the daemon from a terminal; it ends in a colon because the command follows.
diagnostics-restart-note = 等進行中的任務結束後再重新啟動，與在終端機執行下列指令相同：

# Row label: the program a Harness runs.
diagnostics-row-program = 程式

# Row label: whether a Harness is signed in.
diagnostics-row-signed-in = 已登入

# Row label: a sign-in the daemon started.
diagnostics-row-sign-in = 登入

# Status word when Claude Code isn't found; one or two words.
diagnostics-not-found = 找不到

# Reason under "Not found" for Claude Code. "claude" is the program's name.
diagnostics-not-found-reason = 請安裝 Claude Code，或將 claude 加入 PATH。

# Row label: the sandbox that confines Tasks.
diagnostics-row-sandbox = 沙盒

# Row label: the Wayland layer shell (Linux only).
# Same as English.
diagnostics-row-layer-shell = Layer shell

# Row label: the display server, Wayland or X11 (Linux only).
diagnostics-row-display-server = 顯示伺服器

# Row label for the global hotkey on macOS.
diagnostics-row-hotkey-macos = 全域快速鍵

# Row label for the global hotkey on Linux: the GlobalShortcuts portal.
diagnostics-row-hotkey-linux = GlobalShortcuts 入口

# Section title: what this computer supports.
diagnostics-section-machine = 此裝置

# Section title: the login shell's environment.
diagnostics-section-environment = 環境

# Line under the Environment title.
diagnostics-environment-line = 所有代理程式都使用登入 Shell 的環境。診斷資訊只顯示其中的 PATH。

# Row value when the daemon found no login shell PATH. PATH is the environment variable's name.
diagnostics-path-none = 找不到登入 Shell 的 PATH，顯示背景服務自身的 PATH。

# Section title: where Concierge keeps its data.
diagnostics-section-storage = 儲存空間

# Size line under a storage path when the size couldn't be read.
diagnostics-storage-unmeasured = 無法計算大小

# Button that opens the folder holding Concierge's data in the file manager.
diagnostics-open-data-folder = 開啟資料所在資料夾

# Storage row label: the database.
diagnostics-storage-database = 資料庫

# Storage row label: the Projects folder.
diagnostics-storage-projects = 專案

# Storage row label: the Scratch folder.
diagnostics-storage-scratch = 暫存區

# Section title: where the logs go.
diagnostics-section-logs = 記錄

# Tooltip on the button that copies the daemon's log path.
diagnostics-copy-path = 複製路徑

# Where the daemon's log goes when it writes to standard error.
diagnostics-log-stderr = 啟動它的程式所接收的標準錯誤輸出。

# Where the daemon's log goes before the daemon has answered.
diagnostics-log-pending = 背景服務回應後會顯示。

# Row label: the app's own log.
diagnostics-row-this-app = 此應用程式

# Where the app's log goes on Linux; it ends in a colon because a command follows.
diagnostics-app-log-journal = 標準錯誤輸出。從桌面啟動時，通常會寫入工作階段的日誌：

# Where the app's log goes on macOS; it ends in a colon because a command follows.
diagnostics-app-log-macos = macOS 不保留標準錯誤輸出。若要查看，請結束 Concierge，再從終端機啟動：

# Button that copies the whole diagnostics report to the clipboard.
diagnostics-copy-diagnostics = 複製診斷資訊

# Note beside the Copy diagnostics button after a copy.
diagnostics-copied-note = 已複製。只包含 PATH，不含機密資料或其他環境變數值。

# Note beside the Copy diagnostics button before a copy.
diagnostics-copy-note = 供回報問題使用。只包含 PATH，不含機密資料或其他環境變數值。

# Under the Restart button while the service restarts.
diagnostics-restart-asking = 正在重新啟動服務…

# Under the Restart button while the daemon waits for working Tasks. { $count } is how many.
diagnostics-restart-waiting = 將在 { $count } 個任務結束後重新啟動…

# Under the Restart button while the daemon restarts.
diagnostics-restart-restarting = 正在重新啟動…

# Under the Restart button when the restart failed. { $message } is why.
diagnostics-restart-failed = 無法重新啟動服務。{ $message }

## Status words: one or two words with a coloured dot.

# Status word: the daemon answers.
diagnostics-word-running = 執行中

# Status word: the app is connecting to the daemon.
diagnostics-word-connecting = 正在連線

# Status word: the daemon doesn't answer.
diagnostics-word-not-reachable = 無法連線

# Status word: nothing is known yet or the daemon said nothing.
diagnostics-word-unknown = 未知

# Status word: a Harness isn't installed on this Machine.
diagnostics-word-not-installed = 未安裝

# Status word: yes, signed in.
diagnostics-word-yes = 是

# Status word: no, not signed in.
diagnostics-word-no = 否

# Status word: a sign-in is waiting for the user in the browser.
diagnostics-word-waiting = 等待中

# Status word: a sign-in failed.
diagnostics-word-failed = 失敗

# Status word: something works.
diagnostics-word-available = 可用

# Status word: something doesn't work here.
diagnostics-word-unavailable = 無法使用

# Status word: still asking.
diagnostics-word-checking = 正在檢查

# Status word: the global hotkey is turned off.
diagnostics-word-off = 關閉

## Status reasons: the sentence under a status word.

# Reason: the version of Claude Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-claude = 版本低於 Concierge 支援的最低版本 { $oldest }。請執行「claude update」，或使用原本的安裝方式更新

# Reason: the version of Codex, Pi or Muse Code is too old. { $oldest } is the oldest supported version.
diagnostics-too-old-harness = 版本低於 Concierge 支援的最低版本 { $oldest }。請使用原本的安裝方式更新

# The same, where the update is offered below. $oldest is the oldest version that works.
diagnostics-too-old-updatable = 版本低於 Concierge 支援的最低版本 { $oldest }

# Reason under "Not installed". { $program } is the program's name, such as codex.
diagnostics-not-installed-reason = 將 { $program } 加入 PATH 後，Concierge 就能找到它

# Reason under "Yes" for Pi: what signed in means for it.
diagnostics-pi-signed-in = 模型由你的供應商提供

# Reason under "No": the sign-in button is above; the command follows after the colon.
diagnostics-sign-in-or-run = 在下方登入，或在終端機執行：

# Reason when a Harness's program isn't installed. { $program } is its name.
diagnostics-program-missing = 尚未安裝 { $program }

# Reason when Claude Code isn't installed. "claude" is the program's name.
diagnostics-claude-missing = 尚未安裝 claude

# Reason under "Yes" for Claude Code. { $how } says how it is signed in.
diagnostics-signed-in-with = 使用 { $how }

# Reason while a sign-in waits. { $target } is the service signed in to.
diagnostics-sign-in-waiting = 正在瀏覽器中登入 { $target }

# Reason under the portal's status when its keys can't be changed by the app.
diagnostics-portal-keys = 請在桌面環境的設定中變更快速鍵

# Reason under "Off". { $switch } is an environment variable's name.
diagnostics-hotkey-off = 已由 { $switch } 關閉

# Reason when the compositor has no layer shell.
diagnostics-layer-missing = 此合成器未提供 Layer Shell，因此快速面板會以一般視窗顯示

# Reason when the display server is X11, which has no layer shell.
diagnostics-layer-x11 = X11 未提供 Layer Shell，因此快速面板會以一般視窗顯示
