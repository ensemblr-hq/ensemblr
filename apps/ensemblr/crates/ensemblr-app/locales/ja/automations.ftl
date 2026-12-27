## Every word of a Project's automations (ADR 0250): the section's rows, their refusals and the lines that name an automation elsewhere.

# The Automations section's title.
automations-title = オートメーション

# What the section is for, under its title.
automations-intro = このプロジェクトの .ensemblr/settings.toml が宣言するコマンドです。オンにすると、それぞれが設定した間隔で実行されます。

# The Project declares no automation.
automations-empty = このプロジェクトにはオートメーションの宣言がありません。

# The automations are on their way.
automations-loading = オートメーションを読み込み中…

# An automation that has no run to show yet.
automations-never-ran = まだ実行されていません

# An automation's command changed while the section was open. $name is the automation.
automations-notice-changed = 表示中に { $name } が変更されました。現在実行する内容を表示しています。オンにする前に確認してください。

# The Project's automation checkout couldn't be updated. $reason is the daemon's reason.
automations-fetch-error = プロジェクトのオートメーション用チェックアウトを更新できませんでした: { $reason }

# How often an automation fires. $every is a span such as 15m.
automations-every = { $every } ごと

# How long a run may take before it is stopped. $timeout is a span such as 1h.
automations-timeout = { $timeout } 後に停止

# State chip: the automation is off.
automations-state-off = オフ

# State chip: the automation is on.
automations-state-on = オン

# State chip: the declared command is not the one that was turned on.
automations-state-changed = 変更あり

# State chip: the latest run failed.
automations-state-failing = 失敗中

# Why a changed automation does not run.
automations-changed-reason = オンにしたあとでコマンドが変更されました。実行するには、もう一度オンにしてください。

# When the next run is due. $span is the time from now, such as 12m.
automations-next-due = 次の実行は { $span } 後

# A run's outcome: waiting in the Compute queue.
automations-outcome-queued = 待機中

# A run's outcome: running now.
automations-outcome-running = 実行中

# A run's outcome: it succeeded.
automations-outcome-succeeded = 成功

# A run's outcome: it failed.
automations-outcome-failed = 失敗

# A run's outcome: it ran out of time.
automations-outcome-timed-out = タイムアウト

# A run's outcome: it was cancelled.
automations-outcome-cancelled = キャンセル

# A run's outcome: the checkout couldn't be fetched, so nothing ran.
automations-outcome-fetch-failed = 取得に失敗

# The latest run. $outcome is its outcome, $span how long ago, such as 3h.
automations-last-run = { $outcome } · { $span } 前

# The latest run, with the code its command exited with. $outcome, $span, $code.
automations-last-run-exit = { $outcome } · { $span } 前 · 終了コード { $code }

# The switch's label and tooltip. $name is the automation.
automations-switch = { $name } を設定した間隔で実行

# Opens the latest run's log.
automations-show-log = ログを表示

# Runs an automation now.
automations-run-now = 今すぐ実行

# Run now's tooltip while it can run.
automations-run-now-go = 今すぐ実行する

# Run now's tooltip while the automation is off.
automations-run-now-off = 先にオンにしてください。

# Run now's tooltip while the command changed.
automations-run-now-changed = 実行する内容が変更されました。先にもう一度オンにしてください。

# Run now's tooltip while a run holds the Project.
automations-run-now-busy = このプロジェクトでは実行中のものがあります。終わるまでお待ちください。

# The log panel's title. $name is the automation.
automations-log-title = { $name } の最新の実行

# The log is on its way.
automations-log-loading = ログを読み込み中…

# The run wrote nothing.
automations-log-empty = この実行は何も書き出しませんでした。

# Only the end of the log is shown.
automations-log-truncated = ログは途中までです。末尾のみ表示しています。

# Closes the log panel.
automations-log-close = 閉じる

# What a Session an automation's run started says of its start. $name is the automation.
automations-started-by = オートメーション { $name } が開始しました

# What a compute-queue job of an automation is for, in place of a Workspace's name.
automations-job-place = オートメーション { $project }/{ $automation }

# The title of a compute-queue job of an automation, in place of the label a Workspace job carries.
automations-job-title = オートメーション { $automation }

# The daemon refused: no such automation. $name.
automations-failure-unknown = オートメーション { $name } は宣言されていません。

# The daemon refused: the automation checkout isn't ready. $reason.
automations-failure-no-checkout = プロジェクトのオートメーション用チェックアウトの準備ができていません: { $reason }

# The daemon refused: the command changed since it was shown. $name.
automations-failure-command-changed = { $name } は、表示されたあとで変更されました。
automations-failure-repository-unknown = 読み込むリポジトリを特定できないため、{ $name } はオンになりませんでした。{ $reason }

# The daemon refused: the automation is off. $name.
automations-failure-off = { $name } はオフです。先にオンにしてください。

# The daemon refused: the command changed since it was turned on. $name.
automations-failure-changed = { $name } の実行内容は、オンにしたあとで変更されました。もう一度オンにしてください。

# The daemon refused: a run holds the Project. $running is the automation that runs.
automations-failure-busy = { $running } の実行がこのプロジェクトを使用中です。終わるまでお待ちください。

# The daemon refused: no such run.
automations-failure-unknown-run = その実行はもう存在しません。

# The daemon refused: its store of automations failed.
automations-failure-store-failed = Ensemblr はオートメーションの状態を読み書きできませんでした。

# Run now's tooltip and refusal: another Machine runs automations. $machine is it.
automations-held-elsewhere = { $machine } でのみ実行されます。

# The same, and a switch's tooltip: no Machine is chosen.
automations-held-none = 先にオートメーションを実行するマシンを選択してください。

# Run now's tooltip and refusal: the selected Machine waits. $stopping are the names.
automations-held-waiting = { $stopping } の停止を待っています。

# Run now's tooltip and refusal: the Machine hasn't asked its Fleet yet.
automations-held-asking = まずフリートに確認します。少し待ってからもう一度お試しください。

# Run now's tooltip and refusal: the Machine is leaving its Fleet.
automations-held-leaving = このマシンはフリートから離脱中です。

# Run now's tooltip and refusal, the selected Machine's row and the Fleet's card: members don't admit it. $machine is the selected one, $machines the members.
automations-held-turned-away = { $machines } が { $machine } の接続を受け付けないため、{ $machine } ではオートメーションは開始されません。{ $machine } がフリートから削除されていないか、{ $machines } で確認してください。もう戻らないマシンはフリートから削除できます。

# The daemon refused: the selection changed while the question was open.
automations-failure-selection-changed = その間に選択が変わったため、何もしませんでした。

# The daemon refused: the key names no member.
automations-failure-not-a-member = そのマシンはもうフリートにありません。
