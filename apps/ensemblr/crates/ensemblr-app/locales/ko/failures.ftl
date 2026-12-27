## What each daemon failure code says to the user, in a toast or beside the
## control that failed. One message per code.

# What a code a group doesn't expect says; it never shows while the codes are sorted right.
failures-any = Ensemblr 데몬이 요청을 거부했어요.

# Toast: the connection to Ensemblr's own daemon dropped.
failures-lost-daemon = Ensemblr와 데몬의 연결이 끊겼어요. 다시 연결 중이니 잠시 후 다시 시도해 주세요.
# Toast: a request to another computer could not be routed. "Its entry in the sidebar" is that computer's row.
failures-unroutable = Ensemblr가 해당 기기에 연결하지 못했어요. 사이드바의 해당 기기 항목에서 원인을 확인할 수 있어요.
# Toast: the running daemon's version differs from the app's.
failures-incompatible = 실행 중인 데몬의 버전이 달라요. Ensemblr를 종료하고 데몬을 중지하면 맞는 버전이 시작돼요.
# Toast: an agent's process started Ensemblr, which turns it away from the daemon's socket.
failures-agent-process = 에이전트가 Ensemblr를 시작했습니다. 에이전트는 소켓이 아니라 제어 도구를 통해 Ensemblr에 접근합니다.
# Toast: the daemon could not be started.
failures-daemon-start = Ensemblr가 데몬을 시작하지 못했어요. 데몬 로그를 확인해 주세요.

# Toast: the Harness refused a request.
failures-refused = 하네스가 요청을 거부했어요.
failures-command-unavailable = 이 세션에서 하네스가 Ensemblr의 { $command } 명령을 불러오지 않아서 메시지를 보내지 않았어요.
# Toast: a background run's output was cleaned up.
failures-background-run-gone = 이 실행의 출력을 더 이상 볼 수 없어요.
# Toast: clearing a Goal needs the turn to stop first, and it did not in time.
failures-goal-clear-timed-out = 중단한 턴이 제시간에 끝나지 않아 목표를 지우지 못했어요.

# Toast: why a read of a file on another computer was refused.
failures-blob-not-found = 해당 파일이 더 이상 없어요.
failures-blob-outside-reach = Ensemblr가 해당 파일을 열 수 없어요.
failures-blob-changed = 읽는 중에 파일이 변경됐어요. 다시 시도해 주세요.
failures-blob-too-large = 여기서 열기에는 파일이 너무 커요.

# Toast: why an upload to another computer was refused. $max is the limit in megabytes.
failures-upload-too-large = 첨부 파일의 최대 크기인 { $max } MB를 초과했어요.
failures-upload-unknown = 업로드 정보가 사라졌어요. 파일을 다시 첨부해 주세요.
failures-upload-garbled = 파일이 온전히 전송되지 않았어요. 다시 첨부해 주세요.
failures-upload-disk = 다른 기기에서 파일을 저장하지 못했어요.

# Toast: why a folder on another computer couldn't be listed.
failures-folder-not-found = 해당 위치에 폴더가 없어요.
failures-folder-not-a-folder = 폴더가 아니에요.
failures-folder-denied = Ensemblr가 해당 폴더를 읽을 수 없어요.

# Why the one-time move from Ensemblr 0.2 was refused.
failures-cutover-wrong-channel = 설치된 Ensemblr에서만 이 작업을 할 수 있습니다.
failures-cutover-legacy-running = Ensemblr 0.2를 종료한 뒤 다시 확인하세요.
failures-cutover-stale-plan = 검토한 뒤 Ensemblr 0.2의 파일이 변경되었습니다. 계획을 적용하기 전에 다시 확인하세요.
failures-cutover-unsafe-source = Ensemblr 0.2 폴더의 경로가 안전하지 않습니다. 다른 폴더를 선택하세요.
failures-cutover-scan = Ensemblr가 0.2 설치를 확인하지 못했습니다. 데몬 로그에서 원인을 확인할 수 있습니다.
failures-cutover-apply = Ensemblr가 항목 추가를 마치지 못했습니다. 0.2 파일은 원래 위치에 있습니다. 자세한 내용은 데몬 로그를 확인하세요.

# Toast: a request the daemon couldn't take.
failures-request-invalid = Ensemblr 데몬이 요청을 받지 않았어요. 앱과 데몬을 함께 업데이트해 주세요.
failures-internal = 데몬에서 오류가 발생했어요. 데몬 로그에서 자세한 내용을 확인할 수 있어요.
failures-unknown-project = 해당 프로젝트가 더 이상 없어요.
failures-unknown-workspace = 해당 워크스페이스가 더 이상 없어요.
failures-workspace-busy = 해당 워크스페이스에서 다른 작업이 진행 중이에요. 끝난 뒤 다시 시도해 주세요.
failures-no-live-workspace = 해당 워크스페이스에 워크트리가 없어요.
failures-already-archived = 해당 워크스페이스는 이미 보관됐어요.
failures-not-archived = 해당 워크스페이스는 보관 상태가 아니에요.
failures-not-merged = 해당 워크스페이스의 풀 리퀘스트나 병합 요청이 병합되지 않아 이어서 작업할 수 없어요.
# Toast: $files names up to three files, then how many more.
failures-uncommitted-overwrite = 계속하면 { $files }에 커밋하지 않은 변경 사항을 덮어쓰게 돼요. 먼저 변경 사항을 커밋하거나 폐기해 주세요.
failures-capture-failed = 워크스페이스의 작업을 보관하지 못해 아무것도 제거하지 않았어요.
failures-project-has-locked-workspaces = 프로젝트에 잠긴 보관 워크스페이스가 { $count }개 남아 있어요.
failures-workspace-locked = 이 보관 워크스페이스는 잠겨 있어요.
failures-project-has-workspaces = 프로젝트에 활성 워크스페이스 { $count }개가 남아 있어요.

# Part of a sentence naming changed files, when none are known.
failures-files-none = 일부 파일
# Two or three files: $first is the comma-joined leading files, $last the final one.
failures-files-and = { $first } 및 { $last }
# More files than are named: $shown is the comma-joined files, $rest how many more.
failures-files-more = { $shown } 외 { $rest }개

# Toast: a place on disk that doesn't suit. $path is a path.
failures-not-a-repository = { $path } 경로는 Git 저장소가 아니에요.
failures-not-repository-root = 체크아웃의 루트인 { $root } 경로를 열어 주세요.
failures-path-exists = { $path } 경로가 이미 있어요.
failures-settings-unparseable = { $path } 파일을 해석할 수 없어요.
failures-forbidden-place = { $path } 경로는 Ensemblr 0.2 또는 Concierge에서 사용하고 있어요.

failures-git-failed = Git 명령이 실패했어요. 데몬 로그에서 출력을 볼 수 있어요.
failures-branch-not-found = { $branch } 브랜치가 없어요.
failures-branch-checked-out-workspace = { $branch } 브랜치는 다른 워크스페이스에 체크아웃되어 있어요.
failures-branch-checked-out-root = { $branch } 브랜치는 프로젝트 자체 폴더에 체크아웃되어 있어요. 그 폴더에서 다른 브랜치로 전환하거나 이 브랜치에서 새 브랜치를 만들어 주세요.
failures-branch-checked-out-elsewhere = { $branch } 브랜치가 { $path } 경로에 체크아웃되어 있어요. 해당 폴더에서 브랜치를 바꾸거나 워크트리를 제거하거나 이 브랜치에서 새 브랜치를 만들어 주세요.
failures-branch-exists = { $branch } 브랜치가 이미 있어요.
failures-branch-pinned = { $branch } 브랜치는 이 워크스페이스에서 만든 것이 아니어서 이름을 유지해요.
failures-invalid-branch-name = { $branch } 브랜치 이름이 올바르지 않아요.
failures-base-branch-missing = 이 프로젝트에는 시작할 기준 브랜치가 없어요.
failures-pull-request-not-found = #{ $number } 풀 리퀘스트 또는 병합 요청을 찾을 수 없어요.
failures-fork-asks = 이 요청은 내 저장소가 아닌 곳에서 왔어요. Ensemblr는 그 코드를 실행하기 전에 확인해요.
failures-issue-not-found = #{ $number } 이슈를 찾을 수 없어요.
failures-issue-not-open = 이 저장소에서 #{ $number } 이슈는 더 이상 담당자 없이 열려 있지 않아요.
failures-not-nameable = 사용자가 지정한 워크스페이스 이름은 에이전트가 변경하지 않아요.

# Toast: why a name was refused.
failures-name-empty = 이름을 비워 둘 수 없어요.
failures-name-too-long = 이름은 64자까지 쓸 수 있어요.
failures-name-leading-dot = 이름을 점으로 시작할 수 없어요.
failures-name-disallowed = 이름에는 문자, 숫자, 공백, 점, 하이픈, 밑줄만 쓸 수 있어요.

# Toast: agents and their chats.
failures-chat-closed = 해당 채팅은 닫혔어요.
# $model is a model name.
failures-unknown-model = { $model } 모델을 실행하는 에이전트가 없어요.
# $harness is a Harness's name.
failures-harness-unavailable = { $harness } 하네스를 사용할 수 없어요.
failures-chat-not-running = 해당 채팅이 실행 중이 아니에요.
failures-model-on-other-harness = { $model } 모델은 { $harness }에서 실행돼요.
failures-branch-unsupported = { $harness } 하네스는 채팅을 분기할 수 없어요.
failures-branch-point-missing = 분기할 프롬프트가 해당 위치에 없어요.
failures-harness-timed-out = { $harness } 하네스가 제시간에 응답하지 않았어요. 다시 시도해 주세요.
failures-no-reset-waiting = 사용량 제한이 언제 해제될지 알 수 없어요.
failures-update-in-progress = Ensemblr에서 업데이트를 설치하고 있어요. 잠시 후 메시지를 다시 보내세요.
failures-turn-running = 에이전트의 턴이 끝날 때까지 기다려 주세요.
failures-unknown-prompt = 이미 응답한 질문이에요.
failures-invalid-reply = 답변이 질문에 맞지 않아요.

# The composer's strip when a Harness refused a change to a Session setting, with the value asked for.
failures-change-refused-value = { $harness } 하네스가 { $setting ->
    [model] 모델을
   *[thinking] 사고 수준을
    } { $value }(으)로 바꾸지 못했어요.
# The same, when the value isn't known.
failures-change-refused = { $harness } 하네스가 { $setting ->
    [model] 모델
   *[thinking] 사고 수준
    } 변경을 적용하지 못했어요.

# Toast: git, GitHub, branches and names.
# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-unavailable = { $forge ->
    [gitlab] GitLab CLI인 glab이 설치되어 있지 않거나 로그인되지 않았어요.
   *[other] GitHub CLI인 gh가 설치되어 있지 않거나 로그인되지 않았어요.
}

# $forge is the forge whose CLI failed: github, gitlab or other.
failures-forge-cli-failed = { $forge ->
    [gitlab] GitLab CLI가 실패했어요. glab auth status를 실행해 원인을 확인해 주세요.
   *[other] GitHub CLI가 실패했어요. gh auth status를 실행해 원인을 확인해 주세요.
}

failures-move-moving = 이 Workspace는 이동 중입니다.
failures-move-refused = Workspace를 이동할 수 없었습니다.
failures-fleet-not-joined = 이 컴퓨터는 Fleet에 속해 있지 않습니다.
failures-fleet-keyring = 이 컴퓨터의 키링이 Fleet 키를 보관할 수 없습니다.
failures-fleet-unknown-member = Fleet에 그런 구성원이 없습니다.
