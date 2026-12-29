## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = 追加

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = 外す

# The Linear section when nothing is linked.
issue-links-everything-linear = バックログには Linear の全課題が表示されます。自動着手の対象はありません。

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = バックログには Kaneo の全課題が表示されます。自動着手の対象はありません。

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = Linear アカウントが接続されていません。

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = Kaneo アカウントが接続されていません。

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = このリポジトリを使う全員で共有する `settings.toml` の内容です。ここで変更すると自分専用の { $tracker } リストが作られ、ファイルはそのまま残ります。

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = すべてのマシンで使う独自リストです。`settings.toml` は使われません。

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = settings.toml を使う

# Under a link that no connected account has any more.
issue-links-missing = ここで接続中のアカウントには見つかりません。ここから課題は入りません。

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = プロジェクト · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = チーム · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = プロジェクト

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = チーム

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · { $teams } のみ

issue-links-count = { $count } 件のリンク

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = 不明なプロジェクト

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = 不明なチーム

# The dialog's search field for Linear.
issue-links-search-linear = Linear のチームとプロジェクトを検索

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Kaneo のプロジェクトを検索

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = 検索に一致するものはありません。

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = 追加できる Linear のチームやプロジェクトはありません。

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = 追加できる Kaneo のプロジェクトはありません。

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = { $account } を読み取れませんでした: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = 「{ settings-pane-integrations }」で再接続してください。

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Linear のプロジェクトは最初の 250 件のみ表示しています。

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = このリポジトリ用に選んだ内容を読み取れないため、ここには課題が入りません。

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = 複数の Kaneo プロジェクトがこのキーを使っているため、ここから課題は入りません。目的のプロジェクトを追加してください。

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Linear のチームかプロジェクトを追加

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Kaneo プロジェクトを追加

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Linear に settings.toml を使う

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Kaneo に settings.toml を使う

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = { $name } を外す

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = { $name }（{ $about }）を外す

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }、{ $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }、{ $about }、追加済み

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = このクローン専用の独自リストです。`settings.toml` は使われません。

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = 共有

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = { $tracker } のリンクを共有
issue-links-over-file-here = このマシンの独自リストです。`settings.toml` は使われません。
issue-links-remove-last-title = 最後のリンクを外しますか？
issue-links-remove-last-body = バックログには { $tracker } のすべての課題が表示され、自動着手は { $tracker } から何も取得しなくなります。
issue-links-open-automations = オートメーションを開く
issue-links-stopped = { $count ->
       *[other] 課題のリンクが変わったため、{ $names } を停止しました。
    }
issue-links-share-tip = このリポジトリのすべてのクローンでこのリンクを使います。git リモートができる前に選ばれたものです。
issue-links-file-at = このページが読み込むのは `{ $path }` にあるファイルで、ワークスペースのものではありません。
