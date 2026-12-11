## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = 複製設定
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = 將 { $from } 上的設定寫入你選擇的電腦。這裡未設定的項目會保留該電腦原本的設定。
# The destination picker's label.
copy-copy-to = 複製到
# Shown while the plan of what to copy loads.
copy-planning = 正在計算設定項目…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
        [0] 無可複製的設定。你尚未設定可轉移至 { $to } 的項目。
       *[other] 將把 { $count } 項設定寫入 { $to }。
    }
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out =
    這些設定僅適用於個別電腦，已略過：{ $shown }{ $more ->
        [0] {""}
       *[other] 、另 { $more } 項
    }。
# The dialog's confirm button once the count is known.
copy-settings-ok = 複製 { $count } 項設定
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = 複製設定
# The confirm button while the copy runs.
copy-copying = 正在複製…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = 已將 { $count } 項設定複製到 { $to }。
# The cancel button.
copy-cancel = 取消
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = 無法讀取要複製的設定。

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = 複製登入資訊
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = 請選擇 { $from } 上的登入資訊，以及要複製到的電腦。
# The sign-in picker's label.
copy-what = 登入資訊
# Note under the GitHub row.
copy-github-note = 複製 gh 為 github.com 輸出的權杖，可能是在該電腦上為 Ensemblr 設定的 GH_TOKEN。此電腦不會儲存該權杖。
# Note under the GitLab row.
copy-gitlab-note = 複製 glab 為下方主機使用的權杖，可能是在該電腦上為 Ensemblr 設定的 GITLAB_TOKEN。此電腦不會儲存該權杖。
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = 如果 glab 是透過瀏覽器登入的，該權杖會在數小時內於另一台電腦上過期，而那台電腦不會取得更新權杖。請在那台電腦上執行 glab auth login 登入，以維持有效。
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = 另一台電腦環境中的 GITLAB_TOKEN 優先於複製的權杖。
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = GitLab 主機
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = 請輸入 GitLab 主機，例如 gitlab.com。
# The GitLab sign-in's name in the toast. $host is the host.
copy-gitlab-named = GitLab（{ $host }）
# Note under the Linear row.
copy-linear-note = 每部電腦都須個別登入 Linear。瀏覽器會在此電腦開啟，另一部電腦會取得專屬存取權。權杖不會被複製。
# An Infisical row. $label names the Infisical sign-in.
copy-infisical = Infisical：{ $label }
# Note under an Infisical row.
copy-infisical-note = 複製裝置身分的用戶端 ID 和密碼。密碼僅會經過此應用程式一次，此處不會儲存。
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } 沒有鑰匙圈，因此會將機密資料存入檔案。任何能讀取該使用者檔案的人都能讀取這份登入資訊。
# The sign-in dialog's confirm button.
copy-sign-in-ok = 複製登入資訊
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = 已將 { $what } 的登入資訊複製到 { $to }。
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = { $to } 已連線至 Linear。
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = 等候你在瀏覽器完成操作…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = 沒有可複製的項目。

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = 使用你自己的 SSH 設定透過 SSH 開啟。
