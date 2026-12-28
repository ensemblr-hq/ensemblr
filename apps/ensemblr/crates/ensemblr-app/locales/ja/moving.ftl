## Words for moving a Workspace to another Environment (phase 19, part C4): the dialog, the progress on a row or card, History's moved-away row, the banner of a Move that waits, and what each refusal says.

# The menu's and palette's label.
moving-move-to = 移動先…
# The dialog's title.
moving-title = { $workspace } を移動
# What a Move does, under the title.
moving-body = ファイル、未プッシュのコミット、セッションも一緒に移ります。移動が完了すると、ここのコピーはアーカイブされます。
# Above the list of Environments.
moving-move-target = 移動先
# A greyed row's second line.
moving-unreachable = 現在接続できません
# While the check runs.
moving-checking = 移動できるものを { $machine } とこのコンピューターに問い合わせています…
# The check itself failed.
moving-check-failed = このワークスペースをチェックできませんでした。
# What stays behind.
moving-stays = 開いているターミナルは閉じます。git が無視するファイルは移動されず、このコンピュータから削除されます。ただし .context は移動し、「コピーするファイル」の対象はここのアーカイブに残ります。
# The confirm button.
moving-confirm = { $machine } に移動
# The confirm button before a target is checked.
moving-confirm-plain = 移動
# Over a list of what is running.
moving-busy-title = 先に次の処理が終わるまでお待ちください：
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-turn = { $session } でターンを実行中です。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-queued = { $count ->
       *[other] { $session } で { $count }件のメッセージが待機中です。
    }
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-run-script = { $name } スクリプトを実行中です。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it. Case: setup.
moving-busy-setup = セットアップスクリプトを実行中です。
# One thing that refuses the Move, in a line. `session` is the Session's name, when the app knows it.
moving-busy-job = { $label } が計算キューで待機中です。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-signed-in = { $name } は { $machine } にサインインしていないため、そのセッションはまだ移動先で続行できません。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-not-installed = { $name } は { $machine } にインストールされていないため、そのセッションはまだ移動先で続行できません。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-no-models = { $name } には { $machine } で使えるモデルがないため、そのセッションはまだ移動先で続行できません。
# A Harness a Session uses that `machine` can't run yet.
moving-harness-problem-unsupported = { $name } は { $machine } では動作しないため、そのセッションはまだ移動先で続行できません。
# How much moves.
moving-size = 約 { $size } を移動します。
# The Move is over what one carries, and what is largest.
moving-too-large-part = { $name }（{ $size }）
# The Move is over what one carries, and what is largest.
moving-too-large = このワークスペースは { $size } あり、1 回の移動の上限 { $limit } を超えています。
# The Move is over what one carries, and what is largest.
moving-too-large-parts = このワークスペースは { $size } あり、1 回の移動の上限 { $limit } を超えています。大きいもの：{ $parts }。整理してからもう一度お試しください。
# The Project has no remote.
moving-no-remote = このプロジェクトにはリモートがないため、{ $machine } にクローンできません。
# A Move's step, on a row or card, after "Moving to {machine}".
moving-checking-step = チェック中
# Cloning the Project there.
moving-cloning-step = プロジェクトをクローン中
# Writing the package.
moving-packing-step = パッケージ化中
# Unpacking on the target.
moving-unpacking-step = 展開中
# The commit point.
moving-finishing-step = ここでアーカイブ中
# The last step.
moving-committing-step = 切り替え中
# Sending, with a percentage.
moving-sending-step = 送信中 { $percent }%
# A row's and card's progress line.
moving-moving-to = { $machine } へ移動中 · { $step }
# A sidebar row's shorter line: the step is in its tooltip.
moving-moving-short = { $machine } へ移動中…
# The Cancel icon's tooltip.
moving-cancel-tip = 移動をキャンセル
# History's line on the copy a Move left.
moving-moved-to = { $machine } に移動しました
# What Restore asks of a moved-away copy.
moving-restore-ask = { $workspace } は現在 { $machine } にあります。このコピーも復元しますか？
# The question's confirm button.
moving-restore-anyway = このコピーを復元
# A Move that archived here and waits for the target.
moving-waiting = { $machine } が移動を終えるのを待っています
# The banner's button.
moving-retry = 再試行
# History's short line for a Move that waits on its target; the machine is in its tip.
moving-waiting-short = 移動待機中
# A finished arrival's toast.
moving-finished = { $workspace } の { $machine } への移動が完了しました
# A Move that came through.
moving-moved = { $workspace } を { $machine } に移動しました
# A Move the user cancelled.
moving-cancelled = { $workspace } の移動を中止しました。元のままここに残っています。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-moving = { $workspace } はすでに移動中です。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-not-live = { $workspace } は有効ではないため、移動できません。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-same-environment = { $workspace } はすでに { $machine } にあります。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-disk-full = この移動には { $machine } に { $needed } の空きが必要ですが、{ $free } しかありません。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-already-here = { $workspace } はすでに { $machine } で有効です。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-diverged = { $machine } の { $branch } には、このワークスペースにないコミットがあります。何も移動していません。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-branch-checked-out = { $branch } は { $machine } の { $display } でチェックアウトされています。何も移動していません。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-base-missing = { $machine } は、このワークスペースの土台となるコミットをフェッチできませんでした。何も移動していません。{ $machine } がプロジェクトのリモートに接続でき、コミットがまだリモートにあることを確認してから、もう一度お試しください。
# What a refusal says, for the dialog's alert and the failure toast. Case: expired.
moving-refused-expired = 移動に時間がかかりすぎたため、中止しました。何も移動していません。
# What a refusal says, for the dialog's alert and the failure toast. Case: hash-mismatch.
moving-refused-hash-mismatch = 転送中にファイルが変わりました。何も移動していません。もう一度お試しください。
# What a refusal says, for the dialog's alert and the failure toast. Case: out-of-order-unknown-committed.
moving-refused-out-of-order-unknown-committed = 2 台のコンピューターで移動の認識が食い違いました。何も移動していません。もう一度お試しください。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-names-collide = { $machine } では { $first } と { $second } を区別できません。何も移動していません。どちらかの名前を変更してから、もう一度お試しください。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-has-child-worktrees = { $workspace } には子ワークツリーがあります。マージバックするか破棄してから移動してください。
# What a refusal says, for the dialog's alert and the failure toast.
moving-refused-failed = 移動に失敗しました：{ $reason }。何も移動していません。

# What a busy Workspace names when the Session has no name: used in the lines that say where a turn runs or messages wait.
moving-busy-a-session = セッション

# What a Move's check says for a destination whose name isn't known yet, inside a sentence.
moving-the-target = 移動先
