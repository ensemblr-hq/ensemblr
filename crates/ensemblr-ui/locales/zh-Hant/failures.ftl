## What both apps say when a turn or an agent failed (ADR 0211, 0328).

ui-failure-rate-limit = { $agent } 已達方案的頻率限制。
ui-failure-billing = { $agent } 的供應商帳號無法支付這一輪的費用。
ui-failure-refusal = { $agent } 的模型拒絕回答。
ui-failure-crash-status = { $agent } 已停止，處理程序的結束狀態為 { $status }。
ui-failure-crash-killed = { $agent } 已停止，處理程序遭到強制終止。
ui-failure-disconnected = { $agent } 已失去與供應商的連線。
ui-failure-not-signed-in = { $agent } 尚未登入，或登入已過期。
ui-failure-other = { $agent } 因錯誤而停止。
ui-failure-account-blocked = { $agent } 的供應商已封鎖這個帳號。
ui-failure-provider-unavailable = { $agent } 的供應商無法使用。
ui-failure-invalid-request = { $agent } 的供應商拒絕了要求。
ui-failure-model-unavailable = 這個帳號無法使用 { $agent } 的模型。
ui-failure-context-full = 對話已超出 { $agent } 的上下文視窗容量。
ui-failure-limit-output = { $agent } 已達模型這一輪的輸出上限。
ui-failure-limit-turns = { $agent } 已達輪數上限。
ui-failure-limit-spend = { $agent } 已達這一輪的支出上限。
ui-failure-limit-attempts = { $agent } 已用盡嘗試次數。
ui-failure-cancelled-harness = { $agent } 已取消這一輪。
ui-failure-cancelled-hook = 掛鉤已停止 { $agent }。

ui-failure-agent-next-sign-in = 請登入，再重新交辦這項工作。
ui-failure-agent-next-pi = 請在終端機執行 pi 並輸入 /login，再重新交辦這項工作。
ui-failure-agent-next-plan = 請查看方案和帳務，再重新交辦這項工作。
ui-failure-agent-next-wait = 請稍候片刻，再重新交辦這項工作。
ui-failure-agent-next-model = 請改用其他模型，重新交辦這項工作。
ui-failure-agent-next-again = 可以重新交辦這項工作。

ui-failure-sign-in = 登入
ui-failure-switch-model = 切換模型
ui-failure-open-status-page = 開啟狀態頁面
ui-failure-open-diagnostics = 開啟診斷

ui-failure-details = 詳細資料
# Same as English.
ui-failure-http-status = HTTP { $status }
