## Setup: the cards for Claude Code, Codex and Muse Code, installing and signing in, and Computer use's prompt and overlay.

# Status on a harness card: found, but Concierge has to restart to check it.
setup-status-found = 検出済み

# Status on a harness card.
setup-status-not-installed = 未インストール

# Setup status: the program is there, but too old to run a Task.
setup-status-too-old = 古すぎます

# Status on a harness card.
setup-status-not-signed-in = 未サインイン

# Status on a harness card.
setup-status-signed-in = サインイン済み

# Status on a harness card when the check couldn't tell.
setup-status-unknown = 不明

# Detail under the Found status.
setup-detail-checks-after-restart = Concierge の再起動後に確認します

# Detail on a harness card. $version is a version number such as 2.1.296.
setup-detail-version = バージョン { $version }

# The version of a program too old to run a Task, and the oldest one that can.
setup-detail-too-old = バージョン { $version } です。Concierge には { $oldest } 以降が必要です。

# Shown while an install runs. $harness is Claude Code, Codex or Muse Code.
setup-fix-installing = { $harness } をインストール中…

# Shown while an install brings a program that is too old up to date. $harness is Claude Code, Codex or Muse Code.
setup-fix-updating = { $harness } を更新中…

# Shown while signing in happens in the browser.
setup-fix-finish-signing-in = ブラウザでサインインを完了してください。

# Shown for a moment while a sign-in with a code asks for that code.
setup-fix-getting-code = サインイン用のコードを取得しています…

# Over the one-time code of a sign-in. The page opens with the button under it.
setup-fix-enter-code = ページでこのコードを入力してください：

# Button that opens the page that takes the code, in the browser.
setup-fix-open-page = ページを開く

# Headline when an install failed.
setup-fix-install-failed = インストールが完了しませんでした。

# Primary install button.
setup-fix-install = インストール

# Primary install button when the program is there but too old.
setup-fix-update = 更新

# Second install button. It says only how it differs from the first.
setup-fix-use-homebrew = Homebrew を使用

# Button, second choice beside Update for a Muse Code that Homebrew installed: runs the vendor's installer instead.
setup-fix-use-meta-installer = Meta のインストーラーを使用

# The same button for a Codex that Homebrew installed.
setup-fix-use-openai-installer = OpenAI のインストーラーを使用

# Under Claude Code's install button: whose installer runs and where it comes from.
setup-fix-says-install-claude-code = claude.ai から Anthropic のインストーラーを実行します

# Under Codex's install button.
setup-fix-says-install-codex = chatgpt.com から OpenAI のインストーラーを実行します

# Under Muse Code's install button.
setup-fix-says-install-muse = dev.meta.ai から Meta のインストーラーを実行します

# Tooltip of the Homebrew button. $cask is the cask it installs.
setup-fix-says-install-homebrew = Homebrew の { $cask } cask でインストールします

# Under a sign-in button. $harness is Claude Code or Codex.
setup-fix-says-sign-in-harness = ブラウザで { $harness } のサインインを開きます

# Under Muse Code's sign-in button.
setup-fix-says-sign-in-muse = Meta のページで入力するコードを表示します

# Where no install button is offered. $harness is Claude Code, Codex or Muse Code.
setup-fix-guide = { $harness } のインストール方法は複数あります。ガイドに従ってください。インストールが済むと、Concierge は続きを進めます。

# The same when the program is there but too old. $harness is its name.
setup-fix-guide-update = { $harness } をインストールしたときの方法で更新してください。方法はガイドにあります。更新が済むと、Concierge は続きを進めます。

# Button that opens the setup guide in the browser.
setup-fix-open-guide = セットアップガイドを開く

# Primary sign-in button.
setup-fix-sign-in = サインイン

# Second sign-in button for Claude Code.
setup-fix-use-console = Console アカウントを使用

# Tooltip on that button.
setup-fix-use-console-tip = サブスクリプションではなく、Anthropic Console アカウントを使用します

# Headline when signing in failed.
setup-fix-sign-in-failed = サインインが完了しませんでした。もう一度お試しください。

# Button that stops a running install.
setup-fix-stop = 停止

# Button that cancels a running sign-in.
setup-fix-cancel = キャンセル

# Button that closes the output of a run.
setup-fix-hide-details = 詳細を隠す

# Button that opens the output of a run.
setup-fix-show-details = 詳細を表示

# Under a sign-in that runs in the browser. The command shows below it.
setup-fix-browser-didnt-open = ブラウザが開きませんか？ 代わりにターミナルで次を実行してください：

# Over the command of a failed run.
setup-fix-or-run-in-terminal = またはターミナルで実行：

# Shown in an output box with no lines.
setup-fix-nothing-printed = まだ出力はありません。

# The keys that stop Computer use on Linux, before the desktop names its own. Shown inside a sentence.
setup-kill-switch-default-linux = 変更していなければ Ctrl+Alt+Shift+Esc

# The keys that stop Computer use on macOS. Shown inside a sentence.
# Same as English.
setup-kill-switch-default-macos = Control-Option-Shift-Escape

# Title of the Computer use consent prompt. $agent is Claude or Codex.
setup-computer-use-question = { $agent } にコンピューターの操作を許可しますか？

# Body of the consent prompt. $title is the Task's title, $agent is Claude or Codex.
setup-computer-use-body = 「{ $title }」がコンピューター操作を求めています。このターンが終わるまで、{ $agent } は画面を見て、アプリ上でポインタの移動、クリック、入力を行います。

# The overlay's line while Computer use runs. $agent is Claude or Codex, $title the Task's title.
setup-computer-use-overlay-line = { $agent } が「{ $title }」のためにコンピューターを使用中です

# Under the consent prompt. $kill_switch names the keys that stop it.
setup-computer-use-bar-note = 画面の上部に、操作中ずっとバーが表示されます。バーの停止ボタンか、{ $kill_switch } で終了できます。

# Button on the consent prompt.
setup-computer-use-deny = 許可しない

# Button on the consent prompt.
setup-computer-use-allow = このターンのみ許可

# Hint on the overlay. $kill_switch names the keys that stop it.
setup-computer-use-overlay-hint = 停止ボタンか、{ $kill_switch } で終了できます。

# Button on the overlay that stops Computer use. Keep it short.
setup-computer-use-stop = 停止
