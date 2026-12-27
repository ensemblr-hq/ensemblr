## Create from…'s words, and the Project header menu's that open it and its neighbours.

# A tab's name. Case: pull-requests. $forge is github, gitlab or other; GitLab calls them merge requests.
create_from-tab-pull-requests = { $forge ->
    [gitlab] 병합 요청
   *[other] 풀 리퀘스트
}
# A tab's name. Case: branches.
create_from-tab-branches = 브랜치
# A tab's name. Case: issues.
create_from-tab-issues = 이슈
# What the search field says it searches, on `tab`. Case: pull-requests.
create_from-search-pull-requests = 제목, 번호 또는 작성자로 검색
# What the search field says it searches, on `tab`. Case: branches.
create_from-search-branches = 이름으로 검색
# What the search field says it searches, on `tab`. Case: issues.
create_from-search-issues = 이슈 ID 또는 제목으로 검색
# The list while the daemon is asked.
create_from-loading = 불러오는 중…
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests = { $forge ->
    [gitlab] 검색에 맞는 병합 요청이 없어요.
   *[other] 검색에 맞는 풀 리퀘스트가 없어요.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: pull-requests.
create_from-nothing-pull-requests-2 = { $forge ->
    [gitlab] 열린 병합 요청이 없어요.
   *[other] 열린 풀 리퀘스트가 없어요.
}
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches = 검색에 맞는 브랜치가 없어요.
# The list with nothing in it, on `tab`, with `typed` or not. Case: branches.
create_from-nothing-branches-2 = 브랜치가 없어요.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues = 이 저장소에서 조건에 맞는 시작 전 이슈가 없습니다.
# The list with nothing in it, on `tab`, with `typed` or not. Case: issues.
create_from-nothing-issues-2 = 이 저장소에 시작 전 이슈가 없습니다.
# The default choice in the Issues tab's Linear and Kaneo project filter.
create_from-all-projects = 모든 Linear 및 Kaneo 프로젝트
create_from-issues-loading = { $machine }에서 이슈를 불러오는 중…
# The Issues list with nothing in it because the repository's Machine can't be reached. $machine is its name.
create_from-issues-offline = { $machine }에 연결할 수 없어 이슈를 불러올 수 없습니다. 다시 연결되면 불러옵니다.
# The Issues list with nothing in it because $machine's issues couldn't be read.
create_from-issues-failed = { $machine }에서 이슈를 불러오지 못했습니다.
# The button from an empty Issues list to the Issues view.
create_from-open-issues = 이슈 열기
# The destination Machine picker's tooltip; the picker shows the Machine's name.
# The destination Project button's tooltip.
create_from-repository-tip = 저장소
# The button that cuts a new branch.
create_from-create = 생성
# The button that takes a branch over, its pull request with it.
create_from-continue = 계속
# See [`CONTINUE`].
create_from-continue-tip = 이 브랜치에서 바로 작업해요. 브랜치의 풀 리퀘스트나 병합 요청이 워크스페이스에 계속 연결돼요.
# The button that opens the Workspace that has the branch.
create_from-open = 열기
# The button that cuts a new branch from the row's tip.
create_from-new-branch = 새 브랜치
# See [`NEW_BRANCH`].
create_from-new-branch-tip = 이 브랜치의 최신 커밋에서 새 브랜치를 만들어요. 작업을 마치면 이 브랜치에 병합해요.
# A pull or merge request's tag when its head repository can't be named, after its author.
create_from-from-a-fork = 포크에서 가져옴
# A pull or merge request's tag: its author and the repository it comes from. $author is a login, $repository an owner/name or From a fork.
create_from-author-from = { $author } · { $repository }
# The row's Create button for a pull or merge request from another repository.
create_from-fork-tip = 이 요청의 커밋에서 내 브랜치를 만들어요. 그 브랜치에는 자체 풀 리퀘스트나 병합 요청이 생겨요.
# The question before running another repository's code. $repository is its owner/name.
create_from-fork-ask-title = { $repository }의 코드를 실행할까요?
# The same question when the repository can't be named.
create_from-fork-ask-title-gone = 삭제됐거나 비공개인 포크의 코드를 실행할까요?
# The question's words. $request is the pull or merge request, like #12 or !12. $author is its author's login. $commit is the short commit id.
create_from-fork-ask-body = { $author }의 { $request }은(는) 내 저장소가 아닌 곳에서 왔어요. 새 워크스페이스에서는 설정 스크립트, 에이전트, 터미널이 내 파일, 로그인 정보, 이 저장소의 시크릿에 접근할 수 있는 상태로 그 코드를 실행해요. Ensemblr는 샌드박스로 격리하지 않아요. 먼저 요청 페이지에서 변경 사항을 읽어 보세요. 커밋 { $commit }에만 적용돼요.
# The question's button.
create_from-fork-ask-ok = 실행
# The chosen row's button while its Workspace is made.
create_from-creating = 생성 중…
# The chosen row's button after its Workspace couldn't be made.
create_from-try-again = 다시 시도
# Why nothing was made: the Project makes one Workspace at a time.
create_from-one-at-a-time = 이 프로젝트에서 다른 워크스페이스를 만들고 있어요. 잠시 후 다시 시도해 주세요.
# A draft pull request's tag: its author and that it is a draft. $author is the author's login.
create_from-author-draft = { $author } · 초안
# A branch only the remote has.
create_from-remote = 원격
# The Project header menu's items, in Title Case as every menu is.
create_from-new-workspace = 새 워크스페이스
# See [`NEW_WORKSPACE`].
create_from-create-from = 기존 항목에서 워크스페이스 생성…
# See [`NEW_WORKSPACE`].
create_from-workspace-archive = 워크스페이스 보관함
# See [`NEW_WORKSPACE`].
create_from-repository-settings = 저장소 설정
# See [`NEW_WORKSPACE`].
create_from-delete-repository = 저장소 삭제…
# The delete dialog's title.
create_from-delete-title = { $project } 프로젝트를 삭제할까요?
# What deleting a Project with no live Workspace does.
create_from-delete-body =
    { $archived ->
    [0] Ensemblr에서 저장소를 제거해요. { $path } 폴더와 그 안의 파일은 디스크에 그대로 남아요.
    *[other] Ensemblr에서 저장소와 보관된 워크스페이스 { $archived }개를 제거해요. { $path } 폴더와 그 안의 파일은 디스크에 그대로 남아요.
    }
# The delete dialog's title while live Workspaces block it: it says what holds instead of asking what it can't do.
create_from-delete-blocked-title = 아직 { $project } 프로젝트를 삭제할 수 없어요
# Why a Project with live Workspaces can't be deleted yet.
create_from-delete-blocked = 먼저 워크스페이스 { $live }개를 보관해 주세요. 남은 워크스페이스가 없어야 Ensemblr에서 저장소를 삭제할 수 있어요.
create_from-delete-locked = 잠긴 보관 워크스페이스가 { $locked }개 있어요. 먼저 기록에서 잠금을 해제하거나 삭제해 주세요.
create_from-delete-body-machines = { $archived ->
        [0] Ensemblr가 저장소를 복제해 둔 모든 곳({ $machines })에서 제거해요. 폴더는 디스크에 그대로 남아요.
       *[other] Ensemblr가 저장소를 복제해 둔 모든 곳({ $machines })에서 제거하고 보관된 워크스페이스 { $archived }개를 삭제해요. 폴더는 디스크에 그대로 남아요.
    }
create_from-delete-unreachable = { $count ->
       *[other] 지금 연결할 수 없는 기기: { $machines }. 그곳의 사본은 남아 있고, 다시 연결되면 목록에 다시 나타나요.
    }
create_from-delete-kept = { $machine }에는 저장소가 남았어요. { $reason }
create_from-delete-blocked-machines = { $live ->
       *[other] 먼저 { $machines }에 있는 워크스페이스 { $live }개를 보관해 주세요. 남은 워크스페이스가 없어야 Ensemblr에서 저장소를 삭제할 수 있어요.
    }
create_from-delete-locked-machines = { $locked ->
       *[other] { $machines }에 잠긴 보관 워크스페이스가 { $locked }개 있어요. 먼저 기록에서 잠금을 해제하거나 삭제해 주세요.
    }
# The delete dialog's red button.
create_from-delete = 저장소 삭제

# The Pull requests tab of a Project with no GitHub or GitLab remote.
create_from-not-on-forge = 이 프로젝트에 GitHub 또는 GitLab 원격 저장소가 없어 풀 리퀘스트나 병합 요청을 표시할 수 없어요.
