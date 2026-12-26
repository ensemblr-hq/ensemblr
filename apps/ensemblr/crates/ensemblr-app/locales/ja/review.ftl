## Phase 10's words (Builder C): its commands' labels, its submenus, why a.

# File's submenu of pull request actions.
review-menu-pull-request = プルリクエスト / マージリクエスト

# File's submenu of Changes actions.
review-menu-changes = 変更

# Mark Viewed's item on a file already viewed.
review-mark-not-viewed = 未確認に戻す

# Keep Preview Tab Open's item in a row's menu, which opens that row.
review-keep-open = 開いたままにする

# The command that signs GitHub's CLI in, shown in the command chip wherever
# gh isn't signed in.
# Same as English.
review-gh-sign-in = gh auth login

# The menu item that runs the search files command.
review-label-search-files = ファイルへ移動…

# The menu item that runs the keep preview tab open command.
review-label-keep-preview-tab-open = プレビュータブを開いたままにする

# The menu item that runs the push branch command.
review-label-push-branch = ブランチをプッシュ

# The menu item that runs the commit and push command.
review-label-commit-and-push = コミットしてプッシュ

# The menu item that runs the create or update pr command.
review-label-create-or-update-pr = プルリクエストまたはマージリクエストを作成または更新…

# The menu item that runs the create draft pr command.
review-label-create-draft-pr = ドラフトのプルリクエストまたはマージリクエストを作成…

# The menu item that runs the create pr manually command. It is in the app's
# menus, where no Project is chosen, so it names no forge.
review-label-create-pr-manually = フォージでプルリクエストまたはマージリクエストを作成

# The menu item that runs the mark pr ready command.
review-label-mark-pr-ready = レビュー可能にする

# The menu item that runs the merge pr command.
review-label-merge-pr = マージ…

# The menu item that runs the resolve conflicts command.
review-label-resolve-conflicts = 競合を解消

# The menu item that runs the fix errors command.
review-label-fix-errors = 失敗したチェックを修正

# The menu item that runs the review changes command.
review-label-review-changes = 変更をレビュー

# The menu item that runs the refresh checks command.
review-label-refresh-checks = チェックを更新

# The menu item that runs the discard all uncommitted command.
review-label-discard-all-uncommitted = 未コミットの変更をすべて破棄…

# The menu item that runs the add all comments to chat command.
review-label-add-all-comments-to-chat = すべてのコメントをチャットに追加

# The menu item that runs the show agents command.
review-label-show-agents = エージェント

# The menu item that runs the show all files command.
review-label-show-all-files = すべてのファイル

# The menu item that runs the show changes command.
review-label-show-changes = 変更

# The menu item that runs the show checks command.
review-label-show-checks = チェック

# The menu item that runs the show uncommitted command.
review-label-show-uncommitted = 未コミットの変更

# The menu item that runs the toggle split command.
review-label-toggle-split = 差分を分割表示

# The menu item that runs the toggle wrap command.
review-label-toggle-wrap = 行を折り返す

# The menu item that runs the toggle hidden chars command.
review-label-toggle-hidden-chars = 非表示文字を表示

# The menu item that runs the toggle file mode command.
review-label-toggle-file-mode = ファイル全体を表示

# The menu item that runs the toggle markdown source command.
review-label-toggle-markdown-source = Markdown のソースを表示

# The menu item that runs the toggle viewed command.
review-label-toggle-viewed = 確認済みにする

# The menu item that runs the next change command.
review-label-next-change = 次の変更

# The menu item that runs the previous change command.
review-label-previous-change = 前の変更
review-label-next-file = 次の変更ファイル
review-label-previous-file = 前の変更ファイル

# The menu item that runs the add comment command.
review-label-add-comment = コメントを追加

# The menu item that runs the submit comment command.
review-label-submit-comment = コメントを投稿

# The menu item that runs the open diff command.
review-label-open-diff = 差分を開く

# The menu item that runs the open file command.
review-label-open-file = ファイルを開く

# The menu item that runs the attach to chat command.
review-label-attach-to-chat = チャットに添付

# The menu item that runs the attach diff to chat command.
review-label-attach-diff-to-chat = 差分をチャットに添付

# The menu item that runs the discard file command.
review-label-discard-file = 変更を破棄…

# The menu item that runs the copy path command.
review-label-copy-path = パスをコピー

# The menu item that runs the add comment to chat command.
review-label-add-comment-to-chat = チャットに追加

# The menu item that runs the resolve comment command.
review-label-resolve-comment = 解決

# The menu item that runs the reply to comment command.
review-label-reply-to-comment = 返信

# The menu item that runs the delete comment command.
review-label-delete-comment = コメントを削除

# Why a review command is disabled: the branch has no pull request.
review-reason-no-pull-request = このブランチにはまだプルリクエストもマージリクエストもありません。

# Why a review command is disabled: the branch already has an open pull request.
review-reason-pull-request-open = このブランチには、すでにオープンなプルリクエストまたはマージリクエストがあります。

# Why a review command is disabled: the pull request isn't a draft.
review-reason-not-draft = このプルリクエストまたはマージリクエストはドラフトではありません。

# Why a review command is disabled: the pull request is a draft.
review-reason-draft = このプルリクエストまたはマージリクエストはドラフトです。先にレビュー可能にしてください。

# Why a review command is disabled: the pull request is merged or closed.
review-reason-not-open = プルリクエストまたはマージリクエストはマージ済みかクローズされています。

# Why a review command is disabled: no check is failing.
review-reason-no-failing-checks = 失敗しているチェックはありません。

# Why a review command is disabled: the Workspace has no changes.
review-reason-no-changes = このワークスペースに変更はありません。

# A file's size under 1 KB. $value is the number of bytes.
# Same as English.
review-size-bytes = { $value } B

# A file's size in kilobytes. $value is a number with one decimal.
# Same as English.
review-size-kilobytes = { $value } KB

# A file's size in megabytes. $value is a number with one decimal.
# Same as English.
review-size-megabytes = { $value } MB

# How long ago something happened: under a minute.
review-ago-just-now = たった今

# How long ago something happened, in minutes. Keep it short.
review-ago-minutes = { $count } 分前

# How long ago something happened, in hours. Keep it short.
review-ago-hours = { $count } 時間前

# How long ago something happened: between one and two days.
review-ago-yesterday = 昨日

# How long ago something happened, in days.
review-ago-days = { $count ->
   *[other] { $count } 日前
}

# A toast: a path was refused. $why is the reason, one of the review-path-* messages.
review-failure-invalid-path = そのパスは使えません：{ $why }。

# A toast: the path is not a file. $path is the path.
review-failure-not-a-file = { $path } はファイルではありません。

# A toast: the path is not a folder. $path is the path.
review-failure-not-a-directory = { $path } はフォルダではありません。

# A toast: a file couldn't be read. $path is the path.
review-failure-file-unreadable = Ensemblr は { $path } を読み取れませんでした。

# A toast: the file changed under the open view.
review-failure-text-gone = そのファイルは変更されました。もう一度開いてください。

# A toast: the commit isn't on this branch.
review-failure-unknown-commit = そのコミットはこのブランチにありません。

# A toast: the comment no longer exists.
review-failure-unknown-comment = そのコメントはもうありません。

# A toast: the todo no longer exists.
review-failure-unknown-todo = その ToDo はもうありません。

# A toast: a comment with no text was submitted.
review-failure-empty-body = 先に内容を入力してください。

# A toast: a comment is too long. $max is the limit in characters.
review-failure-body-too-long = { $max }文字以内にしてください。

# A toast: too many comments at once. $max is the limit.
review-failure-too-many-comments = 一度に追加できるコメントは { $max }件までです。

# A toast: a comment's line is no longer in the file.
review-failure-line-out-of-range = その行は、もうファイルにありません。

# A toast: the files changed between the preview and the discard.
review-failure-discard-stale = 確認後にファイルが変更されました。破棄される内容をもう一度確認してください。

# A toast: the remote is on neither GitHub nor GitLab.
review-failure-not-github = Ensemblr はこのリモートを識別できません。認識可能なホストを使うか、gh の既定をこのリポジトリに設定してください。

# A notice: the forge's CLI isn't signed in. A command to run sits beside it. $forge is github (gh) or gitlab (glab); $host is the GitLab host, empty on GitHub.
review-failure-gh-not-authenticated = { $forge ->
    [gitlab] GitLab の CLI は { $host } にサインインしていません。ターミナルで次を実行してから、もう一度お試しください。
   *[other] GitHub の CLI にサインインしていません。ターミナルで次を実行してから、もう一度お試しください。
}

# A toast: the forge is limiting requests. $forge is github or gitlab.
review-failure-gh-rate-limited = { $forge ->
    [gitlab] GitLab がリクエストを制限しています。Ensemblr がまもなく再試行します。
   *[other] GitHub がリクエストを制限しています。Ensemblr がまもなく再試行します。
}

# A toast: the branch has no pull request. $forge is github, gitlab or other.
review-failure-no-pull-request = { $forge ->
    [gitlab] このブランチにはまだマージリクエストがありません。
   *[other] このブランチにはまだプルリクエストがありません。
}

# A toast: the pull request is a draft. $forge is github, gitlab or other.
review-failure-pull-request-is-draft = { $forge ->
    [gitlab] マージリクエストはドラフトです。先にレビュー可能にしてください。
   *[other] プルリクエストはドラフトです。先にレビュー可能にしてください。
}

# A toast: the pull request isn't open. $forge is github, gitlab or other.
review-failure-pull-request-not-open = { $forge ->
    [gitlab] マージリクエストはオープンではありません。
   *[other] プルリクエストはオープンではありません。
}

# A toast: new commits arrived after the merge summary was made.
review-failure-head-moved = 概要の作成後に新しいコミットが届いたため、何もマージされませんでした。もう一度ご確認ください。

# A toast: checks are failing or still running. $forge is github, gitlab or other: GitLab has no way to merge anyway.
review-failure-checks-block-merge = { $forge ->
    [gitlab] チェックが失敗しているか、まだ実行中です。
   *[other] チェックが失敗しているか、まだ実行中です。それでもマージするのは、意図している場合だけにしてください。
}

# A toast: the pull request conflicts with its base. $forge is github, gitlab or other.
review-failure-merge-conflicts = { $forge ->
    [gitlab] マージリクエストがターゲットと競合しています。先に競合を解消してください。
   *[other] プルリクエストがベースと競合しています。先に競合を解消してください。
}

# A toast: the branch has no upstream.
review-failure-no-upstream = ブランチにアップストリームがありません。プッシュ時に設定する機能をオンにするか、アップストリームを設定してください。

# A toast: there is nothing to push.
review-failure-nothing-to-push = プッシュする新しい内容はありません。

# A toast: a git command failed.
review-failure-git = Git が失敗しました。理由は Ensemblr のログにあります。

# A toast: GitHub's CLI failed.
review-failure-gh = GitHub の CLI が失敗しました。理由は Ensemblr のログにあります。

# Why a path was refused, after "That path won't do:": it is empty.
review-path-empty = 空です

# Why a path was refused: it starts at the root.
review-path-absolute = ルートから始まっています

# Why a path was refused: it contains . or .. segments.
review-path-relative = . または .. が含まれています

# Why a path was refused: it reaches into the .git folder.
review-path-git-dir = .git の中を指しています

# Why a path was refused: a part of it starts with a dash.
review-path-dash = 一部が - で始まっています

# Why a path was refused: it has a backslash or a NUL character.
review-path-character = バックスラッシュまたは NUL が含まれています

# Why a path was refused: it is too long.
review-path-too-long = 長すぎます

# Why the forge refused a merge: the branch rules. $forge is github or gitlab.
review-merge-refused-policy = { $forge ->
    [gitlab] GitLab のマージルールによりマージが拒否されました。
   *[other] GitHub のブランチルールによりマージが拒否されました。
}

# Why the forge refused a merge: the account's permissions. $forge is github or gitlab.
review-merge-refused-permissions = { $forge ->
    [gitlab] お使いの GitLab アカウントには、このマージリクエストをマージする権限がありません。
   *[other] お使いの GitHub アカウントには、このプルリクエストをマージする権限がありません。
}

# Why the forge refused a merge: the merge queue or train. $forge is github or gitlab.
review-merge-refused-queue = { $forge ->
    [gitlab] マージトレインがマージリクエストを拒否しました。
   *[other] マージキューがプルリクエストを拒否しました。
}

# Why the forge refused a merge: no known reason. $forge is github or gitlab.
review-merge-refused-other = { $forge ->
    [gitlab] GitLab がマージを拒否しました。理由は Ensemblr のログにあります。
   *[other] GitHub がマージを拒否しました。理由は Ensemblr のログにあります。
}

# Why the remote refused a push: it has commits this branch hasn't.
review-push-rejected-non-fast-forward = リモートに、このブランチにないコミットがあります。先にプルまたはリベースしてください。

# Why the remote refused a push: a hook.
review-push-rejected-hook = リモートのフックがプッシュを拒否しました。

# Why the remote refused a push: credentials.
review-push-rejected-auth = リモートが認証情報を受け付けませんでした。

# Why the remote refused a push: the branch is protected.
review-push-rejected-protected = このブランチはリモートで保護されています。

# Why the remote refused a push: no known reason.
review-push-rejected-other = リモートがプッシュを拒否しました。理由は Ensemblr のログにあります。

# The command that signs GitLab's CLI in to a host, shown in the command chip
# wherever glab isn't signed in. $host is the GitLab host, such as gitlab.com.
# Same as English.
review-glab-sign-in = glab auth login --hostname { $host }

# The command that signs GitLab's CLI in when the host isn't known.
# Same as English.
review-glab-sign-in-any = glab auth login

# The menu item that runs the open on forge command. It is in the app's menus,
# where no Project is chosen, so it names no forge.
review-label-open-on-forge = フォージで開く

# A toast: GitLab's CLI isn't installed or won't start.
review-failure-glab-unavailable = GitLab CLI（glab）がインストールされていないか、起動できません。

# A toast: GitLab's CLI failed.
review-failure-glab = GitLab CLI が失敗しました。理由は Ensemblr のログにあります。
