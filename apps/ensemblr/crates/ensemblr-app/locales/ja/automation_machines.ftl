## Every word about the one Machine that runs a Fleet's automations (ADR 0276): Repository → Scripts, Settings → Environments, the dialogs and the notices.

# The section of Repository → Scripts.
automation-machines-title = オートメーションの実行場所

# Opens the Fleet section of Settings.
automation-machines-change = 変更

# Opens the Fleet section while no Machine is chosen.
automation-machines-choose = マシンを選択

# Over the rows. $machine is the selected Machine.
automation-machines-line-runs = すべてのリポジトリのオートメーションは { $machine } で実行されます。

# Over the rows while the selected Machine waits. $machine is that one, $stopping the names it waits for, $count how many.
automation-machines-line-moving = { $count ->
    [one] { $stopping } が停止すると、オートメーションは { $machine } に移ります。そこで開始した作業は最後まで実行されます。
   *[other] { $stopping } が停止すると、オートメーションは { $machine } に移ります。そこで開始した作業は最後まで実行されます。
}

# Over the rows while nothing is chosen.
automation-machines-line-none = マシンが選択されていないため、オートメーションは実行されません。

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 要アップデート

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 接続できません

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 接続中

# A row's pill: the selected Machine lacks the repository.
automation-machines-state-no-repository = リポジトリなし

# A row's pill: the Machine finishes its work before another takes over.
automation-machines-state-stopping = 停止中

# A row's pill: the selected Machine waits for another to stop.
automation-machines-state-waiting = 待機中

# A row's pill: the selected Machine hasn't asked its Fleet yet.
automation-machines-state-checking = 確認中

# Under a row of another version.
automation-machines-note-older = アップデートするまで、そこでオンにしたものは引き続き実行される場合があります。

# Under the selected Machine's row while it can't be reached.
automation-machines-note-nothing-runs = このマシンが戻るまで何も実行されません。

# Under an unreachable Machine that hasn't stopped. $machine is the selected one.
automation-machines-note-waits = { $machine } がこのマシンを待っています。

# Under the selected Machine's row when it lacks the repository.
automation-machines-note-no-repository = このリポジトリはこのマシンにありません。そこで Workspace を作成するとクローンされます。

# Under a row that is stopping. $machine takes over.
automation-machines-note-stopping = 新しい作業は開始しません。作業が終わると { $machine } が引き継ぎます。

# Under the selected Machine's row while it waits. $stopping are the names.
automation-machines-note-waiting = { $stopping } の停止を待っています。

# Under the selected Machine's row just after it started or woke.
automation-machines-note-checking = まずフリートに確認してから開始します。

# Under a Machine reached over SSH only.
automation-machines-outside = フリートの外：どのマシンを選んでも、そこでオンにしたものが実行されます。

# Over the pane of a Machine outside the Fleet. $machine is it, $selected the selected Machine.
automation-machines-outside-selected = { $machine } はフリートに入っていないため、{ $selected } と同じオートメーションを実行する可能性があります。

# The same while nothing is selected. $machine is it.
automation-machines-outside-alone = { $machine } はフリートに入っていないため、ここでオンにしたものを単独で実行します。

# A Machine lacks a tracker account. $tracker is Linear or Kaneo.
automation-machines-lacks-tracker = そこでは { $tracker } にサインインしていません。「設定」の「連携」で接続してください。

# A Machine lacks a forge sign-in. $forge is GitHub or GitLab; the command follows.
automation-machines-lacks-forge = issue を引き受けるには { $forge } へのサインインが必要です。

# The label of a Machine's limit picker.
automation-machines-limit-label = 同時実行

# The limit picker's first choice.
automation-machines-limit-as-set = 設定どおり

# What the first choice means.
automation-machines-limit-as-set-detail = 各リポジトリの指定に従う

# Under the rows.
automation-machines-limit-hint = 同時実行：1 台のマシンが 1 つのリポジトリで同時に取り組む issue の数です。そのマシンのすべてのリポジトリに適用され、ファイルは変更されません。

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } に接続できません。
automation-machines-held-connecting = { $machine } に接続しています。

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = このリポジトリは { $machine } にありません。

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } はアップデートが必要です。

# The notice shown once after the upgrade.
automation-machines-notice = オートメーションが停止しました。フリートでは 1 台のマシンで実行するようになりました。

# The notice's button.
automation-machines-notice-button = マシンを選択

# In "Copy settings to…".
automation-machines-copy-note = どのオートメーションがオンか、どのマシンで実行するかは変わりません。

# The Fleet's card.
runs-on-title = オートメーションを実行するマシン

# Under it.
runs-on-body = このマシンだけが、すべてのリポジトリのオートメーションを実行し、issue を引き受けます。電源が切れている間は何も実行されません。

# The picker while nothing is chosen.
runs-on-choose = マシンを選択

# An alert while automations were on and nothing is chosen.
runs-on-stopped = オートメーションが停止しました。実行するマシンを選択してください。

# An alert while a reachable Machine hasn't stopped. $machine is it.
runs-on-waiting = { $machine } の停止を待っています。そこで開始した作業は最後まで実行されます。

# The same when it can't be reached.
runs-on-waiting-unreachable = { $machine } の停止を待っていますが、接続できません。
runs-on-waiting-older = { $machine } の停止を待っていますが、アップデートが必要です。

# Stops waiting for an unreachable Machine.
runs-on-give-up = もう戻らない

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } は別のバージョンの Ensemblr を実行しており、そこでオンにしたものは引き続き実行される場合があります。このルールはアップデート後に適用されます。

# Opens the four limits.
runs-on-limits = この選択の制限

# A limit of the one-Machine rule.
runs-on-limit-removed = 削除した、または待つのをやめたマシンは、それを知るまで新しい実行を開始します。開始済みの処理は最後まで実行されます。

# A limit of the one-Machine rule.
runs-on-limit-apart = まだ出会っていないマシンはそれぞれ単独で実行し、出会った時点で実行中のものは最後まで実行します。互いに接続できないマシンで行った 2 つの選択は、出会うまで両方とも実行される可能性があります。

# A limit of the one-Machine rule.
runs-on-limit-again = 移行後、issue が再び準備完了になったり、以前のマシンで Session を再開したりすると、2 回目の開始につながることがあります。

# A limit of the one-Machine rule.
runs-on-limit-backup = 古いバックアップから復元したマシンは、フリートに接続するまで、自分がまだ選択されていると認識することがあります。

# The question's title. $machine is the one given up on.
give-up-title = { $machine } はもう戻りませんか？

# Its body. $selected stops waiting for $machine.
give-up-body = { $selected } は待つのをやめます。{ $machine } がどこかでまだ動いている場合、フリートに再び接続するまで、そちらでもオートメーションが開始される可能性があります。開始済みの処理は最後まで実行されます。
give-up-body-alone = フリートは待つのをやめます。{ $machine } がどこかでまだ動いている場合、フリートに再び接続するまで、そちらでもオートメーションが開始される可能性があります。開始済みの処理は最後まで実行されます。

# Its button.
give-up-ok = 待つのをやめる

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } には今接続できないため、後で伝わります。それまでは、そちらで別のマシンを選択しないでください。

# Added to the removal of the selected Machine. $machine is it.
give-up-remove-selected = オートメーションはこのマシンで実行されているため、別のマシンを選択するまで停止します。{ $machine } がどこかでまだ動いている場合、フリートに再び接続するまで開始される可能性があります。開始済みの処理は最後まで実行されます。

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = オートメーションを { $machine } で実行しますか？

# Its first sentence on a move. $machine runs them now.
choose-machine-move = まず { $machine } が停止します。そこで開始した作業は最後まで実行されます。

# Its first sentence on a first choice.
choose-machine-first = 以降、フリートの他のマシンはオートメーションを実行しません。

# Over the list of automations.
choose-machine-turn-on = そこでオンにするもの

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = { $marker } の付いた issue

# Repositories the chosen Machine doesn't have. $machine is it, $repositories their names.
choose-machine-missing = { $machine } にないもの：{ $repositories }

# The button. $machine is the one chosen.
choose-machine-ok = { $machine } で実行

# The button while it works.
choose-machine-working = オンにしています…

# While the automations are read. $machine is the one chosen.
choose-machine-reading = { $machine } で実行できるものを読み込んでいます…

# The Machine declares none. $machine is it.
choose-machine-empty = { $machine } には、オートメーションを宣言しているリポジトリがまだありません。

# The automations couldn't be read. $machine is it.
choose-machine-failed = { $machine } のオートメーションを読み込めませんでした。
choose-machine-selected-unread = { $machine } で今実行されているものを読み込めませんでした。

# An automation changed while the dialog was open. $name is the automation.
choose-machine-changed = 表示中に { $name } が変更されました。もう一度確認してください。
