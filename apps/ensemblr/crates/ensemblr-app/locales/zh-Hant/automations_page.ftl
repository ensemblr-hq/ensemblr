automations-page-add = 新增
automations-page-add-pickup = 議題自動接手…
automations-page-add-command = 排程指令…
automations-page-add-pickup-button = 新增自動接手
automations-page-add-command-button = 新增排程指令
automations-page-add-own = 或新增你自己的
automations-page-factory = 設定工廠
automations-page-add-factory = 設定工廠
automations-page-factory-button = 設定
automations-page-factory-body = 代理程式會分類你的議題，並為每個已就緒的議題開啟拉取請求。設定時會在新工作區開啟一個聊天，訊息已寫好：傳送它，合併該分支，然後在這裡開啟自動接手。
automations-page-creating = 正在建立工作區…
automations-page-runs-on = 執行於
automations-page-use-default = 使用預設值（{ $machine }）
automations-page-not-cloned-there = 那裡未複製
automations-page-change-default = 變更預設值…
automations-page-line-follows = 使用你的預設裝置。可以只為此儲存庫另選一部。
automations-page-line-own = 僅為此儲存庫選擇。你的預設裝置是 { $machine }。
automations-page-line-own-alone = 僅為此儲存庫選擇。
automations-page-line-no-remote = 沒有 git 遠端時，此儲存庫一律使用預設值。
automations-page-line-no-remote-elsewhere = 沒有 git 遠端時，此儲存庫一律使用預設值。{ $machine } 上沒有它，因此不會執行任何內容。
automations-page-line-same-issues = { $first } 和 { $second } 接手相同的議題，但 { $second } 在 { $machine } 上執行。兩者在同一部裝置上執行之前，不會啟動任何新工作。
automations-page-line-stopping-shared = { $count ->
        [one] { $from } 完成處理此儲存庫共用的議題後，將在 { $to } 上啟動。
       *[other] { $from } 完成處理此儲存庫共用的議題後，將在 { $to } 上啟動。
    }
automations-page-line-no-fleet = 在此裝置上執行。
automations-page-line-outside = { $machine } 不在你的裝置群組中。無論你為其他裝置選擇什麼，它都會執行你在此開啟的內容。
automations-page-line-none = 未選擇裝置，因此不會執行任何內容。

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = 為此儲存庫選擇的裝置已離開你的裝置群組。請另選一部。
automations-page-line-unreachable = 無法連線到 { $machine }。它可能仍在執行自動化。
automations-page-line-outdated = { $machine } 需要更新 Ensemblr 才能執行。
automations-page-line-stopping = { $count ->
       *[other] 待 { $from } 完成在此的工作後，在 { $to } 上開始。
    }
automations-page-line-asking = { $machine } 會先詢問裝置群組，然後開始。
automations-page-line-not-cloned = 此儲存庫不在 { $machine } 上。在那裡建立工作區即可複製。
automations-page-new-workspace = 新增工作區
automations-page-issues-from = 議題來源
automations-page-edit-in-issues = 在「議題」中編輯
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = 議題自動接手
automations-page-commands = 排程指令
automations-page-marked = 標記為 { $marker } 的議題
automations-page-not-merged = 尚未合併。請提交並合併 { $workspace }，然後開啟。
automations-page-open = 開啟 { $workspace }
automations-page-off = 已關閉。開啟後執行。
automations-page-off-no-machine = 已關閉。請先選擇裝置。
automations-page-off-connecting = 已關閉。正在連線到 { $machine }。
automations-page-off-unreachable = 已關閉。
automations-page-off-outdated = 已關閉。{ $machine } 需要更新。
automations-page-off-not-cloned = 已關閉。此儲存庫不在 { $machine } 上。
automations-page-command-changed = 指令已變更。請檢查後開啟。
automations-page-prompt-changed = 狀態或提示詞已變更。請檢查後開啟。
automations-page-links-changed = 議題連結已變更。請在上方檢查後開啟。
automations-page-repository-changed = 儲存庫已變更。請檢查後開啟。
automations-page-no-machine = 未選擇裝置。
automations-page-connecting = 正在連線到 { $machine }。
automations-page-unreachable = 無法連線到 { $machine }。
automations-page-outdated = { $machine } 需要更新。
automations-page-waiting = 正在等待 { $machines } 停止。
automations-page-held = 等待中：請查看「執行於」。
automations-page-not-cloned = 此儲存庫不在 { $machine } 上。
automations-page-signed-out = { $machine } 未登入 { $tracker }。
automations-page-signed-out-command = { $machine } 未登入 { $tracker }。請在 { $machine } 上執行：
automations-page-connect = 連接 { $tracker }
automations-page-cli-missing = { $machine } 上未安裝 { $cli }。
automations-page-install-cli = 安裝 { $cli }
automations-page-no-source = 沒有可接手的議題：未連結任何內容。
automations-page-link-issues = 連結議題
automations-page-unknown-marker = 沒有名為 { $marker } 的狀態或標籤。
automations-page-failed = { $ago }前失敗。
automations-page-failed-exit = { $ago }前失敗：結束代碼 { $code }。
automations-page-failed-reason = { $ago }前失敗：{ $reason }
automations-page-running = 已執行 { $span }。
automations-page-started = { $ago }前：已開始 { $count } 個
automations-page-none-ready = { $ago }前：沒有就緒的議題
automations-page-checked = { $ago }前：已檢查可封存項目
automations-page-next = { $span }後下次執行
automations-page-edit = 編輯…
automations-page-show-run = 顯示執行
automations-page-runs = 執行紀錄…
automations-page-took = 耗時 { $span }
automations-page-remove-body = 這會將它從 { $workspace } 的 settings.toml 中移除。該分支合併前它仍會執行。
automations-page-remove-body-new = 這會在新工作區中將它從 settings.toml 移除。該分支合併前它仍會執行。
automations-page-form-command-title = 新增排程指令
automations-page-form-command = 指令
automations-page-form-timeout = 逾時停止
automations-page-form-save-in = 儲存到
automations-page-form-new-workspace = 新增工作區
automations-page-form-next = 下一步：提交並合併該分支，然後在這裡開啟。
automations-page-form-next-in = 下一步：提交並合併 { $workspace }，然後在這裡開啟。
automations-page-form-again = 下一步：提交並合併該分支，然後在這裡重新開啟。在此之前保持關閉。
automations-page-form-again-in = 下一步：提交並合併 { $workspace }，然後在這裡重新開啟。在此之前保持關閉。
automations-page-problem-command = 請輸入指令。
automations-page-problem-timeout = 請輸入整數加 s、m 或 h，例如 1h。
automations-page-busy = 正在建立此儲存庫的工作區。請稍後再試。
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = 開啟此視窗後，基底分支上的 { $name } 發生了變化。未儲存任何內容。再次儲存即可用你的版本取代該變更。
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } 中的 { $name } 是另一個版本。未儲存任何內容。請改為儲存到「新增工作區」。
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } 已封存或移除，因此未做任何變更。
automations-page-at-once = 同時處理的議題數
automations-page-at-once-line = 一部裝置同時處理一個儲存庫的議題數。
automations-page-repositories = 儲存庫
automations-page-cant-run = 無法執行：{ $cause }
automations-page-failing = 持續失敗
automations-page-at-work = { $count } 個進行中
automations-page-turned-off = 已關閉
automations-page-idle = 閒置
automations-page-missing = 無法連線到 { $machines }。僅存在於其上的儲存庫未列出。
automations-page-none = 尚無任何儲存庫設定自動化。
automations-page-none-hint = 請在某個儲存庫的「自動化」頁面中新增。
automations-page-runs-title = { $name } 的執行紀錄
automations-page-runs-reading = 正在讀取執行紀錄…
automations-page-runs-kept = 保留最近 50 次執行。
automations-page-runs-log = 顯示記錄檔
automations-page-today = 今天
automations-page-yesterday = 昨天
automations-page-runs-span = { $from } 至 { $to }
automations-page-runs-empty =
    { $count ->
       *[other] { $count } 次執行，沒有就緒的議題
    }
automations-page-runs-started = 已開始 { $count } 個
automations-page-runs-left-out = 已略過 { $count } 個議題
automations-page-runs-ended = { $outcome }：{ $reason }
automations-page-source-file = { $names } · { $tracker } · 來自 `settings.toml`
automations-page-source-own = { $names } · { $tracker } · 你自己的清單
automations-page-stopped = 已停止：請查看「執行於」。
automations-page-cant-run-see = 無法執行：開啟以查看原因
automations-page-signed-out-skipped = { $machine } 未登入 { $tracker }，因此會略過其中的議題。
automations-page-signed-out-skipped-command = { $machine } 未登入 { $tracker }，因此會略過其中的議題。請在 { $machine } 上執行：
automations-page-cli-missing-skipped = { $machine } 上未安裝 { $cli }，因此會略過 { $tracker } 議題。
automations-page-repositories-line = 開啟某個儲存庫，即可變更其自動化的執行位置。
automations-page-open-automations-of = 開啟 { $repository } 的自動化
automations-page-show-all = 全部顯示
automations-page-show-less = 顯示較少
automations-page-started-of = { $ago }前：已開始 { $started } 個，共 { $count } 個
automations-page-runs-started-of = 已開始 { $started } 個，共 { $count } 個
automations-page-shares-issues = 它與在 { $machine } 上執行的 { $repository } 接手相同的議題。
automations-page-form-issues-from = 議題來自：{ $sources }
automations-page-form-no-source = 尚未連結任何議題。
