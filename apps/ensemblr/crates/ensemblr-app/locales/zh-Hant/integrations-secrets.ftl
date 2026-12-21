## The keyring's, Machine Identities' and Secret rows' words.

# The Secrets pane's line while the computer that holds its Project isn't connected, so nothing it asks can be read or saved.
integrations-secrets-not-connected = 存放此專案的電腦尚未連線，無法讀取或儲存專案的機密資料。
# Why one Machine Identity's projects are missing from a merged picker. Case: auth-failed.
integrations-secrets-narrowed-auth-failed = 無法列出 { $label } 的 Infisical 專案：用戶端憑證遭拒。
# Why one Machine Identity's projects are missing from a merged picker. Case: unreachable.
integrations-secrets-narrowed-unreachable = 無法列出 { $label } 的 Infisical 專案：無法連線至執行個體。
# Why one Machine Identity's projects are missing from a merged picker. Case: keyring-unavailable.
integrations-secrets-narrowed-keyring-unavailable = 無法列出 { $label } 的 Infisical 專案：無法從鑰匙圈取得用戶端密鑰。
# Why one Machine Identity's projects are missing from a merged picker. Case: secret-missing.
integrations-secrets-narrowed-secret-missing = 無法列出 { $label } 的 Infisical 專案：鑰匙圈中沒有用戶端密鑰。
# What `failure` says. Case: keyring-unavailable.
integrations-secrets-failure-keyring-unavailable = 鑰匙圈無法使用。儲存機密資料前，請選用加密檔案儲存。
# What `failure` says. Case: infisical-insecure-url.
integrations-secrets-failure-infisical-insecure-url = 除非 Infisical 在此電腦上執行，否則請使用 HTTPS。
# What `failure` says. Case: infisical-auth-failed.
integrations-secrets-failure-infisical-auth-failed = Infisical 拒絕了這組用戶端 ID 和密鑰。
# What `failure` says. Case: infisical-unreachable.
integrations-secrets-failure-infisical-unreachable = 無法連線至 Infisical。
# What `failure` says. Case: unknown-infisical-account.
integrations-secrets-failure-unknown-infisical-account = 此電腦上已沒有該裝置身分。
# What `failure` says. Case: infisical-no-account.
integrations-secrets-failure-infisical-no-account = 沒有裝置身分可存取已連結的 Infisical 執行個體。
# What `failure` says. Case: infisical-ambiguous-account.
integrations-secrets-failure-infisical-ambiguous-account = 選擇要用來解析此機密資料連結的裝置身分。
# What `failure` says. Case: invalid-env-name.
integrations-secrets-failure-invalid-env-name = 請使用 API_KEY 之類的環境變數名稱。以 ENSEMBLR_ 開頭的名稱已保留。
# What `notice` says. Case: infisical-fallback-used.
integrations-secrets-notice-infisical-fallback-used = Infisical 未回應，這次啟動使用上次取得的值。
# What `notice` says. Case: infisical-unavailable.
integrations-secrets-notice-infisical-unavailable = Infisical 未回應，處理程序已在未取得這些變數的情況下啟動。
# What `notice` says. Case: infisical-no-account-for-link.
integrations-secrets-notice-infisical-no-account-for-link = 此電腦上沒有符合此機密資料連結的裝置身分。
# What `notice` says. Case: weak-secret-store-in-use.
integrations-secrets-notice-weak-secret-store-in-use = 機密資料存放在加密檔案中，金鑰就放在旁邊。安全性低於系統鑰匙圈。
# A Secrets notice's fix, where a Workspace shows it.
integrations-secrets-open-secrets = 開啟機密資料設定
# The tooltip of a Workspace's Secrets notice's ×.
integrations-secrets-hide-notice = 在此工作區隱藏，直到 Ensemblr 重新啟動
# The Project's link that no Machine Identity here can read.
integrations-secrets-no-identity = 此電腦上沒有可讀取此連結的裝置身分，啟動時將無法取得其中的機密資料。
# Keyring.
integrations-secrets-keyring = 機密資料儲存方式
# Keyring line.
integrations-secrets-keyring-line = 此電腦保存憑證與密鑰的位置。
# The same inside a Fleet: it stands above the three account lists.
integrations-secrets-keyring-line-fleet = 此電腦保存憑證與密鑰的位置。Linear、Kaneo 和 Infisical 帳號會與群組中的每部裝置共用。
# The store's row in its card: where they are kept now.
integrations-secrets-stored-in = 儲存位置
# System keyring.
integrations-secrets-system-keyring = 系統鑰匙圈
# Weak file.
integrations-secrets-weak-file = 加密檔案（安全性較低）
# Memory.
integrations-secrets-memory = 僅限記憶體
# Unavailable.
integrations-secrets-unavailable = 無法使用
# Accept weak.
integrations-secrets-accept-weak = 使用加密檔案
# Confirm weak.
integrations-secrets-confirm-weak = 使用加密檔案
# Weak question.
integrations-secrets-weak-question = 要將機密資料存入加密檔案嗎？
# Weak warning.
integrations-secrets-weak-warning = 檔案會加密，金鑰則存放在同一處。能讀取這兩個檔案的人都可以還原機密資料。
# Identities.
# Same as English.
integrations-secrets-identities = Infisical
# Identities line.
integrations-secrets-identities-line = 每個身分只能讀取獲准存取的 Infisical 專案。
# Add identity.
integrations-secrets-add-identity = 新增裝置身分
# Recheck.
integrations-secrets-recheck = 重新檢查
# Remove.
integrations-secrets-remove = 移除
# Remove line.
integrations-secrets-remove-line = 透過此身分連結的專案將無法取得機密資料，直到你重新新增此身分。
# The question before removing a Machine Identity.
integrations-secrets-remove-question = 要移除 { $label } 嗎？
# Connected.
integrations-secrets-connected = 已連線
# Auth failed.
integrations-secrets-auth-failed = 用戶端憑證遭拒
# Unreachable.
integrations-secrets-unreachable = 無法連線至執行個體
# Keyring unavailable.
integrations-secrets-keyring-unavailable = 鑰匙圈無法使用，因此無法讀取用戶端密鑰
# Secret missing.
integrations-secrets-secret-missing = 缺少用戶端密鑰，請重新新增裝置身分
# Label.
integrations-secrets-label = 名稱
# Site.
integrations-secrets-site = 執行個體
# The hint under the instance field. $us and $eu are the two cloud addresses.
integrations-secrets-site-hint = 美國：{ $us } · 歐盟：{ $eu }
# Client id.
integrations-secrets-client-id = 用戶端 ID
# Client secret.
integrations-secrets-client-secret = 用戶端密鑰
# The fields' placeholders: an example where a label would only repeat.
integrations-secrets-label-placeholder = 例如 production
# Client id placeholder.
integrations-secrets-client-id-placeholder = 取自此身分的 Universal Auth
# Add.
integrations-secrets-add = 新增
# Cancel.
integrations-secrets-cancel = 取消
# Repo link.
integrations-secrets-repo-link = 機密資料連結
# Repo link line.
integrations-secrets-repo-link-line = 連結指定 Infisical 的專案、環境和路徑。只有在啟動終端機或指令碼時才會取得值。
# Secret rows.
integrations-secrets-secret-rows = 機密項目
# Secret rows line.
integrations-secrets-secret-rows-line = 值僅可寫入。Ensemblr 只顯示名稱和替換欄位，已儲存的值會保持隱藏。
# Value.
integrations-secrets-value = 新值
# Delete.
integrations-secrets-delete = 刪除
# Delete line.
integrations-secrets-delete-line = 此值會從此電腦移除，且無法復原。
# The question before deleting a secret.
integrations-secrets-delete-question = 要刪除 { $name } 嗎？
# No link.
integrations-secrets-no-link = 此儲存庫尚未設定 Infisical 連結。
# Loading.
integrations-secrets-loading = 正在讀取機密資料…
# App scope.
integrations-secrets-app-scope = 應用程式
# Repository scope.
integrations-secrets-repository-scope = 儲存庫
# Workspace scope.
integrations-secrets-workspace-scope = 工作區
# Link project.
integrations-secrets-link-project = 專案
# Link environment.
integrations-secrets-link-environment = 環境
# Link path.
integrations-secrets-link-path = 路徑
integrations-secrets-link-path-line = / 讀取環境的根資料夾。
# Save link.
integrations-secrets-save-link = 儲存連結
# Save detected line.
integrations-secrets-save-detected-line = 儲存會將這些選項寫入 .ensemblr/settings.toml。
# Detected.
integrations-secrets-detected = 從 .infisical.json 偵測到
# Committed.
integrations-secrets-committed = 已儲存至 .ensemblr/settings.toml
# Dismiss.
integrations-secrets-dismiss = 關閉
# Choose identity.
integrations-secrets-choose-identity = 選擇身分
# Workspace.
integrations-secrets-workspace = 透過工作區寫入
# Site needs https.
integrations-secrets-site-needs-https = 網址須以 https:// 開頭。
# Needs client id.
integrations-secrets-needs-client-id = 輸入此身分的用戶端 ID。
# Needs secret.
integrations-secrets-needs-secret = 輸入此身分的用戶端密鑰。
# More than one Machine Identity matches the instance.
integrations-secrets-ambiguous-identity = 有多個身分符合此執行個體。
# The heading over the names a Secret resolves to.
integrations-secrets-resolved-names = 已解析的名稱
# A stored Secret's line.
integrations-secrets-stored-here = 儲存在此電腦上。值會保持隱藏。
# Under the new Secret's name.
integrations-secrets-name-replaces = 使用現有名稱會取代原本的值。
# Secrets with no Project chosen.
integrations-secrets-choose-project = 選擇要編輯機密資料的專案。
# A link whose Machine Identity is gone.
integrations-secrets-unknown-identity = 未知的身分
# What a computer-wide Secret reaches.
integrations-secrets-scope-everywhere = 此電腦上的所有專案和工作區。
# What a Project's Secret reaches.
integrations-secrets-scope-project = 此專案中的所有工作區。
# What a Workspace's Secret reaches.
integrations-secrets-scope-workspace = 僅限所選工作區。
# The empty list of machine identities.
integrations-secrets-no-identities = 尚無裝置身分
# The add row's name once an identity is listed.
integrations-secrets-another-identity = 其他裝置身分
# The add dialog's line: what a machine identity is for.
integrations-secrets-add-identity-line = 有了裝置身分，Ensemblr 就能在此電腦啟動終端機或指令碼時，從 Infisical 讀取專案的機密資料。
# Under the client secret field.
integrations-secrets-secret-once = 只會傳送一次，之後不會再顯示。

integrations-secrets-remove-line-fleet = 它會從群組中的每部裝置移除。透過它連結的專案在您重新加入前不會再收到密鑰。

integrations-secrets-delete-line-fleet = 此值會從群組中的每部裝置移除，且無法復原。

integrations-secrets-stored-shared = 已與群組共用。值會保持隱藏。

integrations-secrets-stored-only-here = 僅在此裝置上。值會保持隱藏。

integrations-secrets-only-here = 僅限此裝置

integrations-secrets-share-question = 要與群組共用 { $name } 嗎？

integrations-secrets-share-line = 群組中已有同名項目。此值會在每部裝置上取代它。

integrations-secrets-share-ok = 共用
