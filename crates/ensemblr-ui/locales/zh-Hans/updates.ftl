ui-updates-title = 更新
ui-updates-automatic = 自动更新
ui-updates-off = 自动更新已关闭。应用不会检查、下载或安装更新。
ui-updates-wait = 正在等待更新状态…
ui-updates-offline = 连接已断开，无法获取更新状态。
ui-updates-developer = 此开发版本不会自行更新。
ui-updates-nix = 此应用的更新由 Nix 管理。
ui-updates-homebrew = 此应用的更新由 Homebrew 管理。
ui-updates-current = 应用会自动检查更新。
ui-updates-checking = 正在检查更新…
ui-updates-progress = 正在下载更新（{ $percent }%）。
ui-updates-downloaded = 正在下载更新（已接收 { $size } KiB）。
ui-updates-ready = 版本 { $version } 已就绪，可以安装。
ui-updates-installing = 正在安装更新…
ui-updates-failed = 上次更新失败。应用仍在运行当前版本。
ui-updates-rolled-back = 版本 { $version } 无法使用。应用仍在运行当前版本。
ui-updates-unsupported = 此版本不支持更新。
ui-updates-changed = 更新已更改。请先确认当前版本，再重启。
ui-updates-unavailable = 没有可安装的更新。
ui-updates-translocated = 将此应用移至“应用程序”文件夹，然后重新打开以进行更新。
ui-updates-not-writable = 应用无法在当前位置准备更新。请下载新版本来替换此副本。
ui-updates-other-volume = 应用位于其他卷上。请下载新版本来替换当前应用。
ui-updates-swap-unsupported = 此文件系统无法安全替换应用。请下载并安装新版本。
ui-updates-extracted = 此 AppImage 已解包。请下载新的 AppImage 并直接运行。
ui-updates-available = 版本 { $version } 已发布。
ui-updates-restart = 重启以更新
ui-updates-restart-command = { ui-updates-restart }
ui-updates-dismiss = 隐藏
ui-updates-download = 下载更新
ui-updates-confirm = 安装版本 { $version } 并重启？
ui-updates-waiting-messages = 等待发送的消息可能无法送达。

ui-updates-preference-failed = 无法保存更新设置。{ $reason }

ui-updates-busy =
    { $count ->
        *[other] 重启会中断 { $count } 项工作。总数包括轮次和等待发送的消息。
    }

ui-updates-blocked-no-link = 应用无法在当前位置准备更新。
ui-updates-install-unavailable = 暂时无法安装更新。
ui-updates-install-failed = 无法安装版本 { $version }。
ui-updates-cannot-retry = 无法安装版本 { $version }。无法在应用内重试此次更新。
ui-updates-can-retry = 无法安装版本 { $version }。可以重试安装更新。
ui-updates-request-failed = 无法发送更新请求。{ $message }
ui-updates-restart-unconfirmed = 无法确认是否已重启。

ui-updates-busy-work =
    { $count ->
        *[other] 重启将停止 { $count } 项工作。总数包括轮次、脚本、在终端运行的程序和计算作业。
    }

ui-updates-reopen = 退出并重新打开应用，即可使用新版本。
ui-updates-send-paused = 应用请求重启时会暂停发送。
ui-updates-edit-paused = 应用请求重启时会暂停编辑。
ui-updates-check = 检查更新
ui-updates-check-command = { ui-updates-check }
ui-updates-check-off = 打开自动更新后才能检查更新。
ui-updates-check-unavailable = 应用暂时无法检查更新。
ui-updates-up-to-date = 已是最新版本。
ui-updates-check-failed = 无法检查更新，请稍后再试。
