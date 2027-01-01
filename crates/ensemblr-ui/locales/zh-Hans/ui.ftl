## The timeline: durations, counts, the work line, an answer's actions, picture placeholders and shell lines.

# A call that waits for the user's answer, beside its diamond. Keep it short.
ui-timeline-waiting-for-you = 等待你回应

# How long a call took, under a second: less than a tenth of a second. "s" is seconds. Keep it short.
ui-timeline-duration-under-a-tenth = 少于 0.1 秒

# How long a call took under ten seconds, one decimal: "0.4s". $secs is whole seconds, $tenth one digit. Keep it short.
ui-timeline-duration-tenths = { $secs }.{ $tenth } 秒

# How long a call took under a minute: "12s". Keep it short.
ui-timeline-duration-seconds = { $secs } 秒

# How long a call took under an hour: "2m 11s" (minutes, seconds). Keep it short.
ui-timeline-duration-minutes = { $minutes } 分 { $secs } 秒

# How long a call took an hour or more: "1h 2m" (hours, minutes). Keep it short.
ui-timeline-duration-hours = { $hours } 小时 { $minutes } 分

# A turn's running clock under a minute: "12s". Keep it short.
ui-timeline-elapsed-seconds = { $secs } 秒

# A turn's running clock under an hour: "3m 05s". $secs is padded to two digits. Keep it short.
ui-timeline-elapsed-minutes = { $minutes } 分 { $secs } 秒

# A turn's running clock of an hour or more: "1h 02m". $minutes is padded to two digits. Keep it short.
ui-timeline-elapsed-hours = { $hours } 小时 { $minutes } 分

# A count of tool calls in a work line: "4 tool calls".
ui-timeline-tool-calls = { $count } 次工具调用

# A count of a sub-agent's steps: "14 steps".
ui-timeline-steps = { $count } 个步骤

# A diff summary's head over the changed files: "3 files changed".
ui-timeline-files-changed = 已更改 { $count } 个文件

# The control under a folded file grid. With exactly two files it says both.
ui-timeline-show-all-files = { $count ->
    [2] 显示两个文件
   *[other] 显示全部 { $count } 个文件
}

# The chip that ends a folded diff summary's row, for the files left out: "9 more". No "+", which would read as an added-lines count. Keep it short.
ui-timeline-more-files = 还有 { $count } 个

# The control under a file grid shown whole, which folds it again. Keep it short.
ui-timeline-show-fewer = 显示较少

# The tooltip of a file grid's controls once it shows whole.
ui-timeline-fold-files = 收起至首行

# A settled turn's work line: "Worked for 9s · 4 tool calls". $time is a stopwatch time, $calls the tool-call count.
ui-timeline-worked = 用时 { $time } · { $calls }

# What failed on the way, after the work line's headline: "1 failed". Keep it short.
ui-timeline-failed = { $count } 项失败

# What an image read's placeholder says while its picture is found.
ui-timeline-loading = 正在加载…

# A picture's size in pixels: "1920 × 1080".
# Same as English.
ui-timeline-pixels = { $width } × { $height }

# A thinking block's line once it is done and its length isn't known.
ui-timeline-thought = 已思考

# A thinking block's line once it is done: "Thought for 12s". $time is a duration.
ui-timeline-thought-for = 思考了 { $time }

# A sub-agent card's facts: "14 steps · 2m 11s". $steps is the step count, $time a stopwatch time.
# Same as English.
ui-timeline-sub-agent-facts = { $steps } · { $time }

# The tooltip of the Stop button on a running Subagent's row, which stops that one alone.
ui-timeline-stop-sub-agent = 停止此子智能体

# The button on the line of a shell command that holds the turn: the command goes on beside the conversation.
ui-timeline-move-to-background = 移至后台
# The tooltip of that button: what a press does.
ui-timeline-move-to-background-tip = 命令会继续运行，智能体也会继续工作。

# The task list's line: "Tasks · 3 of 7 done".
ui-timeline-tasks = 任务 · 已完成 { $done } 项，共 { $all } 项

# A test run's line when nothing failed: "612 passed".
ui-timeline-tests-passed = { $passed } 项通过

# A test run's line when some failed: "612 passed · 2 failed".
ui-timeline-tests-passed-failed = { $passed } 项通过 · { $failed } 项失败

# A rate limit's line while it counts down: "Resets in 1:42:10". $left is the countdown clock.
ui-timeline-resets-in = { $left } 后重置

# What an answer cut short by a stop ends with.
ui-timeline-stopped = 已在完成前停止。

# What a prompt on its way says under it.
ui-timeline-sending = 正在发送…

# The label over a call's raw input in the plain preset. Keep it short.
ui-timeline-details = 详情

# The label over an opened call's input. Keep it short.
ui-timeline-input = 输入

# The label over an opened call's output. Keep it short.
ui-timeline-output = 输出

# What a call cut to its start says under it.
ui-timeline-shown-first = 仅显示前 2 KB。

# A long prompt's way to the rest. Keep it short.
ui-timeline-show-more = 显示更多

# A long prompt's way back to its start. Keep it short.
ui-timeline-show-less = 收起

# The final answer's copy button. Keep it short.
ui-timeline-copy = 复制

# The final answer's copy button once pressed. Keep it short.
ui-timeline-copied = 已复制

# The final answer's menu row that copies it without Markdown.
ui-timeline-copy-plain = 复制为纯文本

# The tooltip of the final answer's menu of other ways to copy.
ui-timeline-more-copy = 更多复制选项

# A checkpoint's action, which restores the chat to it. Keep it short.
ui-timeline-restore = 恢复

# The tooltip of Restore on a diff summary's head: what the press does to the files.
ui-timeline-restore-tip = 将文件恢复到本轮开始前的状态

# A branchable prompt's action. Keep it short.
ui-timeline-branch = 从此处创建分支

# The tooltip of a prompt's branch action: what the press makes.
ui-timeline-branch-tip = 从此处创建会话分支，保留截至这条提示词的聊天内容

# The accessible description of a prompt's branch action.
ui-timeline-branch-description = 在新标签页中打开会话分支，保留截至这条提示词的聊天内容

# Shown when a Session branch didn't open, before the reason.
ui-timeline-branch-failed = 无法从此处创建分支

# Asks again for a Session branch that didn't open. Keep it short.
ui-timeline-try-again = 重试

# The tooltip and accessible name of a control that focuses the chat tab called $title.
ui-timeline-focus-tab = 前往 { $title }
ui-timeline-open-in-tab = 在标签页中打开
ui-timeline-open-file-in-tab = 在标签页中打开 { $path }

# What a Question the user left unanswered says in an answered-questions panel.
ui-timeline-no-answer = 无回答

# A picture placeholder's reason when the file is gone.
ui-timeline-picture-no-file = 文件不存在。

# A picture placeholder's reason when the picture is past the size caps.
ui-timeline-picture-too-large = 文件太大，无法预览。

# A picture placeholder's reason when the file doesn't decode.
ui-timeline-picture-unreadable = 无法读取此图片。

# A picture placeholder's reason when what came back was a link, not a picture.
ui-timeline-picture-not-a-picture = 文件不是图片。

# A shell call's whole line while it runs: "Running git status". $target is the command's name.
ui-timeline-shell-running = 正在运行 { $target }

# A shell call's whole line once done: "Ran git status". $target is the command's name.
ui-timeline-shell-ran = 已运行 { $target }

# A shell call's whole line while it runs, when its command can't be summed up.
ui-timeline-shell-running-a-command = 正在运行命令

# A shell call's whole line once done, when its command can't be summed up.
ui-timeline-shell-ran-a-command = 已运行命令
## Timeline: how the Session's tool calls, file tiles and sub-agent cards draw.

# Hover tip on an opened image read's picture preview; says what a click does.
ui-timeline-draw-open-picture = 在图片查看器中打开

# Small label over a sub-agent card's result when the sub-agent's call was refused; also over a tool line's refused result. Keep it to one word.
ui-timeline-draw-refused = 已拒绝

# Small label over a sub-agent card's result when the call succeeded. Keep it to one word.
ui-timeline-draw-result = 结果

# Small label on a tool line whose call the user stopped. Keep it to one word.
ui-timeline-draw-stopped = 已停止

# Tooltip of the chevron button on a file card that folds the first lines of the file away.
ui-timeline-draw-hide-first-lines = 隐藏开头几行

# Tooltip of the chevron button on a file card that unfolds the first lines of the file.
ui-timeline-draw-show-first-lines = 显示开头几行

# Label of the quiet button on an opened Markdown file's card while the source shows; it switches to the formatted view. Keep it short.
ui-timeline-draw-formatted = 格式化视图

# Tooltip of the "Formatted" button.
ui-timeline-draw-show-formatted = 显示格式化内容

# Label of the quiet button on an opened Markdown file's card while the formatted view shows; it switches to the source. Keep it short.
ui-timeline-draw-source = 源文本

# Tooltip of the "Source" button.
ui-timeline-draw-show-source = 显示源文本

# Muted note under a file card's first lines, saying the card shows only the start of the file.
ui-timeline-draw-showing-start = 这里只显示开头。打开文件可查看全文。
## Dictation: the microphone button, its status line and the speech-model download. Model picker: the composer's model chooser.

# Composer status line, before the first speech-model download. { $size } is the model's size, such as "503 MB".
ui-dictation-download-question = 要下载 { $size } 的语音模型吗？模型将保存在此计算机上。

# The speech model's name in Settings. A product name; keep it as it is.
# Same as English.
ui-dictation-model-cohere = Cohere Transcribe 2 Nano

# The line under that name: every language the model hears.
ui-dictation-model-cohere-about = 阿拉伯语、中文、荷兰语、英语、法语、德语、希腊语、意大利语、日语、韩语、波兰语、葡萄牙语、西班牙语和越南语。

# The other speech model's name in Settings. "Whisper" is a product name.
# Same as English.
ui-dictation-model-whisper = Whisper base

# The line under that name.
ui-dictation-model-whisper-about = 仅支持英语。

# Status line while a recording is transcribed.
ui-dictation-transcribing = 正在转写…

# Status line while the microphone starts.
ui-dictation-starting = 正在启动麦克风…

# Tooltip of the microphone button when another composer is dictating.
ui-dictation-tip-in-use = 另一处消息输入框正在使用听写

# Tooltip of the microphone button while recording. Enter is a key name.
ui-dictation-tip-finish = 结束听写（Enter）

# Tooltip of the microphone button while the microphone starts. Esc is a key name.
ui-dictation-tip-stop = 关闭麦克风（Esc）

# Tooltip of the microphone button when idle.
ui-dictation-tip-dictate = 听写

# Button in the status line that dismisses the download question; keep it short.
ui-dictation-not-now = 暂不

# Button in the status line that starts the speech-model download; keep it short.
ui-dictation-download = 下载

# Status line while this composer downloads the speech model.
ui-dictation-downloading = 正在下载语音模型…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-progress = 正在下载语音模型… { $progress }

# Status line while another composer downloads the speech model.
ui-dictation-downloading-elsewhere = 已有语音模型下载正在进行…

# Same, with progress. $progress is like "12 of 78 MB".
ui-dictation-downloading-elsewhere-progress = 已有语音模型下载正在进行… { $progress }

# Button that stops the speech-model download; keep it short.
ui-dictation-cancel = 取消

# Status line while recording; the elapsed time follows it.
ui-dictation-listening = 正在聆听

# Hint beside the recording time. Enter and Esc are key names.
ui-dictation-listening-keys = Enter 结束 · Esc 取消

# Tooltip of the button that closes a dictation error.
ui-dictation-close = 关闭

# Download progress in megabytes. $downloaded and $total are whole numbers.
ui-dictation-progress = 已下载 { $downloaded } MB，共 { $total } MB

# A size in megabytes. $megabytes is a whole number.
# Same as English.
ui-dictation-size = { $megabytes } MB

# Model picker: placeholder of the search field.
ui-model-picker-search = 搜索模型

# Model picker: tooltip of the Favorites tab in the rail.
ui-model-picker-favorites = 收藏

# Model picker: heading of the thinking-levels column.
ui-model-picker-thinking = 思考

# Model picker: tag on a model's default thinking level; keep it short.
ui-model-picker-default = 默认

# Model picker: title of the empty Favorites tab.
ui-model-picker-no-favorites = 暂无收藏

# Model picker: the line under the empty Favorites title.
ui-model-picker-no-favorites-line = 为模型加星后可在此查看。

# Model picker: shown in the levels column for a model without thinking levels.
ui-model-picker-no-levels = 此模型没有思考级别。

# Model picker footer: the normal-speed segment; keep it short.
ui-model-picker-standard = 标准

# Model picker footer: the fast-mode segment; keep it short.
ui-model-picker-fast = 快速

# Model picker: tooltip of an unstarred model's star.
ui-model-picker-star = 添加到收藏

# Model picker: tooltip of a starred model's star.
ui-model-picker-unstar = 从收藏中移除

# Model picker: a Harness tab with no models yet. $harness is the Harness name.
ui-model-picker-no-models = { $harness } 启动后将显示其可用模型

# Model picker: the list when the search matches nothing. $query is what the user typed.
ui-model-picker-no-match = 没有与「{ $query }」匹配的模型
## Shared parts: Markdown chrome (charts, pictures, tables, code), command boxes, dialogs, composer frame

# Under a chart block whose JSON could not be drawn.
ui-markdown-chart-undrawn = 无法绘制此图表。

# Chart toolbar button that switches to the numbers as a table; keep it short.
ui-markdown-chart-view-data = 查看数据

# Tooltip of the "View data" button.
ui-markdown-chart-view-data-tip = 以表格显示数值

# Chart toolbar button, shown while the table is open, that goes back to the chart; keep it short.
ui-markdown-chart-view-chart = 查看图表

# Tooltip of the "View chart" button.
ui-markdown-chart-view-chart-tip = 重新显示图表

# Tooltip of the chart's copy button: copies the chart's numbers.
ui-markdown-chart-copy-data = 复制数据

# Tooltip of the chart's copy button right after it copied.
ui-markdown-chart-copied = 已复制

# Button on a picture placeholder that loads a picture from the web; keep it short.
ui-markdown-picture-load-image = 加载图片

# Placeholder text while a picture is on its way.
ui-markdown-picture-loading = 正在加载…

# Tooltip of the play button over a video preview: opens the video in the user's player.
ui-markdown-picture-play = 在视频播放器中播放

# Tooltip of a picture preview: opens the file in the user's image viewer.
ui-markdown-picture-open = 在图片查看器中打开

# Placeholder reason when the app draws no pictures from the web or files.
ui-markdown-media-not-shown = 这里暂不显示图片。

# Tooltip of a table's copy button right after it copied.
ui-markdown-table-copied = 已复制

# Tooltip of a table's copy button: copies the table as Markdown.
ui-markdown-table-copy = 复制表格

# Label and tooltip of a code block's copy button right after it copied; keep it short.
ui-markdown-code-copied = 已复制

# Tooltip of a code block's copy button.
ui-markdown-code-copy = 复制代码

# Tooltip of the copy icon inside a box that holds a terminal command.
ui-commands-copy-command = 复制命令

# Tooltip of the copy icon inside a box that holds a short code, such as a one-time sign-in code.
ui-commands-copy-code = 复制验证码

# Italic note under a warning when a question was left without an answer.
ui-parts-no-answer = 无回答

# Tooltip of a dialog's close button.
ui-dialog-close = 关闭

# Hint the composer frame shows while files are dragged over it.
ui-composer-drop = 松开即可附加

# Text of a dialog's Cancel button. Keep it short.
ui-dialog-cancel = 取消

# A Connector's setting: the agent uses it. Keep it short.
ui-setting-allowed = 允许

# A Connector's setting: every call asks first. Keep it short.
ui-setting-ask-first = 先询问

# A Connector's setting: the agent doesn't get it. Keep it short.
ui-setting-off = 关闭

# The Sandboxed Access level's name. Keep it short.
ui-access-sandboxed = 沙箱模式

# The Folder access Access level's name. Keep it short.
ui-access-folder-access = 文件夹访问

# The Home access Access level's name. Keep it short.
ui-access-home-access = 主目录访问

# The Full access Access level's name. Keep it short.
ui-access-full-access = 完全访问

# The Browser control Grant's name. Keep it short.
ui-grant-browser-control = 浏览器控制

# The Computer use Grant's name. Keep it short.
ui-grant-computer-use = 计算机操作

# A thinking level's name: Low. Keep it short.
ui-thinking-low = 低

# A thinking level's name: Medium. Keep it short.
ui-thinking-medium = 中

# A thinking level's name: High. Keep it short.
ui-thinking-high = 高

# A thinking level's name: Extra high. Keep it short.
ui-thinking-extra-high = 极高

# A thinking level's name: Max. Keep it short.
ui-thinking-max = 最高

## About's trade mark row.

# The row's label in About. Keep it short.
ui-trade-mark-label = 商标

# The row's value. $number is the mark's number in the EU register, $owner its owner's name. Name the EU, and never use the ® symbol.
ui-trade-mark-notice = Ensemblr 是 { $owner } 的欧盟注册商标（注册号 { $number }）。

# Why signing in to Claude Code failed. `claude auth login` is a command: keep it as it is.
# Its program, $program, is in none of the $directories directories searched.
ui-claude-sign-in-not-found = 在 { $directories } 个目录中未找到 { $program }。
# Its program, the file $program, couldn't be started. $detail is the system's own message.
ui-claude-sign-in-not-launched = 无法运行 { $program }：{ $detail }
# It ended with an exit code, having printed $said last.
ui-claude-sign-in-exited-saying = 登录未完成。请重试。 (claude auth login，退出代码 { $code }：{ $said })
# It ended with an exit code and printed nothing.
ui-claude-sign-in-exited = 登录未完成。请重试。 (claude auth login，退出代码 { $code })
# It was stopped, having printed $said last.
ui-claude-sign-in-stopped-saying = 登录未完成。请重试。 (claude auth login 已停止：{ $said })
# It was stopped and had printed nothing.
ui-claude-sign-in-stopped = 登录未完成。请重试。 (claude auth login 已停止)
# Nobody finished in the browser in time.
ui-claude-sign-in-timed-out = { $minutes } 分钟内未完成登录，已停止等待。
# Ensemblr can't tell how it ended. $detail is the system's own message.
ui-claude-sign-in-lost-track = 无法再获知登录状态：{ $detail }
