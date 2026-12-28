## Phase 11's words (ADR 0115): the commands' labels and what each `agent` failure code says, the lead's; Builder A's words for the toggles, the review bar, the Plan card and the queue's panel are in `modes`, Builder C's for chips, the linked row, the checkpoint picker and the restore dialog in `files`.

# What a phase 11 command is called in every menu. Case: toggle-plan-mode.
agent-label-toggle-plan-mode = プランモード
# What a phase 11 command is called in every menu. Case: toggle-afk-mode.
agent-label-toggle-afk-mode = 離席モード
# What a phase 11 command is called in every menu. Case: approve-plan.
agent-label-approve-plan = プランを承認
# What a phase 11 command is called in every menu. Case: refine-plan.
agent-label-refine-plan = プランを修正
# What a phase 11 command is called in every menu. Case: hand-off-plan.
agent-label-hand-off-plan = プランを引き継ぐ…
# What a phase 11 command is called in every menu. Case: open-plan.
agent-label-open-plan = プランを開く
# What a phase 11 command is called in every menu. Case: restore-checkpoint.
agent-label-restore-checkpoint = チェックポイントを復元…
# What a phase 11 command is called in every menu. Case: attach-folder.
agent-label-attach-folder = フォルダを添付…
# What a phase 11 command is called in every menu. Case: link-directory.
agent-label-link-directory = ディレクトリをリンク…
# What a phase 11 command is called in every menu. Case: show-compute-queue.
agent-label-show-compute-queue = 計算キューを表示
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-review-pending.
agent-failure-plan-tool-disconnected = Harness が Ensemblr の計画ツールに接続されていないため、プランモードは利用できません。再接続してからもう一度お試しください。
agent-failure-plan-review-pending = プランがレビュー待ちです。先に承認、修正、または引き継ぎを行ってください。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: not-planning.
agent-failure-not-planning = このチャットはプランモードではありません。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: no-pending-plan.
agent-failure-no-pending-plan = レビュー待ちのプランはありません。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-plan-too-long = プランが長すぎます。最大 { $limit }文字です。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: plan-write-failed.
agent-failure-plan-write-failed = プランを保存できませんでした。直前の版は残っています。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-not-found.
agent-failure-checkpoint-not-found = そのチェックポイントはありません。整理されたか、作成されていませんでした。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-turns-running = { $running ->
   *[other] このワークスペースで作業中のエージェントが { $running }個あります。完了を待つか、停止してください。
}
# What a phase 11 request's failure says, in a toast: one arm per code. Case: checkpoint-failed.
agent-failure-checkpoint-failed = チェックポイントを読み込めないか、復元できませんでした。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-linked-directory-not-absolute = { $path } はリンクできません。フルパスではありません。
# A directory the user tried to link: nothing exists at the path.
agent-failure-linked-directory-missing = { $path } はリンクできません。そこには何もありません。
# A directory the user tried to link: the path is a file.
agent-failure-linked-directory-not-directory = { $path } はリンクできません。フォルダではありません。
# A directory the user tried to link: the path is the filesystem root.
agent-failure-linked-directory-root = { $path } はリンクできません。ディスク全体です。
# A directory the user tried to link: it is inside the Workspace the agent already reads.
agent-failure-linked-directory-inside-workspace = { $path } はリンクできません。このワークスペース内にあり、エージェントはすでに読み取れます。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-too-many-linked-directories = 1 つのチャットにリンクできるディレクトリは最大 { $limit }個です。
# What a phase 11 request's failure says, in a toast: one arm per code. Case: unknown-job.
agent-failure-unknown-job = そのジョブはすでにキューから外れています。
# What a phase 11 request's failure says, in a toast: one arm per code.
agent-failure-connector-locked = このセッションでは { $server } を設定できません。
