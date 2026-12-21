## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = 此项目所在的计算机未连接，无法读取或保存机密。
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = 无法列出 { $label } 的 Infisical 项目：客户端凭据被拒绝。
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = 无法列出 { $label } 的 Infisical 项目：无法连接到实例。
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = 无法列出 { $label } 的 Infisical 项目：无法从密钥环读取客户端密钥。
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = 无法列出 { $label } 的 Infisical 项目：密钥环中没有客户端密钥。
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = 密钥环不可用。请先选择使用加密文件，再保存机密。
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = 请通过 HTTPS 连接 Infisical。本机实例可以例外。
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical 拒绝了此客户端 ID 和客户端密钥。
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = 无法连接到 Infisical。
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = 此计算机身份已从本机移除。
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = 没有可访问所关联 Infisical 实例的计算机身份。
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = 请选择用于解析此机密关联的计算机身份。
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = 请输入类似 API_KEY 的环境变量名。ENSEMBLR_ 开头的名称已保留。
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical 未响应，本次启动使用了上次返回的值。
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical 未响应，进程启动时未加载其变量。
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = 本机没有与此机密关联匹配的计算机身份。
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = 机密保存在加密文件中，密钥也存放在同一目录。这样比使用系统密钥环更不安全。
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = 打开机密设置
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = 在此工作区隐藏，直到 Ensemblr 重启
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = 本机没有能读取此关联的计算机身份，启动时无法获取其中的机密。
# Keyring.
integrations-secrets-keyring = 机密存储
# Keyring line.
integrations-secrets-keyring-line = 本机保存凭据和密钥的位置。
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = 本机保存凭据和密钥的位置。Linear、Kaneo 和 Infisical 账户与设备群中的每台计算机共享。
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = 存储位置
# System keyring.
integrations-secrets-system-keyring = 系统密钥环
# Weak file.
integrations-secrets-weak-file = 加密文件（安全性较低）
# Memory.
integrations-secrets-memory = 仅在内存中
# Unavailable.
integrations-secrets-unavailable = 不可用
# Accept weak.
integrations-secrets-accept-weak = 使用加密文件
# Confirm weak.
integrations-secrets-confirm-weak = 使用加密文件
# Weak question.
integrations-secrets-weak-question = 将机密保存在加密文件中？
# Weak warning.
integrations-secrets-weak-warning = 文件已加密，但密钥存放在同一目录。能读取这两个文件的人都能恢复机密。
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = 每个身份只能读取已获授权的 Infisical 项目。
# Add identity.
integrations-secrets-add-identity = 添加计算机身份
# Recheck.
integrations-secrets-recheck = 重新检查
# Remove.
integrations-secrets-remove = 移除
# Remove line.
integrations-secrets-remove-line = 通过此身份关联的项目将无法获取机密，直到你重新添加它。
# The question before removing a Machine Identity.
integrations-secrets-remove-question = 移除 { $label }？
# Connected.
integrations-secrets-connected = 已连接
# Auth failed.
integrations-secrets-auth-failed = 客户端凭据被拒绝
# Unreachable.
integrations-secrets-unreachable = 无法连接到实例
# Keyring unavailable.
integrations-secrets-keyring-unavailable = 密钥环不可用，无法读取客户端密钥
# Secret missing.
integrations-secrets-secret-missing = 缺少客户端密钥，请重新添加计算机身份
# Label.
integrations-secrets-label = 名称
# Site.
integrations-secrets-site = 实例
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = 美国：{ $us } · 欧盟：{ $eu }
# Client id.
integrations-secrets-client-id = 客户端 ID
# Client secret.
integrations-secrets-client-secret = 客户端密钥
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = 例如 production
# Client id placeholder.
integrations-secrets-client-id-placeholder = 此身份在 Universal Auth 中的客户端 ID
# Add.
integrations-secrets-add = 添加
# Cancel.
integrations-secrets-cancel = 取消
# Repo link.
integrations-secrets-repo-link = 机密关联
# Repo link line.
integrations-secrets-repo-link-line = 关联指定一个 Infisical 项目、环境和路径。值仅在终端或脚本启动时解析。
# Secret rows.
integrations-secrets-secret-rows = 机密条目
# Secret rows line.
integrations-secrets-secret-rows-line = 值只能写入。Ensemblr 只显示名称和用于替换的输入框，从不显示已存储的值。
# Value.
integrations-secrets-value = 新值
# Delete.
integrations-secrets-delete = 删除
# Delete line.
integrations-secrets-delete-line = 删除后，该值将从本机移除，且无法恢复。
# The question before deleting a secret.
integrations-secrets-delete-question = 删除 { $name }？
# No link.
integrations-secrets-no-link = 此仓库尚未设置 Infisical 关联。
# Loading.
integrations-secrets-loading = 正在读取机密…
# App scope.
integrations-secrets-app-scope = 应用
# Repository scope.
integrations-secrets-repository-scope = 仓库
# Workspace scope.
integrations-secrets-workspace-scope = 工作区
# Link project.
integrations-secrets-link-project = 项目
# Link environment.
integrations-secrets-link-environment = 环境
# Link path.
integrations-secrets-link-path = 路径
integrations-secrets-link-path-line = / 读取环境的根文件夹。
# Save link.
integrations-secrets-save-link = 保存关联
# Save detected line.
integrations-secrets-save-detected-line = 保存后，当前选项将写入 .ensemblr/settings.toml。
# Detected.
integrations-secrets-detected = 从 .infisical.json 检测到
# Committed.
integrations-secrets-committed = 已保存在 .ensemblr/settings.toml 中
# Dismiss.
integrations-secrets-dismiss = 忽略
# Choose identity.
integrations-secrets-choose-identity = 选择身份
# Workspace.
integrations-secrets-workspace = 通过工作区写入
# Site needs https.
integrations-secrets-site-needs-https = 地址须以 https:// 开头。
# Needs client id.
integrations-secrets-needs-client-id = 请输入此身份的客户端 ID。
# Needs secret.
integrations-secrets-needs-secret = 请输入此身份的客户端密钥。
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = 有多个身份与此实例匹配。
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = 解析出的名称
# A stored Secret's line.
integrations-secrets-stored-here = 保存在本机。值始终隐藏。
# Under the new Secret's name.
integrations-secrets-name-replaces = 使用现有名称会覆盖原值。
# Secrets with no Project chosen.
integrations-secrets-choose-project = 请选择要编辑机密的项目。
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = 未知身份
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = 本机的所有项目和工作区。
# What a Project's Secret reaches.
integrations-secrets-scope-project = 此项目下的所有工作区。
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = 仅限所选工作区。
# The empty list of machine identities.
integrations-secrets-no-identities = 暂无计算机身份
# The add row's name once an identity is listed.
integrations-secrets-another-identity = 其他计算机身份
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = 借助计算机身份，Ensemblr 可在本机启动终端或脚本时从 Infisical 读取项目机密。
# Under the client secret field.
integrations-secrets-secret-once = 客户端密钥仅发送一次，之后不会再显示。

integrations-secrets-remove-line-fleet = 它将从设备群中的每台计算机移除。通过它链接的项目在您重新添加之前不会再收到密钥。

integrations-secrets-delete-line-fleet = 该值将从设备群中的每台计算机移除，且无法恢复。

integrations-secrets-stored-shared = 已与设备群共享。值始终隐藏。

integrations-secrets-stored-only-here = 仅在这台计算机上。值始终隐藏。

integrations-secrets-only-here = 仅此计算机

integrations-secrets-share-question = 与设备群共享 { $name }？

integrations-secrets-share-line = 设备群中已有同名条目。此值将在每台计算机上替换它。

integrations-secrets-share-ok = 共享
