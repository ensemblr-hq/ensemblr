## The Fleet's words: the Settings section, "Add to My Fleet", Remove and what a Fleet route says when it fails.

fleet-section-title = フリート

# The note under the Fleet section's title.
fleet-section-note = フリート内のマシンは、ログインなしで互いの環境に接続でき、Linear、Kaneo、Infisical のアカウントとシークレットを共有します。各マシンは自分の鍵を保持します。

# Heading of the card describing this computer.
fleet-this-title = このマシン

# Status when this Machine is in no Fleet.
fleet-not-joined = フリートに参加していません

# Explains how to join a Fleet.
fleet-not-joined-body = SSH で接続している環境から「マイフリートに追加」で参加します。両方のマシンに鍵が作られ、互いのアドレスを認識します。

# Status when this Machine is in a Fleet.
fleet-in-fleet = フリートに参加中

# This Machine's key fingerprint, with its label. $fingerprint is the fingerprint.
fleet-fingerprint = フィンガープリント：{ $fingerprint }

# Heading of the listening choice.
fleet-listen-title = 待ち受け

# Listening choice: every network interface.
fleet-listen-all = すべてのインターフェース

# Listening choice: only chosen addresses.
fleet-listen-chosen = 選択したアドレス

# Listening choice: not listening.
fleet-listen-off = オフ

# Explains the "Every interface" choice.
fleet-listen-all-note = このマシンが接続しているどのネットワークからでも、フリート内の任意のマシンが接続できます。

# Explains the "Chosen addresses" choice.
fleet-listen-chosen-note = これらのアドレスだけがフリートの接続を受け付けます。

# Explains the "Off" choice.
fleet-listen-off-note = ほかのマシンはここに接続できません。このマシンからほかのマシンへは接続できます。

# Warning when "Chosen addresses" has no address ticked.
fleet-listen-none-chosen = アドレスが未選択です。1 つ以上選ばないと、何も待ち受けません。

# Label before the addresses this Machine listens on.
fleet-listening-on = 待ち受け中

# The disclosure that holds the port and the hostnames.
fleet-reach-title = ポートとホスト名

# Label of the port field.
fleet-port = ポート

# Error under the port field when the typed port is not a number from 1 to 65535.
fleet-port-problem = ポートには 1 から 65535 までの数値を指定してください。

# The port field while it is empty: the Channel picks one.
fleet-port-placeholder = 既定

# Heading of the hostnames list.
fleet-hostnames-title = ホスト名

# Explains what hostnames are for.
fleet-hostnames-note = アドレスが変わったとき、他のマシンが試せる名前です。DNS や tailnet の名前などを指定します。

# Example hostname in the empty hostname field; keep it as a plausible example name.
# Same as English.
fleet-hostname-placeholder = mac-studio.tailnet.ts.net

# Button that adds a typed hostname; keep it short.
fleet-hostname-add = 追加

# Tooltip of the button that removes a hostname.
fleet-hostname-remove-tip = このホスト名を削除

# Shown when no hostname was added.
fleet-hostnames-none = ホスト名は追加されていません。

# Heading of the list of Machines in the Fleet.
fleet-members-title = メンバー

# Shown when the Fleet has no other Machine.
fleet-members-none = 他のマシンはまだありません。

# Badge on the row that is this Machine; keep it short.
fleet-member-you = このマシン

# A member's status: it answers.
fleet-member-reachable = 接続可能

# A member's status: it doesn't answer.
fleet-member-unreachable = 接続不可

# A member's status while it is being checked.
fleet-member-checking = 確認中

# Which Machine added a member. $name is that Machine's name.
fleet-added-by = 追加元：{ $name }

# A member's ⋯ button: its tooltip.
fleet-more = その他の操作

# Button that adds an Environment's computer to My Fleet.
fleet-add-to-fleet = マイフリートに追加

# Note shown on a Mac before the first add.
fleet-add-mac-note = 初回は、macOS が受信接続を許可するか確認します。許可しないと、他のマシンはこのマシンに接続できません。

# Button label while adding; keep it short.
fleet-adding = 追加中

# Tooltip of "Add to My Fleet".
fleet-add-tip = 両方のマシンがフリートに参加し、それぞれ相手への接続方法を認識します。

# Headline when adding failed; a reason may follow.
fleet-add-failed = フリートに追加できませんでした。

# Toast after a Machine was removed.
fleet-removed-from-fleet = フリートから削除しました

# A member's status, and the reason a route fails, when the Fleet no longer admits it.
fleet-not-admitted = このフリートには、もう参加していません

# Toast when removing failed.
fleet-remove-failed = フリートから削除できませんでした。もう一度お試しください。

# Toast when saving a Fleet setting failed.
fleet-save-failed = 保存できませんでした。もう一度お試しください。

# Cancel button of the Remove dialog.
fleet-cancel = キャンセル

# Confirm button of the Remove dialog.
fleet-remove-ok = フリートから削除

# Menu item that adds to My Fleet.
fleet-menu-add = マイフリートに追加

# Menu item that opens the Remove dialog.
fleet-menu-remove = フリートから削除…

# Menu item that opens the Fleet section of Settings.
fleet-menu-settings = フリート…

# Route line of an entry reached through the Fleet.
fleet-route-fleet = フリート経由

# Route line of an entry with both routes. { $ssh } is the SSH route's text.
fleet-route-fleet-or-ssh = フリート経由、または { $ssh }

# Remove dialog title. { $name } is the Machine's name.
fleet-remove-title = { $name } をフリートから削除しますか？

# Remove dialog body. { $name } is the Machine's name.
fleet-remove-body = { $name } は、再び参加するまで、ここのどの環境にも接続できなくなります。

# Remove dialog, after the body, when the Machine holds something shared. "It" is the Machine.
fleet-remove-forgets = この削除を知るとすぐに、フリートで共有しているものを消去します。

# Remove dialog, last, when the Machine added others. { $added } is a comma-separated list of names.
fleet-remove-added = このマシンが追加した { $added } はそのまま残り、フリートにも引き続き数えられます。

# Why "Add to My Fleet" failed; this computer has no keyring that can keep the key. { $machine } is the Machine's name.
fleet-add-no-keyring-here = { $machine } には、フリートの鍵を保管できるキーリングがありません。設定の「連携」を開いて { $choice } を選び、もう一度追加してください。

# Why "Add to My Fleet" failed on another computer. { $machine } is its name; keep the command as is.
fleet-add-no-keyring-there = { $machine } には、フリートの鍵を保管できるキーリングがありません。{ $machine } で `ensemblr secrets use-file-store` を実行してから、もう一度追加してください。

# The headline of a failed add, then the reason. { $reason } is a sentence.
fleet-add-failed-reason = フリートに追加できませんでした。{ $reason }

# A Fleet route failed: this Machine is in no Fleet.
fleet-tunnel-not-joined = このマシンはまだフリートに参加していません。

# A Fleet route failed: no address answered. { $name } is the Machine, { $tried } the addresses tried.
fleet-tunnel-unreachable = { $name } の { $tried } から応答がありませんでした。

# A Fleet route failed: the other side runs another Fleet version. { $name } is the Machine, { $theirs } and { $ours } version numbers.
fleet-tunnel-version-theirs = { $name } は更新が必要です。相手のフリートのバージョンは { $theirs }、こちらは { $ours } です。

# Same, when this Machine is the older one.
fleet-tunnel-version-ours = このマシンは更新が必要です。相手のフリートのバージョンは { $theirs }、こちらは { $ours } です。

# A Fleet route failed: the other Machine took too long. { $name } is the Machine.
fleet-tunnel-timeout = { $name } の応答に時間がかかりすぎました。

# Remove dialog, the heading of what to do if the Machine is lost. { $name } is the Machine's name.
fleet-remove-lost = { $name } を紛失した場合

# Under that heading. "It" is the Machine; the steps are the rows below.
fleet-remove-lost-line = 控えが残ります。次の手順で使えなくできます。

# The step for every Linear account, beside their names.
fleet-remove-lost-linear = 接続を解除してから、もう一度接続します。

# The step for every Kaneo account.
fleet-remove-lost-kaneo = Kaneo で API キーを差し替えるか、セッションを終了します。

# The step for every Infisical Machine Identity.
fleet-remove-lost-infisical = Infisical でクライアントシークレットを差し替えます。

# The shared Secret rows, counted: a row's name, its step under it.
fleet-remove-lost-rows = { $count ->
       *[other] 共有シークレット { $count } 件
    }

# The step for the { $count } shared Secret rows.
fleet-remove-lost-rows-step = { $count ->
       *[other] 発行元で値を差し替えます。
    }

fleet-shared-notice = フリートで Linear、Kaneo、Infisical のアカウントとシークレットを共有するようになりました。マシン間で異なっていた項目は各マシンに残り、「このマシンのみ」と表示されます。
