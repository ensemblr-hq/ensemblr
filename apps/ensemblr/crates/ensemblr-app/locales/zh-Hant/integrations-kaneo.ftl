# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = 尚未連線至任何 Kaneo 帳號
integrations-kaneo-description = 每個帳戶可存取你所屬的所有 Kaneo 組織和 Kaneo 專案。
integrations-kaneo-connect = 連線 Kaneo
integrations-kaneo-connect-key = 使用 API 金鑰連線
integrations-kaneo-browser = 在瀏覽器中登入
integrations-kaneo-address = Kaneo 位址
integrations-kaneo-address-help = 輸入開啟 Kaneo 時使用的位址。除 localhost 和回環位址外，必須使用 HTTPS。
integrations-kaneo-api-address = API 位址（選填）
integrations-kaneo-key = API 金鑰
integrations-kaneo-key-help = 在 Kaneo 的 Settings → Account → API Keys 中建立金鑰。
integrations-kaneo-key-required = 輸入 API 金鑰或在瀏覽器中登入。
integrations-kaneo-connected = 已連線
integrations-kaneo-reconnect = 重新連線
integrations-kaneo-reconnect-required = 需要重新連線
integrations-kaneo-unreachable = 無法存取
integrations-kaneo-spec-refused = 規格遭拒絕
integrations-kaneo-disconnect = 中斷連線
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = 要中斷與此 Kaneo 帳戶的連線嗎？
integrations-kaneo-disconnect-body = 此電腦會移除該帳戶的權杖與快取議題。
integrations-kaneo-address-invalid = 請輸入有效的 HTTPS 位址；HTTP 僅適用於 localhost 和回環位址。
integrations-kaneo-spec-notice = 此 Kaneo 執行個體缺少 { $missing }。從 { $floor } 起支援。
integrations-kaneo-unauthorized = Kaneo 拒絕了憑證。請重新連線帳戶。
integrations-kaneo-rate-limited = Kaneo 正在限制請求。請稍後重試。
integrations-kaneo-sign-in-timed-out = Kaneo 登入逾時。請重試。
integrations-kaneo-sign-in-denied = Kaneo 登入遭拒絕。請重試。
integrations-kaneo-sign-in-canceled = Kaneo 登入已取消。
integrations-kaneo-ports-busy = 回呼連接埠被佔用。請關閉其他登入後重試。
integrations-kaneo-asset-host-refused = Kaneo 拒絕了附件位址。
integrations-kaneo-narrowed = 部分 Kaneo 帳戶無法讀取，正在顯示快取的議題。
integrations-kaneo-close-out-skipped = 無法關閉連結的 Kaneo 議題。
integrations-kaneo-project-key-ambiguous = 此鍵符合多個 Kaneo 專案。請指定 Kaneo 專案 ID。
integrations-kaneo-sync-paused = 由於請求限制，Kaneo 同步已暫停。將在下次重新整理時繼續。
# Same as English.
integrations-kaneo-account-line = 已以 { $user } 身分登入 · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = 工作階段到期時間：{ $expiry }
integrations-kaneo-copy-note = Kaneo 憑證會複製一次並保存在所選環境的金鑰儲存區中。

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = 群組中的每部裝置都會移除其權杖與快取議題。
