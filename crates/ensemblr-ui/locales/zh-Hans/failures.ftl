## What both apps say when a turn or an agent failed (ADR 0211, 0327).

ui-failure-rate-limit = { $agent } 已达到套餐的速率上限。
ui-failure-billing = { $agent } 的服务提供方账户无法支付本轮费用。
ui-failure-refusal = { $agent } 的模型拒绝回答。
ui-failure-crash-status = { $agent } 已停止，进程退出状态为 { $status }。
ui-failure-crash-killed = { $agent } 已停止，进程被终止。
ui-failure-disconnected = { $agent } 与服务提供方失去连接。
ui-failure-not-signed-in = { $agent } 尚未登录，或登录已过期。
ui-failure-other = { $agent } 因错误而停止。
ui-failure-account-blocked = { $agent } 的服务提供方已封锁此账户。
ui-failure-provider-unavailable = { $agent } 的服务提供方不可用。
ui-failure-invalid-request = { $agent } 的服务提供方拒绝了请求。
ui-failure-model-unavailable = 此账户无法使用 { $agent } 的模型。
ui-failure-context-full = 会话长度已超出 { $agent } 的上下文窗口。
ui-failure-limit-output = { $agent } 已达到模型本轮的输出上限。
ui-failure-limit-turns = { $agent } 已达到轮次上限。
ui-failure-limit-spend = { $agent } 已达到本轮的支出上限。
ui-failure-limit-attempts = { $agent } 已用完重试次数。
ui-failure-cancelled-harness = { $agent } 取消了本轮。
ui-failure-cancelled-hook = 钩子停止了 { $agent }。

ui-failure-agent-next-sign-in = 请登录，再重新交代这项工作。
ui-failure-agent-next-pi = 在终端中运行 pi，输入 /login，再重新交代这项工作。
ui-failure-agent-next-plan = 请检查套餐和计费情况，再重新交代这项工作。
ui-failure-agent-next-wait = 请稍等片刻，再重新交代这项工作。
ui-failure-agent-next-model = 请换用其他模型，重新交代这项工作。
ui-failure-agent-next-again = 可以重新交代这项工作。

ui-failure-sign-in = 登录
ui-failure-switch-model = 切换模型
ui-failure-open-status-page = 打开状态页面
ui-failure-open-diagnostics = 打开诊断

ui-failure-details = 详情
# Same as English.
ui-failure-http-status = HTTP { $status }
