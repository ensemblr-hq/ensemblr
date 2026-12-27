## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Ensemblr 的背景服務程式拒絕了這項操作。

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr 已失去與背景服務程式的連線，正在重新連線。請稍後重試。
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr 無法連線至該電腦。請在側邊欄查看原因。
# Toast: the running daemon's version differs from the app's.
failures-incompatible = 背景服務程式的版本不同。請結束 Ensemblr 並停止背景服務程式，以啟動版本相符的服務。
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = 有代理程式啟動了 Ensemblr。代理程式應透過控制工具存取 Ensemblr，而不是透過它的 socket。
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr 無法啟動背景服務程式。請在記錄中查看原因。

# Toast: the Harness refused a request.
failures-refused = 代理程式執行工具拒絕了要求。
failures-command-unavailable = 代理程式執行工具未在此工作階段載入 Ensemblr 的 { $command }，因此訊息未傳送。
# Toast: a background run's output was cleaned up.
failures-background-run-gone = 此次執行的輸出已無法取得。
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = 中斷的輪次未及時結束，無法清除目標。

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = 該檔案已不存在。
failures-blob-outside-reach = Ensemblr 無法開啟該檔案。
failures-blob-changed = 讀取期間，檔案發生變更。請重試。
failures-blob-too-large = 檔案太大，無法在此開啟。

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = 檔案大小超過附件上限 { $max } MB。
failures-upload-unknown = 找不到上傳內容。請重新附加檔案。
failures-upload-garbled = 收到的檔案不完整。請重新附加檔案。
failures-upload-disk = 另一部電腦無法儲存該檔案。

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = 該資料夾不存在。
failures-folder-not-a-folder = 該項目並非資料夾。
failures-folder-denied = Ensemblr 無法讀取該資料夾。

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = 只有已安裝的 Ensemblr 才能執行此操作。
failures-cutover-legacy-running = 請結束 Ensemblr 0.2，再重新檢查。
failures-cutover-stale-plan = 核對後，Ensemblr 0.2 的檔案已變更。請在套用前重新檢查。
failures-cutover-unsafe-source = Ensemblr 0.2 的資料夾路徑不安全。請選擇其他資料夾。
failures-cutover-scan = Ensemblr 無法檢查 0.2 的安裝內容。請在背景服務程式記錄中查看原因。
failures-cutover-apply = Ensemblr 未能完成新增。0.2 的檔案仍在原處。常駐程式記錄中有詳細資訊。

# Toast: a request the daemon couldn't take.
failures-request-invalid = Ensemblr 的背景服務程式未接受該要求。請一併更新應用程式和背景服務程式。
failures-internal = 背景服務程式發生錯誤。請查看背景服務程式記錄。
failures-unknown-project = 該專案已不存在。
failures-unknown-workspace = 該工作區已不存在。
failures-workspace-busy = 該工作區正在處理其他操作。請等候完成後重試。
failures-no-live-workspace = 該工作區沒有工作樹。
failures-already-archived = 該工作區已封存。
failures-not-archived = 該工作區尚未封存。
failures-not-merged = 該工作區的拉取請求或合併請求尚未合併，無法接續工作。
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = 繼續會覆寫 { $files } 中尚未提交的變更。請先提交或捨棄，再繼續。
failures-capture-failed = 無法保留工作區的成果，未移除任何內容。
failures-project-has-locked-workspaces = 專案中還有 { $count } 個已鎖定的封存工作區。
failures-workspace-locked = 這個封存工作區已鎖定。
failures-project-has-workspaces = 該專案仍有 { $count } 個使用中的工作區。

# Part of a sentence naming changed files, when none are known.
failures-files-none = 部分檔案
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first }和{ $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown }及另外 { $rest } 個

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } 並非 Git 儲存庫。
failures-not-repository-root = 請開啟工作副本的根目錄：{ $root }。
failures-path-exists = { $path } 已存在。
failures-settings-unparseable = 無法剖析 { $path }。
failures-forbidden-place = { $path } 屬於 Ensemblr 0.2 或 Concierge。
# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] GitLab CLI（glab）尚未安裝或尚未登入。
   *[other] GitHub CLI（gh）尚未安裝或尚未登入。
}
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] GitLab CLI 執行失敗。請執行 glab auth status 查看原因。
   *[other] GitHub CLI 執行失敗。請執行 gh auth status 查看原因。
}

failures-git-failed = Git 執行失敗。請在背景服務程式記錄中查看輸出。
failures-branch-not-found = 找不到分支 { $branch }。
failures-branch-checked-out-workspace = 另一個工作區已取出 { $branch }。
failures-branch-checked-out-root = 專案自己的資料夾已取出 { $branch }。請在該資料夾切換至其他分支，或以此分支建立新分支。
failures-branch-checked-out-elsewhere = { $path } 已取出 { $branch }。請在該資料夾切換至其他分支、移除工作樹，或以此分支建立新分支。
failures-branch-exists = 分支 { $branch } 已存在。
failures-branch-pinned = { $branch } 並非此工作區建立，因此會保留名稱。
failures-invalid-branch-name = { $branch } 不是有效的分支名稱。
failures-base-branch-missing = 此專案沒有可作為起點的基底分支。
failures-pull-request-not-found = 拉取請求或合併請求 #{ $number } 不存在。
failures-fork-asks = 此請求來自不屬於你的儲存庫。Ensemblr 會在執行它的程式碼之前先詢問。
failures-issue-not-found = 找不到議題 #{ $number }。
failures-issue-not-open = 議題 #{ $number } 在此儲存庫中已不再是開放且無人認領的狀態。
failures-not-nameable = 你已為該工作區命名，代理程式會保留此名稱。

# Toast: why a name was refused.
failures-name-empty = 名稱不得空白。
failures-name-too-long = 名稱太長，最多可有 64 個字元。
failures-name-leading-dot = 名稱不得以句點開頭。
failures-name-disallowed = 名稱可使用英文字母、數字、空格、句點、連字號和底線。

# Toast: agents and their chats.
failures-chat-closed = 該聊天已關閉。
# $model is a model name.
failures-unknown-model = 沒有代理程式能執行模型 { $model }。
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } 無法使用。
failures-chat-not-running = 該聊天未在執行。
failures-model-on-other-harness = { $model } 由 { $harness } 執行。
failures-branch-unsupported = { $harness } 無法建立聊天分支。
failures-branch-point-missing = 該處沒有可用來建立分支的提示詞。
failures-harness-timed-out = { $harness } 未及時回應。請重試。
failures-no-reset-waiting = 不知道該頻率限制何時會重設。
failures-update-in-progress = Ensemblr 正在安裝更新。請稍後再次傳送訊息。
failures-turn-running = 請等待代理程式結束這一輪。
failures-unknown-prompt = 該問題已回答。
failures-invalid-reply = 這些回答與問題不符。

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } 未接受{ $setting ->
    [model] 模型
   *[thinking] 思考程度
    }「{ $value }」。
# The same, when the value isn't known.
failures-change-refused = { $harness } 未接受{ $setting ->
    [model] 模型
   *[thinking] 思考程度
    }的變更。

failures-move-moving = 此 Workspace 正在移動中。
failures-move-refused = 無法移動該 Workspace。
failures-fleet-not-joined = 這台電腦不在任何 Fleet 中。
failures-fleet-keyring = 這台電腦的鑰匙圈無法保存其 Fleet 金鑰。
failures-fleet-unknown-member = Fleet 中沒有這樣的成員。
