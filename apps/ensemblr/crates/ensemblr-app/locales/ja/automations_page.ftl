automations-page-add = 追加
automations-page-add-pickup = 課題の自動着手…
automations-page-add-command = スケジュール実行コマンド…
automations-page-add-pickup-button = 自動着手を追加
automations-page-add-command-button = スケジュール実行コマンドを追加
automations-page-add-own = または自分で追加
automations-page-factory = ファクトリーを設定
automations-page-add-factory = ファクトリーを設定
automations-page-factory-button = 設定
automations-page-factory-body = エージェントが課題を仕分けし、準備ができた課題ごとにプルリクエストを作成します。設定を始めると、メッセージが入力済みのチャットが新しいワークスペースで開きます。送信してブランチをマージしたら、ここで自動着手をオンにしてください。
automations-page-creating = ワークスペースを作成中…
automations-page-runs-on = 実行先
automations-page-use-default = デフォルトを使用（{ $machine }）
automations-page-not-cloned-there = そこにクローンなし
automations-page-change-default = デフォルトを変更…
automations-page-line-follows = デフォルトのマシンを使います。このリポジトリだけ別のマシンを選べます。
automations-page-line-own = このリポジトリだけに選ばれています。デフォルトは { $machine } です。
automations-page-line-own-alone = このリポジトリだけに選ばれています。
automations-page-line-no-remote = git リモートがないため、このリポジトリは常にデフォルトを使います。
automations-page-line-no-remote-elsewhere = git リモートがないため、このリポジトリは常にデフォルトを使います。{ $machine } にはないため、何も実行されません。
automations-page-line-same-issues = { $first } と { $second } は同じ課題を対象にしていますが、{ $second } は { $machine } で実行されています。同じマシンにまとめるまで、新しい作業は開始されません。
automations-page-line-stopping-shared = { $count ->
        [one] { $from } がこのリポジトリと共有する課題の作業を終えると、{ $to } で開始します。
       *[other] { $from } がこのリポジトリと共有する課題の作業を終えると、{ $to } で開始します。
    }
automations-page-line-no-fleet = このマシンで実行します。
automations-page-line-outside = { $machine } はフリートにありません。他の設定に関係なく、ここでオンにしたものを実行します。
automations-page-line-none = マシンが選ばれていないため、何も実行されません。

# Under Runs on: the Machine the user chose for this repository alone was removed from the Fleet.
automations-page-line-removed = このリポジトリに選ばれていたマシンはフリートから外れました。別のマシンを選んでください。
automations-page-line-unreachable = { $machine } に接続できません。オートメーションがまだ実行中の可能性があります。
automations-page-line-outdated = { $machine } で実行するには Ensemblr の更新が必要です。
automations-page-line-stopping = { $count ->
       *[other] { $from } の作業がここで終わり次第、{ $to } で開始します。
    }
automations-page-line-asking = { $machine } はまずフリートに確認してから開始します。
automations-page-line-not-cloned = このリポジトリは { $machine } にありません。そこでワークスペースを作成するとクローンされます。
automations-page-new-workspace = 新規ワークスペース
automations-page-issues-from = 課題の取得元
automations-page-edit-in-issues = 「課題」で編集
# Same as English.
automations-page-source = { $names } · { $tracker }
automations-page-pickups = 課題の自動着手
automations-page-commands = スケジュール実行コマンド
automations-page-marked = { $marker } が付いた課題
automations-page-not-merged = 未マージです。{ $workspace } をコミットしてマージしてから、オンにしてください。
automations-page-open = { $workspace } を開く
automations-page-off = オフです。実行するにはオンにします。
automations-page-off-no-machine = オフです。先にマシンを選んでください。
automations-page-off-connecting = オフです。{ $machine } に接続中です。
automations-page-off-unreachable = オフです。
automations-page-off-outdated = オフです。{ $machine } の更新が必要です。
automations-page-off-not-cloned = オフです。このリポジトリは { $machine } にありません。
automations-page-command-changed = コマンドが変わりました。確認してからオンにしてください。
automations-page-prompt-changed = ステータスかプロンプトが変わりました。確認してからオンにしてください。
automations-page-links-changed = 課題のリンクが変わりました。上で確認してからオンにしてください。
automations-page-repository-changed = リポジトリが変わりました。確認してからオンにしてください。
automations-page-no-machine = マシンが選ばれていません。
automations-page-connecting = { $machine } に接続中です。
automations-page-unreachable = { $machine } に接続できません。
automations-page-outdated = { $machine } の更新が必要です。
automations-page-waiting = { $machines } の停止を待っています。
automations-page-held = 待機中：「実行先」を確認してください。
automations-page-not-cloned = このリポジトリは { $machine } にありません。
automations-page-signed-out = { $machine } は { $tracker } にサインインしていません。
automations-page-signed-out-command = { $machine } は { $tracker } にサインインしていません。{ $machine } で次を実行してください:
automations-page-connect = { $tracker } を接続
automations-page-cli-missing = { $machine } には { $cli } がインストールされていません。
automations-page-install-cli = { $cli } をインストール
automations-page-no-source = 何もリンクされていないため、対象の課題はありません。
automations-page-link-issues = 課題をリンク
automations-page-unknown-marker = { $marker } というステータスやラベルはありません。
automations-page-failed = { $ago }前に失敗しました。
automations-page-failed-exit = { $ago }前に失敗：終了コード { $code }。
automations-page-failed-reason = { $ago }前に失敗：{ $reason }
automations-page-running = { $span }実行中。
automations-page-started = { $ago }前：{ $count }件を開始
automations-page-none-ready = { $ago }前：準備ができた課題なし
automations-page-checked = { $ago }前：アーカイブ対象を確認
automations-page-next = 次は{ $span }後
automations-page-edit = 編集…
automations-page-show-run = 実行を表示
automations-page-runs = 実行履歴…
automations-page-took = 所要時間 { $span }
automations-page-remove-body = { $workspace } の settings.toml から削除します。そのブランチがマージされるまでは実行されます。
automations-page-remove-body-new = 新しいワークスペースで settings.toml から削除します。そのブランチがマージされるまでは実行されます。
automations-page-form-command-title = スケジュール実行コマンドを追加
automations-page-form-command = コマンド
automations-page-form-timeout = 停止までの時間
automations-page-form-save-in = 保存先
automations-page-form-new-workspace = 新規ワークスペース
automations-page-form-next = 次に、そのブランチをコミットしてマージしてから、ここでオンにします。
automations-page-form-next-in = 次に、{ $workspace } をコミットしてマージしてから、ここでオンにします。
automations-page-form-again = 次に、そのブランチをコミットしてマージしてから、ここでもう一度オンにします。それまではオフのままです。
automations-page-form-again-in = 次に、{ $workspace } をコミットしてマージしてから、ここでもう一度オンにします。それまではオフのままです。
automations-page-problem-command = コマンドを入力してください。
automations-page-problem-timeout = 整数と s、m、h のいずれかを入力してください（例：1h）。
automations-page-busy = このリポジトリのワークスペースを作成中です。少し待ってからもう一度お試しください。
# In Edit, when the merged block changed under the dialog.
automations-page-form-base-changed = この画面を開いた後に、ベースブランチの { $name } が変更されました。何も保存されていません。もう一度保存すると、その変更は自分のバージョンに置き換わります。
# In Edit, when the Workspace saved in holds neither the merged block nor the one shown.
automations-page-form-other-block = { $workspace } には別のバージョンの { $name } があります。何も保存されていません。代わりに「新規ワークスペース」に保存してください。
# After Remove or Keep, when its Workspace went meanwhile.
automations-page-target-gone = { $workspace } はアーカイブまたは削除されたため、何も変更されませんでした。
automations-page-at-once = 同時に扱う課題数
automations-page-at-once-line = 1 台のマシンが 1 つのリポジトリで扱う課題の数です。
automations-page-repositories = リポジトリ
automations-page-cant-run = 実行できません：{ $cause }
automations-page-failing = 失敗中
automations-page-at-work = { $count }件が作業中
automations-page-turned-off = オフ
automations-page-idle = 待機中
automations-page-missing = { $machines } に接続できません。そこにしかないリポジトリは表示されません。
automations-page-none = オートメーションのあるリポジトリはまだありません。
automations-page-none-hint = リポジトリの「オートメーション」ページで追加してください。
automations-page-runs-title = { $name } の実行履歴
automations-page-runs-reading = 実行履歴を読み込んでいます…
automations-page-runs-kept = 直近 50 件の実行が保存されます。
automations-page-runs-log = ログを表示
automations-page-today = 今日
automations-page-yesterday = 昨日
automations-page-runs-span = { $from }～{ $to }
automations-page-runs-empty =
    { $count ->
       *[other] { $count }回の実行、準備ができた課題なし
    }
automations-page-runs-started = { $count }件を開始
automations-page-runs-left-out = { $count }件の課題をスキップ
automations-page-runs-ended = { $outcome }：{ $reason }
automations-page-source-file = { $names } · { $tracker } · `settings.toml` から
automations-page-source-own = { $names } · { $tracker } · 独自リスト
automations-page-stopped = 停止中：「実行先」を確認してください。
automations-page-cant-run-see = 実行できません：開いて理由を確認してください
automations-page-signed-out-skipped = { $machine } は { $tracker } にサインインしていないため、その課題はスキップされます。
automations-page-signed-out-skipped-command = { $machine } は { $tracker } にサインインしていないため、その課題はスキップされます。{ $machine } で次を実行してください:
automations-page-cli-missing-skipped = { $machine } に { $cli } がインストールされていないため、{ $tracker } の課題はスキップされます。
automations-page-repositories-line = リポジトリを開くと、オートメーションの実行先を変更できます。
automations-page-open-automations-of = { $repository } のオートメーションを開く
automations-page-show-all = すべて表示
automations-page-show-less = 閉じる
automations-page-started-of = { $ago }前：{ $count }件中{ $started }件を開始
automations-page-runs-started-of = { $count }件中{ $started }件を開始
automations-page-shares-issues = { $machine } で実行されている { $repository } と同じ課題を対象にしています。
automations-page-form-issues-from = 課題の取得元: { $sources }
automations-page-form-no-source = まだ課題がリンクされていません。
