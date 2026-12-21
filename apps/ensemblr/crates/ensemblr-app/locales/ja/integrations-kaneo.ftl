# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = 接続している Kaneo アカウントはありません
integrations-kaneo-description = 各アカウントで所属するすべての Kaneo 組織と Kaneo プロジェクトにアクセスできます。
integrations-kaneo-connect = Kaneo に接続
integrations-kaneo-connect-key = API キーで接続
integrations-kaneo-browser = ブラウザでサインイン
integrations-kaneo-address = Kaneo のアドレス
integrations-kaneo-address-help = Kaneo を開くアドレスです。localhost とループバック以外は HTTPS が必要です。
integrations-kaneo-api-address = API アドレス（任意）
integrations-kaneo-key = API キー
integrations-kaneo-key-help = Kaneo の Settings → Account → API Keys でキーを作成してください。
integrations-kaneo-key-required = API キーを入力するか、ブラウザでサインインしてください。
integrations-kaneo-connected = 接続済み
integrations-kaneo-reconnect = 再接続
integrations-kaneo-reconnect-required = 再接続が必要
integrations-kaneo-unreachable = 接続できません
integrations-kaneo-spec-refused = 仕様が拒否されました
integrations-kaneo-disconnect = 切断
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = この Kaneo アカウントとの接続を解除しますか？
integrations-kaneo-disconnect-body = そのトークンとキャッシュした課題が、このコンピューターから削除されます。
integrations-kaneo-address-invalid = 有効な HTTPS アドレスを入力してください。HTTP は localhost とループバックのみ使用できます。
integrations-kaneo-spec-notice = この Kaneo インスタンスには { $missing } がありません。{ $floor } 以降で対応しています。
integrations-kaneo-unauthorized = Kaneo が認証情報を拒否しました。アカウントを再接続してください。
integrations-kaneo-rate-limited = Kaneo のリクエスト制限に達しました。後で再試行してください。
integrations-kaneo-sign-in-timed-out = Kaneo のサインインがタイムアウトしました。再試行してください。
integrations-kaneo-sign-in-denied = Kaneo のサインインが拒否されました。再試行してください。
integrations-kaneo-sign-in-canceled = Kaneo のサインインをキャンセルしました。
integrations-kaneo-ports-busy = コールバック用ポートが使用中です。別のサインインを閉じて再試行してください。
integrations-kaneo-asset-host-refused = Kaneo が添付ファイルのアドレスを拒否しました。
integrations-kaneo-narrowed = 一部の Kaneo アカウントを読み込めませんでした。キャッシュされた課題を表示します。
integrations-kaneo-close-out-skipped = リンクされた Kaneo 課題を閉じられませんでした。
integrations-kaneo-project-key-ambiguous = 複数の Kaneo プロジェクトがこのキーに一致します。Kaneo プロジェクト ID を指定してください。
integrations-kaneo-sync-paused = リクエスト制限で Kaneo の同期を一時停止しました。次回の更新で再開します。
# Same as English.
integrations-kaneo-account-line = { $user } としてサインイン中 · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = セッション有効期限：{ $expiry }
integrations-kaneo-copy-note = Kaneo の認証情報は選択した環境のシークレットストアに一度だけコピーされます。

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = そのトークンとキャッシュした課題が、フリート内のすべてのマシンから削除されます。
