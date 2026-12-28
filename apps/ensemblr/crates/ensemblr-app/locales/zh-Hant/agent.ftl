## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = 計畫模式
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
agent-label-toggle-afk-mode = 離開模式
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = 核准計畫
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = 修訂計畫
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = 交接計畫…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = 開啟計畫
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = 還原檢查點…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = 附加資料夾…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = 連結目錄…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = 顯示運算佇列
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = 代理程式執行工具未連線至 Ensemblr 的計畫工具，因此無法使用計畫模式。請重新連線後再試。
agent-failure-plan-review-pending = 有一份計畫等待你審查。請先核准、修訂或交接。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = 這個聊天未啟用計畫模式。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = 沒有等待審查的計畫。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = 計畫太長，最多可有 { $limit } 個字元。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = 無法儲存計畫，已保留上一版。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = 找不到該檢查點。它可能已被清除，或從未建立。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = 這個工作區有 { $running } 個代理程式正在執行。請等待執行完成，或將其停止。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = 無法讀取或還原檢查點。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = 無法連結 { $path }，因為它並非完整路徑。
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = 無法連結 { $path }，因為該路徑不存在。
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = 無法連結 { $path }，因為它並非資料夾。
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = 無法連結 { $path }，因為它涵蓋整個磁碟。
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = 無法連結 { $path }，因為它已在這個工作區內，代理程式可直接讀取。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = 每個聊天最多可連結 { $limit } 個目錄。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = 該作業已離開佇列。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = 無法在這個工作階段設定 { $server }。
