# Same as English.
integrations-kaneo-name = Kaneo
# The connect row's name while no account is listed.
integrations-kaneo-not-connected = 尚未连接 Kaneo 账户
integrations-kaneo-description = 每个账户可访问你所属的所有 Kaneo 组织和 Kaneo 项目。
integrations-kaneo-connect = 连接 Kaneo
integrations-kaneo-connect-key = 使用 API 密钥连接
integrations-kaneo-browser = 在浏览器中登录
integrations-kaneo-address = Kaneo 地址
integrations-kaneo-address-help = 输入打开 Kaneo 时使用的地址。除 localhost 和回环地址外，必须使用 HTTPS。
integrations-kaneo-api-address = API 地址（可选）
integrations-kaneo-key = API 密钥
integrations-kaneo-key-help = 在 Kaneo 的 Settings → Account → API Keys 中创建密钥。
integrations-kaneo-key-required = 输入 API 密钥或在浏览器中登录。
integrations-kaneo-connected = 已连接
integrations-kaneo-reconnect = 重新连接
integrations-kaneo-reconnect-required = 需要重新连接
integrations-kaneo-unreachable = 无法访问
integrations-kaneo-spec-refused = 规范被拒绝
integrations-kaneo-disconnect = 断开连接
# The question the disconnect dialog asks.
integrations-kaneo-disconnect-title = 断开与此 Kaneo 账户的连接？
integrations-kaneo-disconnect-body = 本机将移除对应的令牌和缓存的事项。
integrations-kaneo-address-invalid = 请输入有效的 HTTPS 地址；HTTP 仅适用于 localhost 和回环地址。
integrations-kaneo-spec-notice = 此 Kaneo 实例缺少 { $missing }。从 { $floor } 起支持。
integrations-kaneo-unauthorized = Kaneo 拒绝了凭据。请重新连接账户。
integrations-kaneo-rate-limited = Kaneo 正在限制请求。请稍后重试。
integrations-kaneo-sign-in-timed-out = Kaneo 登录超时。请重试。
integrations-kaneo-sign-in-denied = Kaneo 登录被拒绝。请重试。
integrations-kaneo-sign-in-canceled = Kaneo 登录已取消。
integrations-kaneo-ports-busy = 回调端口被占用。请关闭其他登录后重试。
integrations-kaneo-asset-host-refused = Kaneo 拒绝了附件地址。
integrations-kaneo-narrowed = 部分 Kaneo 账户无法读取，正在显示缓存的议题。
integrations-kaneo-close-out-skipped = 无法关闭关联的 Kaneo 议题。
integrations-kaneo-project-key-ambiguous = 此键匹配多个 Kaneo 项目。请指定 Kaneo 项目 ID。
integrations-kaneo-sync-paused = 由于请求限制，Kaneo 同步已暂停。将在下次刷新时继续。
# Same as English.
integrations-kaneo-account-line = 已登录为 { $user } · { $state }{ $has-refusal ->
        [yes] { " " }· { $refusal }
       *[no] { "" }
    }{ $has-expiry ->
        [yes] { " " }· { $expiry }
       *[no] { "" }
    }
integrations-kaneo-expires = 会话到期时间：{ $expiry }
integrations-kaneo-copy-note = Kaneo 凭据会复制一次并保存在所选环境的密钥存储中。

# Same as English.
integrations-kaneo-account-name = { $name } · { $detail }
integrations-kaneo-account-name-both = { $name } · { $authority } · { $person }
# Same as English.
integrations-kaneo-copy-name = Kaneo: { $account }

integrations-kaneo-disconnect-body-fleet = 设备群中的每台计算机都将移除对应的令牌和缓存的事项。
