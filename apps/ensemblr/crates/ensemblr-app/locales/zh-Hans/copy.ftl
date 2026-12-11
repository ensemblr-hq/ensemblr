## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = 复制设置
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = 你在 { $from } 上的设置会写入所选计算机。你在此处未配置的设置会保留目标计算机上的值。
# The destination picker's label.
copy-copy-to = 复制到
# Shown while the plan of what to copy loads.
copy-planning = 正在统计设置…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] 没有可复制的设置：你尚未配置可复制到 { $to } 的设置。
    *[other] 将向 { $to } 写入 { $count } 项设置。
    }
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = 以下设置仅适用于此计算机，未复制：{ $shown }{ $more ->
    [0] {""}
    *[other] ，另有 { $more } 项
    }。
# The dialog's confirm button once the count is known.
copy-settings-ok = 复制 { $count } 项设置
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = 复制设置
# The confirm button while the copy runs.
copy-copying = 正在复制…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = 已将 { $count } 项设置复制到 { $to }。
# The cancel button.
copy-cancel = 取消
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = 无法读取要复制的设置。

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = 复制登录信息
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = 从 { $from } 选择一项登录信息，再选择目标计算机。
# The sign-in picker's label.
copy-what = 登录信息
# Note under the GitHub row.
copy-github-note = 复制 gh 为 github.com 输出的令牌，也可能复制源计算机上为 Ensemblr 设置的 GH_TOKEN。此令牌不会保存在本机。
# Note under the GitLab row.
copy-gitlab-note = 复制 glab 为下方主机使用的令牌，也可能是在该主机上为 Ensemblr 设置的 GITLAB_TOKEN。此令牌不会保存在本机。
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = 如果 glab 是通过浏览器登录的，该令牌会在数小时内于另一台电脑上过期，且那台电脑不会获得刷新令牌。请在那台电脑上运行 glab auth login 登录，以保持有效。
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = 另一台电脑环境中的 GITLAB_TOKEN 优先于复制的令牌。
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = GitLab 主机
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = 请输入 GitLab 主机，例如 gitlab.com。
# The GitLab sign-in's name in the toast. $host is the host.
copy-gitlab-named = GitLab（{ $host }）
# Note under the Linear row.
copy-linear-note = Linear 需要在各台计算机上单独登录。浏览器会在本机打开，另一台计算机将单独取得访问权限。此操作不会复制令牌。
# An Infisical row. $label names the Infisical sign-in.
# Same as English.
copy-infisical = Infisical：{ $label }
# Note under an Infisical row.
copy-infisical-note = 复制计算机身份的客户端 ID 和机密。机密只会经此应用传递一次，不会保存在本机。
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } 没有密钥环，会将机密存入文件。能读取该用户文件的任何人都能读取此登录信息。
# The sign-in dialog's confirm button.
copy-sign-in-ok = 复制登录信息
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = 已将 { $what } 的登录信息复制到 { $to }。
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = { $to } 已连接到 Linear。
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = 正在等待你在浏览器中完成操作…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = 没有可复制的内容。

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = 使用你自己的 SSH 配置通过 SSH 打开。
