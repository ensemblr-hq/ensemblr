## Connectors: Settings' section, the Task's popover, a Project's and an Automation's list, and the Ensemblr Bridge.

# Settings' Connectors section, the line under its title.
connectors-intro = コネクタは、タスクにツールを提供します。許可されたコネクタは、どのアクセスレベルでも動作します。

# Settings, under the defaults' title: what the three settings do.
connectors-defaults-line = プロジェクト、オートメーション、タスク自身が別に選ばない限り、すべてのタスクに適用されます。

# Settings, before any Claude Code session has reported its servers.
connectors-empty = タスクが開始し、そのエージェントがコネクタを一覧にすると、ここに表示されます。

# Settings, on a computer without Claude Code.
connectors-no-claude-code = Claude Code 自体のコネクタと claude.ai のコネクタは、このコンピューターに Claude Code がインストールされていないため、ここではオフです。使うにはインストールしてください。

# Under a Program on this computer that isn't Off.
connectors-program-warning = あなたの権限でこのコンピューター上で実行されます。どのアクセスレベルのタスクも、これを通じてファイルにアクセスできます。

# Under a Connector that needs signing in. The command stays as it is.
connectors-sign-in = Claude Code で `/mcp` を使ってサインインしてください。

# Under a Codex app that needs signing in. The command stays as it is.
connectors-codex-sign-in = `codex login` で Codex にサインインしてください。

# Shown when Concierge's background service is older than the app.
connectors-unsupported = Concierge のバックグラウンドサービスが、このアプリより古いバージョンです。再起動すると、コネクタが表示されます。

# The row for every Connector a scope doesn't name.
connectors-others = その他のコネクタ

# The Task's Connectors popover, under the list. $agent is Claude Code or Codex.
connectors-task-note = コネクタを広げるだけの変更はターンの終了を待ちます。それ以外の変更では、このタスクの { $agent } がすぐに停止します。次のメッセージで再び開始します。

# The Automation editor's Connectors section.
connectors-automation-line = 各実行に適用されます。「その他のコネクタ」をオフにすると、実行に必要なものだけに制限できます。

# A Project's Connectors list, under its title.
connectors-project-line = タスク自身が別に選ばない限り、このプロジェクトのすべてのタスクに適用されます。変更は、各タスクのエージェントが次に起動したときに反映されます。

# Tooltip on the Allowed choice.
connectors-hint-allowed = エージェントが使用し、タスクの承認モードが適用されます

# Tooltip on the Ask first choice.
connectors-hint-ask-first = 自動モードでも、毎回先に確認します

# Tooltip on the Off choice.
connectors-hint-off = エージェントは使用できません

# Where a Connector comes from, quiet text on its row. $plugin is the plugin's name.
connectors-origin-plugin = { $plugin } プラグイン

# Under a Connector that didn't start.
connectors-couldnt-connect = 接続できませんでした。次のタスクで、Concierge が再試行します。

# A Connector's status, next to a dot.
connectors-status-connected = 接続済み

# A Connector's status, next to a dot.
connectors-status-needs-sign-in = サインインが必要

# A Connector's status, next to a dot.
connectors-status-didnt-start = 起動しませんでした

# A Connector's status, next to a dot.
connectors-status-starting = 起動中

# A Connector's status when the Codex app turned it off.
connectors-status-off-in-codex = Codex でオフ

# A Connector's status when Claude Code turned it off.
connectors-status-off-in-claude-code = Claude Code でオフ

# How many tools a Connector offers, on its row. $count is a number.
connectors-tools = { $count ->
    [0] ツールなし
   *[other] ツール{ $count }個
}

# Where a Program runs, on its row. $location is a command, shown in code.
connectors-location-runs = 実行：`{ $location }`

# Where an online service or app is, on its row. $location is a URL, shown in code.
connectors-location-at = 場所：`{ $location }`

# Tag on a tool that only reads.
connectors-hint-read-only = 読み取り専用

# Tag on a tool that can delete things.
connectors-hint-can-delete = 削除が可能

# How many Connectors a Task gets, in the Task's header button. $count is a number.
connectors-count = { $count ->
    [0] コネクタなし
   *[other] コネクタ{ $count }個
}

# The first choice of a Connector's setting picker.
connectors-default = デフォルト

# A Connector's picker button while it follows the default. $setting is Allowed, Ask first or Off.
connectors-default-shown = デフォルト · { $setting }

# Under the Default choice. $setting is Allowed, Ask first or Off.
connectors-default-detail = デフォルトに従う（現在は{ $setting }）

# The Other Connectors row, under its title.
connectors-others-line = 上で設定していないすべてのコネクタと、あとから追加されるコネクタです。

# Other Connectors' first choice.
connectors-follow-default = デフォルトに従う

# Under the first choice of Other Connectors.
connectors-follow-default-detail = この一覧がない場合と同じく、それぞれがデフォルトに従います

# Under the Off choice of Other Connectors.
connectors-off-others-detail = 上で設定したコネクタだけを使い、あとから追加されたものは使いません

# Title of a Project's Connectors dialog. $name is the Project's name.
connectors-project-title = 「{ $name }」のコネクタ

# Title of the Task header's Connectors popover.
connectors-task-title = このタスクのコネクタ

# Button in that popover; opens Settings. Keep it short.
connectors-defaults-button = デフォルト…

# Tooltip on that button.
connectors-defaults-tip = 設定のコネクタを開く

# Button that restarts Concierge's background service.
connectors-restart-service = サービスを再起動

# Tooltip on that button.
connectors-restart-service-tip = 実行中のタスクが終わってから、Concierge のバックグラウンドサービスを再起動します

## The Ensemblr Bridge Connector.

# The Bridge row, while it is Off.
connectors-ensemblr-off-unless = オンにしない限りオフです。

# The Bridge row, while it isn't Off.
connectors-ensemblr-warning = このコンピューター上の Ensemblr のエージェントを起動し、操作します。エージェントはサンドボックスなしで動作します。どのアクセスレベルのタスクも、これを通じてリポジトリを変更できます。

# Label of the Bridge Task picker.
connectors-ensemblr-bridge-label = Ensemblr からのメッセージの送り先

# Under the picker while a Task takes the messages.
connectors-ensemblr-bridge-hint = Ensemblr のエージェントからのメッセージは、そのエージェントのセッションツリーを開始した、または最後に操作したタスクに届きます。Bridge タスクは残りのメッセージだけを、空いているときに受け取り、次のターンを開始します。

# Under the Bridge Task picker while that Task's Ensemblr Connector is Off.
connectors-ensemblr-bridge-off = このタスクでは Ensemblr コネクタがオフのため、メッセージは届きません。オンにするまで、メッセージは Ensemblr の通知になります。

# Above the Composer while Ensemblr waits for the user to confirm a write.
connectors-ensemblr-confirming = Ensemblr が確認を求めています。Ensemblr を開いて答えてください。

# Under the picker while no Task takes the messages.
connectors-ensemblr-no-bridge-hint = Ensemblr のエージェントからのメッセージは、そのエージェントのセッションツリーを開始した、または最後に操作したタスクに届きます。Bridge タスクがない場合、誰も受け取らないメッセージは通知として Ensemblr に保存されます。

# The picker's choice of no Task.
connectors-ensemblr-none = なし

# Under that choice.
connectors-ensemblr-none-detail = どのタスクも受け取らないメッセージの受け皿だけをオフにします

# The picker's button for a Task this computer doesn't list.
connectors-ensemblr-unknown-task = ここに表示されないタスク

# Starts the notice when a pick is refused.
connectors-ensemblr-bridge-refused = Ensemblr からのメッセージの送り先を変更できませんでした

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-running = Ensemblr は実行中です

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-running = Ensemblr は実行されていません

# Status of the Ensemblr Bridge in Settings. $ensemblr and $concierge are version numbers.
connectors-ensemblr-version-mismatch = Ensemblr { $ensemblr } と Concierge { $concierge } のバージョンを一致させる必要があります。両方を更新してください。

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-not-answering = Ensemblr が応答しませんでした

# Status of the Ensemblr Bridge in Settings.
connectors-ensemblr-untrusted = 安全のため、Ensemblr はブロックされています

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-running = 実行中

# Status of the Ensemblr Connector in a Project's, Automation's or Task's list.
connectors-ensemblr-info-not-running = 実行されていません

## The composer's Ensemblr Bridge button and its menu.

# The menu's text under its title.
connectors-bridge-about = このタスクの Claude は、ここでリンクした Ensemblr プロジェクトに限り、Ensemblr のエージェントを起動して操作できます。

# The menu's setting label.
connectors-bridge-setting-label = このタスクの設定

# The menu, while the Task links Projects and the Bridge is Off.
connectors-bridge-off-with-links = このタスクでは Ensemblr ブリッジがオフのため、Claude はまだこれらにアクセスできません。

# The button's text beside the e: the first Project and how many more. $first is a name, $count a number.
connectors-bridge-label-more = { $first } +{ $count }

# The button's text while the Bridge is Off. $label is a name, or a name and a count.
connectors-bridge-label-off = { $label } · オフ

# Tooltip on the button when the Task links nothing. $no_links is the sentence about linking a Project.
connectors-bridge-tip-no-links = Ensemblr ブリッジ。{ $no_links }

# Tooltip while the Bridge is Off. $names lists Projects.
connectors-bridge-tip-off = このタスクでは Ensemblr ブリッジがオフです。{ $names } にアクセスするにはオンにしてください。

connectors-bridge-tip-pending = { $names }にリンクしています。

# Tooltip while Ensemblr isn't running. $word says how Ensemblr is; $names lists Projects.
connectors-bridge-tip-not-running = { $word }。Ensemblr が実行されると、このタスクは { $names } にアクセスできます。

# Tooltip while every call asks first. $names lists Projects.
connectors-bridge-tip-ask-first = このタスクの Claude は、Ensemblr を通じて { $names } で作業できます。その際は先に確認します。

# Tooltip while the Bridge is on. $names lists Projects.
connectors-bridge-tip-on = このタスクの Claude は、Ensemblr を通じて { $names } で作業できます。

# Two or three Project names. $first is a comma-separated list, $last the final name.
connectors-bridge-names-few = { $first }、{ $last }

# More than three Project names. $shown is a comma-separated list, $count the rest.
connectors-bridge-names-more = { $shown }、ほか{ $count }件

## Linking Ensemblr Projects to a Concierge Project or Task.

# Title of the Project screen's section.
connectors-links-section-title = Ensemblr プロジェクト

# Under that title.
connectors-links-project-line = このプロジェクトのすべてのタスクは、タスク自身がリンクしたものに加えて、これらの Ensemblr プロジェクトに Ensemblr ブリッジ経由でアクセスできます。

# Tag on a linked Project this computer doesn't have.
connectors-links-not-here = このコンピューターにはありません

# Tooltip on a Project linked by the Task's own Project.
connectors-links-from-project = このタスクのプロジェクトがリンクしています。変更はそちらで行ってください。

# Quiet tag on such a row. Keep it short.
connectors-links-from-project-note = プロジェクトから

# What a Task's row both it and its Project link says after its name.
connectors-links-both-note = タスクとプロジェクト

# Shown when nothing is linked.
connectors-links-no-links = 使うには、Ensemblr プロジェクトをリンクしてください。

# Shown when Ensemblr has no Projects.
connectors-links-no-projects = Ensemblr にはまだプロジェクトがありません。

# Shown while the list loads.
connectors-links-loading = Ensemblr のプロジェクトを読み込み中…

# Starts the notice when reading the list failed.
connectors-links-couldnt-read = Ensemblr のプロジェクトを読み込めませんでした

# Retry button after a failed read. Keep it short.
connectors-links-try-again = 再試行

# The tip of the button that reads Ensemblr's Projects again, to find one added since.
connectors-links-refresh = Ensemblr のプロジェクトを更新

# Starts the notice when a change was refused.
connectors-links-refused = リンクした Ensemblr プロジェクトを変更できませんでした

# Placeholder of the search field.
connectors-links-search = Ensemblr プロジェクトをリンク…

# Shown when a search finds nothing.
connectors-links-no-match = 一致する Ensemblr プロジェクトはほかにありません。

# Tooltip on a linked Project's remove button.
connectors-links-unlink = リンクを解除

# Screen reader label of that button. $name is the Project's name.
connectors-links-unlink-named = { $name } のリンクを解除

# The tip of the remove button on such a row.
connectors-links-unlink-own = タスクのリンクを削除します。プロジェクトのリンクは残ります。

# The accessible name of that button.
connectors-links-unlink-own-named = このタスクの { $name } へのリンクを削除

# Under the offered Projects when more match. $count is a number.
connectors-links-more = { $count ->
   *[other] ほか{ $count }件あります。入力して絞り込めます。
}

# Why no new link can be picked while Ensemblr and Concierge versions differ. $word says how Ensemblr is.
connectors-links-unavailable-mismatch = { $word }。解消すると、ほかのプロジェクトをリンクできます。

# Why no new link can be picked while Ensemblr is blocked. $word says how Ensemblr is.
connectors-links-unavailable-untrusted = { $word }。理由は設定に表示されます。

# Why no new link can be picked while Ensemblr is closed or silent. $word says how Ensemblr is.
connectors-links-unavailable-open-it = { $word }。Ensemblr を開くと、ほかのプロジェクトをリンクできます。

# A Connector's kind: a service reached over the internet. Keep it short.
connectors-kind-online-service = オンラインサービス

# A Connector's kind: an app installed on this computer. Keep it short.
connectors-kind-app-on-this-computer = このコンピューター上のアプリ

# A Connector's kind: a program that runs on this computer. Keep it short.
connectors-kind-program-on-this-computer = このコンピューター上のプログラム
