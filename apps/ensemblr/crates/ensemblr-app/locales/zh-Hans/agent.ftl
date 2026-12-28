## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = 计划模式
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
agent-label-toggle-afk-mode = 离开模式
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = 批准计划
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = 完善计划
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = 移交计划…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = 打开计划
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = 恢复检查点…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = 附加文件夹…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = 关联目录…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = 显示计算队列
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Harness 未连接到 Ensemblr 的计划工具，因此无法使用计划模式。请重新连接后重试。
agent-failure-plan-review-pending = 有一个计划等你审查。请先批准、完善或移交该计划。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = 此聊天未开启计划模式。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = 没有待审查的计划。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = 计划过长，最多允许 { $limit } 个字符。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = 无法保存计划。已保留上一个版本。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = 检查点不存在，可能已清理或从未创建。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = 此工作区有 { $running } 个智能体正在工作。请等待它们完成，或将其停止。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = 无法读取或恢复检查点。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = 无法关联 { $path }：这不是绝对路径。
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = 无法关联 { $path }：路径不存在。
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = 无法关联 { $path }：这不是文件夹。
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = 无法关联 { $path }：该路径指向整个磁盘。
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = 无法关联 { $path }：它位于此工作区内，智能体已经可以读取。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = 每个聊天最多可关联 { $limit } 个目录。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = 该作业已离开队列。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = 无法在此会话中设置 { $server }。
