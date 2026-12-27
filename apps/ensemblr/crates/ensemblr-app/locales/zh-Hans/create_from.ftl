## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests. $forge is github, gitlab or other; GitLab calls them merge requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] 合并请求
   *[other] 拉取请求
}
# A tab's name. Case: branches.
create_from-tab-branches = 分支
# A tab's name. Case: issues.
create_from-tab-issues = 事项
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = 按标题、编号或作者搜索
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = 按名称搜索
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = 按议题 ID 或标题搜索
# The list while the daemon is asked.
create_from-loading = 正在加载…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] 没有匹配的合并请求。
   *[other] 没有匹配的拉取请求。
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] 没有打开的合并请求。
   *[other] 没有打开的拉取请求。
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = 没有匹配的分支。
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = 没有分支。
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = 此仓库中没有符合条件的待开始议题。
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = 此仓库中没有待开始的议题。
# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = 此项目没有 GitHub 或 GitLab 远程仓库，因此这里没有拉取请求或合并请求。
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = 所有 Linear 和 Kaneo 项目
create_from-issues-loading = 正在从“{ $machine }”加载议题…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = 无法连接到“{ $machine }”，因此无法加载其议题。重新连接后会自动加载。
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = 无法从“{ $machine }”加载议题。
# The button from an empty Issues list to the Issues view.
create_from-open-issues = 打开事项
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = 仓库
# The button that cuts a new branch.
create_from-create = 创建
# The button that takes a branch over, its pull request with it.
create_from-continue = 继续
# See [`CONTINUE`].
create_from-continue-tip = 直接在此分支上工作。其拉取请求或合并请求会保留在工作区中。
# The button that opens the Workspace that has the branch.
create_from-open = 打开
# The button that cuts a new branch from the row's tip.
create_from-new-branch = 新建分支
# See [`NEW_BRANCH`].
create_from-new-branch-tip = 从此分支的最新提交创建新分支。新分支将合并回此分支。
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = 来自派生仓库
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = 从此请求的提交创建你自己的分支。它会有自己的拉取请求或合并请求。
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = 要运行来自 { $repository } 的代码吗？
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = 要运行来自已删除或私有派生仓库的代码吗？
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $author } 的 { $request } 来自不属于你的仓库。在新工作区中，其设置脚本、代理和终端会运行这些代码，并可访问你的文件、登录状态和此仓库的密钥。Ensemblr 不会将其置于沙盒中。请先在请求页面阅读更改。此授权仅适用于提交 { $commit }。
# The question's button.
create_from-fork-ask-ok = 运行
# The chosen row's button while its Workspace is made.
create_from-creating = 正在创建…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = 重试
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = 此项目正在创建另一个工作区。请稍后重试。
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · 草稿
# A branch only the remote has.
create_from-remote = 远程
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = 新建工作区
# See [`NEW_WORKSPACE`].
create_from-create-from = 从其他来源创建工作区…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = 工作区归档
# See [`NEW_WORKSPACE`].
create_from-repository-settings = 仓库设置
# See [`NEW_WORKSPACE`].
create_from-delete-repository = 删除仓库…
# The delete dialog's title.
create_from-delete-title = 删除 { $project }？
# What deleting a Project with no live Workspace does.
create_from-delete-body = { $archived ->
    [0] Ensemblr 会移除仓库记录。文件夹 { $path } 及其所有内容会保留在磁盘上。
    *[other] Ensemblr 会移除仓库记录及其 { $archived } 个已归档的工作区。文件夹 { $path } 及其所有内容会保留在磁盘上。
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = 暂时无法删除 { $project }
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = 请先归档其余 { $live } 个工作区。仓库中没有未归档的工作区时才可删除。
create_from-delete-locked = 其中有 { $locked } 个已锁定的归档工作区。请先在历史记录中解锁或删除。
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr 会在克隆了该仓库的所有位置（{ $machines }）移除仓库记录。文件夹会保留在磁盘上。
       *[other] Ensemblr 会在克隆了该仓库的所有位置（{ $machines }）移除仓库记录，并删除其 { $archived } 个已归档的工作区。文件夹会保留在磁盘上。
    }
create_from-delete-unreachable = { $count ->
       *[other] 现在无法连接 { $machines }，那里的副本会保留，恢复连接后会重新出现在列表中。
    }
create_from-delete-kept = { $machine } 保留了该仓库。{ $reason }
create_from-delete-blocked-machines = { $live ->
       *[other] 请先归档 { $machines } 上的 { $live } 个工作区。仓库中没有未归档的工作区时才可删除。
    }
create_from-delete-locked-machines = { $locked ->
       *[other] { $machines } 上有 { $locked } 个已锁定的归档工作区。请先在历史记录中解锁或删除。
    }
# The delete dialog's red button.
create_from-delete = 删除仓库
