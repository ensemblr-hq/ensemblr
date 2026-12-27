## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests. $forge is github, gitlab or other; GitLab calls them merge requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] 合併請求
   *[other] 拉取請求
}
# A tab's name. Case: branches.
create_from-tab-branches = 分支
# A tab's name. Case: issues.
create_from-tab-issues = 議題
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = 依標題、編號或作者搜尋
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = 依名稱搜尋
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = 依議題 ID 或標題搜尋
# The list while the daemon is asked.
create_from-loading = 載入中…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] 沒有符合搜尋的合併請求。
   *[other] 沒有符合搜尋的拉取請求。
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] 沒有開啟中的合併請求。
   *[other] 沒有開啟中的拉取請求。
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = 沒有符合搜尋條件的分支。
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = 沒有分支。
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = 此儲存庫中沒有符合條件的待開始議題。
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = 此儲存庫中沒有待開始的議題。
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = 此專案沒有 GitHub 或 GitLab 遠端儲存庫，因此這裡沒有拉取請求或合併請求。
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = 所有 Linear 和 Kaneo 專案
create_from-issues-loading = 正在從「{ $machine }」載入議題…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = 無法連線到「{ $machine }」，因此無法載入其議題。重新連線後會自動載入。
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = 無法從「{ $machine }」載入議題。
# The button from an empty Issues list to the Issues view.
create_from-open-issues = 開啟議題
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = 儲存庫
# The button that cuts a new branch.
create_from-create = 建立
# The button that takes a branch over, its pull request with it.
create_from-continue = 繼續
# See [`CONTINUE`].
create_from-continue-tip = 直接在這個分支上工作。它的拉取請求或合併請求會保留在工作區中。
# The button that opens the Workspace that has the branch.
create_from-open = 開啟
# The button that cuts a new branch from the row's tip.
create_from-new-branch = 新分支
# See [`NEW_BRANCH`].
create_from-new-branch-tip = 從這個分支的最新提交建立新分支，之後會合併回這個分支。
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = 來自衍生儲存庫
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = 從這個請求的提交建立你自己的分支。它會有自己的拉取請求或合併請求。
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = 要執行來自 { $repository } 的程式碼嗎？
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = 要執行來自已刪除或私人 fork 的程式碼嗎？
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $author } 的 { $request } 來自不屬於你的儲存庫。在新工作區中，它的設定指令稿、代理和終端機會執行這些程式碼，並可存取你的檔案、登入狀態和這個儲存庫的機密。Ensemblr 不會把它放進沙箱。請先在請求頁面閱讀變更。此授權僅適用於提交 { $commit }。
# The question's button.
create_from-fork-ask-ok = 執行
# The chosen row's button while its Workspace is made.
create_from-creating = 正在建立…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = 重試
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = 此專案正在建立另一個工作區，請稍後重試。
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · 草稿
# A branch only the remote has.
create_from-remote = 遠端
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = 新增工作區
# See [`NEW_WORKSPACE`].
create_from-create-from = 從其他來源建立工作區…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = 已封存的工作區
# See [`NEW_WORKSPACE`].
create_from-repository-settings = 儲存庫設定
# See [`NEW_WORKSPACE`].
create_from-delete-repository = 刪除儲存庫…
# The delete dialog's title.
create_from-delete-title = 要刪除 { $project } 嗎？
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
        [0] Ensemblr 會移除儲存庫的記錄。資料夾 { $path } 及其內容會保留在磁碟上。
       *[other] Ensemblr 會移除儲存庫和其中 { $archived } 個已封存工作區的記錄。資料夾 { $path } 及其內容會保留在磁碟上。
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = 目前無法刪除 { $project }
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = 請先封存其 { $live } 個工作區。只有沒有剩餘工作區時，Ensemblr 才能刪除儲存庫。
create_from-delete-locked = 其中有 { $locked } 個已鎖定的封存工作區。請先在歷史記錄中解除鎖定或刪除。
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr 會在複製了此儲存庫的所有位置（{ $machines }）移除儲存庫的記錄。資料夾會保留在磁碟上。
       *[other] Ensemblr 會在複製了此儲存庫的所有位置（{ $machines }）移除儲存庫的記錄，並刪除其中 { $archived } 個已封存的工作區。資料夾會保留在磁碟上。
    }
create_from-delete-unreachable = { $count ->
       *[other] 現在無法連線至 { $machines }，那裡的副本會保留，恢復連線後會重新出現在清單中。
    }
create_from-delete-kept = { $machine } 保留了此儲存庫。{ $reason }
create_from-delete-blocked-machines = { $live ->
       *[other] 請先封存 { $machines } 上的 { $live } 個工作區。只有沒有剩餘工作區時，Ensemblr 才能刪除儲存庫。
    }
create_from-delete-locked-machines = { $locked ->
       *[other] { $machines } 上有 { $locked } 個已鎖定的封存工作區。請先在歷史記錄中解除鎖定或刪除。
    }
# The delete dialog's red button.
create_from-delete = 刪除儲存庫
