## Every word about the Machines that run a Fleet's automations (ADR 0276, 0316): the Default Machine card of You → Automations, Runs on of Repository → Automations and their dialogs.

# A row's pill: the Machine runs another Ensemblr version.
automation-machines-state-needs-update = 要アップデート

# A row's pill: the app can't reach the Machine.
automation-machines-state-unreachable = 接続できません

# A row's pill: the app is dialing the Machine.
automation-machines-state-connecting = 接続中

# The limit picker's first choice.
automation-machines-limit-as-set = 各自動着手の上限を使う

# A switch's tooltip: the runner can't be reached. $machine is it.
automation-machines-held-unreachable = { $machine } に接続できません。
automation-machines-held-connecting = { $machine } に接続しています。

# A switch's tooltip: the runner lacks the repository. $machine is it.
automation-machines-held-no-repository = このリポジトリは { $machine } にありません。

# A switch's tooltip: the runner runs another version. $machine is it.
automation-machines-held-update = { $machine } はアップデートが必要です。

# In "Copy settings to…".
automation-machines-copy-note = どのオートメーションがオンか、どのマシンで実行するかは変わりません。

# The Fleet's card.
runs-on-title = デフォルトのマシン

# Under it.
runs-on-body = 専用のマシンがないすべてのリポジトリのオートメーションを実行します。電源が切れている間は実行されません。

# Over the repositories with a Machine of their own, under the default.
runs-on-except = 例外

# One of them. $repository is its name, $machine the Machine that runs it.
runs-on-exception = { $repository }（{ $machine }）

# One of them whose own Machine left the Fleet, a button that opens its page. $repository is its name.
runs-on-exception-removed = { $repository }（マシンを選択）

# What a sentence calls the repositories without a git remote.
automation-machines-no-remote-repository = git リモートのないリポジトリ

# While a Machine hasn't stopped work of another repository that takes the same issues. $machine is it.
runs-on-waiting-shared = { $machine } がこのリポジトリと共有する課題の作業を停止するのを待っています。

# The same when it can't be reached.
runs-on-waiting-shared-unreachable = { $machine } がこのリポジトリと共有する課題の作業を停止するのを待っていますが、接続できません。

# The same when it runs another Ensemblr version.
runs-on-waiting-shared-older = { $machine } がこのリポジトリと共有する課題の作業を停止するのを待っていますが、更新が必要です。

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
runs-on-give-up = 待つのをやめる

# An alert about a member on another version. $machine is it.
runs-on-older = { $machine } は別のバージョンの Ensemblr を実行しています。アップデートするまで、そこでオンにしたものは引き続き実行される場合があります。

# Opens the four limits.
runs-on-limits = この選択の制限

# A limit of the one-Machine rule.
runs-on-limit-removed = 削除した、または待つのをやめたマシンは、それを知るまで新しい実行を開始します。開始済みの処理は最後まで実行されます。

# A limit of the one-Machine rule.
runs-on-limit-apart = まだ出会っていないマシンはそれぞれ単独で実行し、出会った時点で実行中のものは最後まで実行します。互いに接続できないマシンで行った 2 つの選択は、出会うまで両方とも実行される可能性があります。

# A limit of the one-Machine rule.
runs-on-limit-again = 移行後、課題が再び準備完了になったり、以前のマシンで Session を再開したりすると、2 回目の開始につながることがあります。

# A limit of the one-Machine rule.
runs-on-limit-backup = 古いバックアップから復元したマシンは、フリートに接続するまで、自分がまだ選択されていると認識することがあります。

# The question's title. $machine is the one given up on.
give-up-title = { $machine } を待つのをやめますか？

# Its body. $selected stops waiting for it.
give-up-body = もう戻らない場合に行ってください。{ $selected } は停止を待たなくなります。
give-up-body-alone = もう戻らない場合に行ってください。フリートは停止を待たなくなります。

# After it, a paragraph of its own: what a Machine that is still on does. $machine is it.
give-up-still-on = { $machine } がどこかでまだ動いている場合、フリートに再び接続するまで、そこでオートメーションが開始される可能性があります。開始済みの処理は最後まで実行されます。

# Its button.
give-up-ok = 待つのをやめる

# Members that can't be reached now. $machines are their names.
give-up-unreachable = { $machines } には今接続できないため、後で伝わります。それまでは、そちらで別のマシンを選択しないでください。

# Added to the removal of the selected Machine.
give-up-remove-selected = 別のマシンを選択するまで、オートメーションは停止します。

# Added to the removal of a Machine that repositories chose for themselves. $repositories are their names.
give-up-remove-repositories = 別のマシンを選択するまで、{ $repositories } のオートメーションは停止します。

# The choosing dialog's title. $machine is the one chosen.
choose-machine-title = オートメーションを { $machine } で実行しますか？

# Its first sentence on a move. $machine runs them now.
choose-machine-move = { $count ->
        [one] { $machine } は { $repositories } で開始済みの作業を最後まで行います。ほかのリポジトリはそのままです。
       *[other] { $machine } は { $repositories } で開始済みの作業を最後まで行います。ほかのリポジトリはそのままです。
    }

# The title for repositories with a choice of their own. $repository is their names.
choose-machine-title-repository = { $repository } を { $machine } で実行しますか？

# The title when they go by the default again. $machine runs the default.
choose-machine-title-follow = { $repository } をデフォルトの { $machine } で実行しますか？

# The first sentence when the repository keeps its Machine and stops following the default.
choose-machine-stays = デフォルトが変わっても、{ $repository } は { $machine } のままです。

# The first sentence when a repository follows the default on the Machine it has.
choose-machine-follows = 以降、{ $repository } はデフォルトに従います。

# The first sentence for a repository that no Machine ran yet.
choose-machine-first-repository = 以降、フリートの他のマシンは { $repository } を実行しません。

# Under the default's choice: a repository that keeps its own Machine.
choose-machine-stays-own = { $repository } は専用のマシン { $machine } のままです。

# The same for a repository whose own Machine left the Fleet.
choose-machine-stays-removed = 別のマシンを選択するまで、{ $repository } は停止したままです。

# The chosen Machine has no clone of the repository.
choose-machine-not-cloned = { $count ->
        [one] { $repository } は { $machine } にないため、そこでワークスペースを作成するまでオートメーションは実行されません。
       *[other] { $repository } は { $machine } にないため、そこでワークスペースを作成するまでオートメーションは実行されません。
    }

# The chosen Machine has the repository, which declares nothing.
choose-machine-empty-repository = { $repository } は { $machine } ではまだオートメーションを宣言していません。

# Why the choice is refused. $first and $second are repositories. $source is the kind of what they share and $name its name.
choose-machine-shared = { $source ->
        [linear-team] { $first } と { $second } は同じ Linear チーム { $name } の課題を対象にしています。同じマシンで実行する必要があります。
        [linear-project] { $first } と { $second } は同じ Linear プロジェクト { $name } の課題を対象にしています。同じマシンで実行する必要があります。
        [kaneo] { $first } と { $second } は同じ Kaneo プロジェクト { $name } の課題を対象にしています。同じマシンで実行する必要があります。
       *[forge] { $first } と { $second } はどちらも { $name } の課題を対象にしています。同じマシンで実行する必要があります。
    }

# The other ways out. Issues is the Repository page of that name.
choose-machine-shared-fix = { $second } にも { $machine } を選択するか、「課題」でリンクを変更してください。

# The button that moves the repositories that share issues together. $count is how many they are.
choose-machine-run-together = { $count ->
        [2] 両方を { $machine } で実行
       *[other] すべて { $machine } で実行
    }

# The button that opens a repository's Issues page.
choose-machine-issues-of = { $repository } の課題

# Its first sentence on a first choice.
choose-machine-first = 以降、フリートの他のマシンはオートメーションを実行しません。

# Over the list of automations.
choose-machine-turn-on = そこでオンにするもの

# A pickup's ready marker. $marker is a status or label.
choose-machine-marked = { $marker } の付いた課題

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
# When the default or a repository's Machine changed under the dialog.
choose-machine-stale = この画面を開いた後にオートメーションの実行場所が変更されたため、これ以上は何も変更していません。閉じてから、もう一度選択してください。
# After a refusal, when some switches were turned before it. $names are automations.
choose-machine-switched = { $machine } の次のスイッチはすでに変更されています: { $names }
choose-machine-move-default = { $count ->
        [one] { $machine } は開始済みの作業を最後まで行います。
       *[other] { $machine } は開始済みの作業を最後まで行います。
    }
choose-machine-moves = { $count ->
        [one] 移動するリポジトリ: { $repositories }。
       *[other] 移動するリポジトリ: { $repositories }。
    }
