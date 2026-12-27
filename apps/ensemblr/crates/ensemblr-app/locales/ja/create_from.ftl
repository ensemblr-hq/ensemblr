## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests. $forge is github, gitlab or other; GitLab calls them merge requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] マージリクエスト
   *[other] プルリクエスト
}
# A tab's name. Case: branches.
create_from-tab-branches = ブランチ
# A tab's name. Case: issues.
create_from-tab-issues = 課題
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = タイトル、番号、作成者で検索
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = 名前で検索
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = 課題 ID またはタイトルで検索
# The list while the daemon is asked.
create_from-loading = 読み込み中…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] 検索に一致するマージリクエストはありません。
   *[other] 検索に一致するプルリクエストはありません。
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] オープン中のマージリクエストはありません。
   *[other] オープン中のプルリクエストはありません。
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = 検索に一致するブランチはありません。
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = ブランチはありません。
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = このリポジトリには、条件に一致する未着手の課題がありません。
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = このリポジトリには未着手の課題がありません。
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = すべての Linear と Kaneo のプロジェクト
create_from-issues-loading = 「{ $machine }」の課題を読み込み中…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = 「{ $machine }」に接続できないため、課題を読み込めません。再接続すると読み込まれます。
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = 「{ $machine }」の課題を読み込めませんでした。
# The button from an empty Issues list to the Issues view.
create_from-open-issues = 課題を開く
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = リポジトリ
# The button that cuts a new branch.
create_from-create = 作成
# The button that takes a branch over, its pull request with it.
create_from-continue = 続行
# See [`CONTINUE`].
create_from-continue-tip = このブランチ自体で作業します。そのプルリクエストまたはマージリクエストはワークスペースに紐づいたままです。
# The button that opens the Workspace that has the branch.
create_from-open = 開く
# The button that cuts a new branch from the row's tip.
create_from-new-branch = 新規ブランチ
# See [`NEW_BRANCH`].
create_from-new-branch-tip = このブランチの最新コミットから新しいブランチを始めます。元のブランチへマージバックされます。
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = フォークから
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = このリクエストのコミットから自分のブランチを作成します。ブランチには専用のプルリクエストまたはマージリクエストができます。
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = { $repository } のコードを実行しますか?
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = 削除済みまたは非公開のフォークのコードを実行しますか?
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $author } さんの { $request } は、あなたのものではないリポジトリから来ています。新しいワークスペースでは、セットアップスクリプト、エージェント、ターミナルがそのコードを実行し、あなたのファイル、サインイン情報、このリポジトリのシークレットにアクセスできます。Ensemblr はサンドボックス化しません。先にリクエストのページで変更内容を確認してください。対象はコミット { $commit } だけです。
# The question's button.
create_from-fork-ask-ok = 実行する
# The chosen row's button while its Workspace is made.
create_from-creating = 作成中…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = 再試行
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = このプロジェクトでは別のワークスペースを作成中です。しばらくしてからもう一度お試しください。
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author }（ドラフト）

# A branch only the remote has.
create_from-remote = リモート
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = 新規ワークスペース
# See [`NEW_WORKSPACE`].
create_from-create-from = …からワークスペースを作成
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = ワークスペースのアーカイブ
# See [`NEW_WORKSPACE`].
create_from-repository-settings = リポジトリ設定
# See [`NEW_WORKSPACE`].
create_from-delete-repository = リポジトリを削除…
# The delete dialog's title.
create_from-delete-title = { $project } を削除しますか？
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr はこのリポジトリを登録から外します。フォルダ { $path } とその中身はディスクに残ります。
       *[other] Ensemblr はこのリポジトリと、アーカイブ済みの { $archived }個のワークスペースを登録から外します。フォルダ { $path } とその中身はディスクに残ります。
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = { $project } はまだ削除できません
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = { $live ->
       *[other] 先に { $live }個のワークスペースをアーカイブしてください。Ensemblr は、ワークスペースが残っていないリポジトリだけを削除します。
    }
create_from-delete-locked = { $locked ->
       *[other] このリポジトリにはロックされたアーカイブ済みワークスペースが { $locked }個あります。先に履歴でロックを解除するか削除してください。
    }
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr はクローンがあるすべての場所（{ $machines }）でこのリポジトリを登録から外します。フォルダはディスクに残ります。
       *[other] Ensemblr はクローンがあるすべての場所（{ $machines }）でこのリポジトリを登録から外し、アーカイブ済みの { $archived }個のワークスペースを削除します。フォルダはディスクに残ります。
    }
create_from-delete-unreachable = { $count ->
       *[other] { $machines } には接続できないため、そこにあるコピーは残り、接続できるようになると一覧に再び表示されます。
    }
create_from-delete-kept = { $machine } にはリポジトリが残りました。{ $reason }
create_from-delete-blocked-machines = { $live ->
       *[other] 先に { $machines } にある { $live }個のワークスペースをアーカイブしてください。Ensemblr は、ワークスペースが残っていないリポジトリだけを削除します。
    }
create_from-delete-locked-machines = { $locked ->
       *[other] このリポジトリには { $machines } にロックされたアーカイブ済みワークスペースが { $locked }個あります。先に履歴でロックを解除するか削除してください。
    }
# The delete dialog's red button.
create_from-delete = リポジトリを削除

# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = このプロジェクトには GitHub または GitLab のリモートがないため、ここにはプルリクエストもマージリクエストもありません。
