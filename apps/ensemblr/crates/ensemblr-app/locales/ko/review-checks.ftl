## The Checks tab's words: the pull request and its pill, the sections.

# The repository isn't on GitHub: the Checks tab's first line.
review-checks-not-github = GitHub 저장소가 아니어서 추적할 풀 리퀘스트가 없어요

# The tab is on its way.
review-checks-loading = GitHub에 요청 중…

# The title field.
review-checks-title-placeholder = 제목

# The description field.
review-checks-body-placeholder = 설명

# The buttons.
review-checks-create-pr = 풀 리퀘스트 만들기

# The open pull request, with the editor's words.
review-checks-update-pr = 풀 리퀘스트 업데이트

# Out of draft.
review-checks-mark-ready = 검토 준비 완료로 표시

# The merge dialog.
review-checks-merge = 병합

# The failing checks, to the agent: the band says they fail beside it.
review-checks-fix = 해결

# The conflicts, to the agent.
review-checks-resolve = 충돌 해결

# Ask GitHub now.
review-checks-refresh = 새로고침

review-checks-edit-pr = 제목 및 설명 편집

# The pull request on GitHub, as a tooltip and as a menu row.
review-checks-open-on-github = GitHub에서 열기
# The pull request's tooltip: its state, then the way to GitHub. $state is the state in words.
review-checks-state-open-on-github = { $state } · GitHub에서 열기

# The status band's menu of the actions its button doesn't show.
review-checks-more-actions = 더 보기

# The band's button and its menu's row for Update pull request.
review-checks-short-update-pr = 풀 리퀘스트 업데이트

# The spinner in the action's place while the Workspace's agents work.
review-checks-agents-working = 에이전트 작업이 끝나면 병합해요

# A merged PR's first action (ADR 0156).
review-checks-continue = 계속

# Continue, in its tooltip.
review-checks-continue-tip = 업데이트된 기준 브랜치에서 새로 분기해 여기서 작업을 계속해요

# The comments, to the chat.
review-checks-add-all = 모두 채팅에 추가

# Push.
review-checks-push = 푸시

# Commit and push.
review-checks-commit-push = 커밋 후 푸시

# The deployment preview.
review-checks-preview = 미리보기

# The preview's link.
review-checks-open-preview = 미리보기 열기

# The new todo's field.
review-checks-todo-placeholder = 할 일 추가

# A todo's toggle, while it isn't done.
review-checks-todo-done = 완료로 표시

# A todo's toggle, once it is done.
review-checks-todo-undone = 미완료로 표시

# A todo's remove button.
review-checks-remove-todo = 제거

# An outdated comment's pill.
review-checks-outdated = 오래됨

# A resolved thread's pill.
review-checks-resolved = 해결됨

# A pull request's pill: draft.
review-checks-pill-draft = 초안

# A pull request's pill: open.
review-checks-pill-open = 열림

# A pull request's pill: checking.
review-checks-pill-checking = 검사 실행 중

# A pull request's pill: failing.
review-checks-pill-failing = 검사 실패

# A pull request's pill: conflicting.
review-checks-pill-conflicting = 충돌

# A pull request's pill: ready.
review-checks-pill-ready = 병합 가능

# A pull request's pill: merged.
review-checks-pill-merged = 병합됨

# A pull request's pill: closed.
review-checks-pill-closed = 닫힘

# The band's words over what is left: uncommitted.
review-checks-band-uncommitted = 커밋하지 않은 변경 사항

# The band's words over what is left: unpushed.
review-checks-band-unpushed = 푸시하지 않은 변경 사항

# The band's words over what is left: conflicts.
review-checks-band-conflicts = 충돌

# A Checks section's heading: checks.
review-checks-section-checks = 검사

# A Checks section's heading: comments.
review-checks-section-comments = 댓글

# A Checks section's heading: todos.
review-checks-section-todos = 내 할 일

# A Checks section's heading: branch.
review-checks-section-branch = Git 상태

# A Checks section's heading: conflicts.
review-checks-section-conflicts = 충돌

# What an empty Checks section says: checks.
review-checks-empty-checks = GitHub에서 이 풀 리퀘스트의 검사를 보고하지 않았어요.

# What an empty Checks section says: comments.
review-checks-empty-comments = 아직 댓글이 없어요. 변경 내용에서 줄 번호를 클릭해 댓글을 남기세요.

# What an empty Checks section says: todos.
review-checks-empty-todos = 할 일이 없어요.

# What an empty Checks section says: conflicts.
review-checks-empty-conflicts = 충돌이 없어요.

# A check's state in words: pass.
review-checks-state-pass = 통과

# A check's state in words: fail.
review-checks-state-fail = 실패

# A check's state in words: pending.
review-checks-state-pending = 실행 중

# A check's state in words: skipped.
review-checks-state-skipped = 건너뜀

# A check's state in words: cancelled.
review-checks-state-cancelled = 취소됨

# The Checks tally, one part: how many checks fail. Parts are joined with ' · '.
review-checks-tally-failing = { $count }개 실패

# The Checks tally, one part: how many checks are running.
review-checks-tally-running = { $count }개 실행 중

# The Checks tally, one part: how many checks passed.
review-checks-tally-passed = { $count }개 통과

# The Checks tally, one part: how many checks were skipped.
review-checks-tally-skipped = { $count }개 건너뜀

# A check row's accessible name. $name is the check, $state its state in words.
# Same as English.
review-checks-check-label = { $name }: { $state }

# The pull request's branches line. $number is the pull request number, $head and $base are branch names.
# Same as English.
review-checks-branches = #{ $number } · { $head } → { $base }

# The Checks tab when GitHub couldn't be asked: gh isn't installed. $since says since when, such as '4 min ago'.
review-checks-refresh-failed-unavailable = GitHub CLI인 gh가 설치되지 않았거나 시작할 수 없어 GitHub에 요청할 수 없어요. 최초 실패: { $since }. 표시된 정보가 최신이 아닐 수 있어요.

# The Checks tab when GitHub couldn't be asked: gh isn't signed in. $since says since when.
review-checks-refresh-failed-not-authenticated = gh에 로그인하지 않아 GitHub에 요청할 수 없어요. 아래 명령을 실행하세요. 최초 실패: { $since }. 표시된 정보가 최신이 아닐 수 있어요.

# The Checks tab when GitHub couldn't be asked: rate limited. $since says since when.
review-checks-refresh-failed-rate-limited = GitHub에서 요청을 제한하고 있어요. 최초 실패: { $since }. 표시된 정보가 최신이 아닐 수 있어요.

# The Checks tab when GitHub couldn't be asked: gh failed. $since says since when.
review-checks-refresh-failed-failed = gh 오류로 GitHub에 요청할 수 없어요. Ensemblr 로그에서 원인을 확인하세요. 최초 실패: { $since }. 표시된 정보가 최신이 아닐 수 있어요.

# The preview chip's tooltip when the link is Vercel's.
review-checks-open-vercel-preview = Vercel 미리보기 열기

# The preview chip's tooltip when the link is Netlify's.
review-checks-open-netlify-preview = Netlify 미리보기 열기

# A row of the band's overflow menu: create a pull request. Keep it short.
review-checks-menu-create-pr = 풀 리퀘스트 만들기

# A row of the band's overflow menu: create a draft pull request. Keep it short.
review-checks-menu-create-draft-pr = 풀 리퀘스트 초안 만들기…

# A row of the band's overflow menu: create the pull request on GitHub's site. Keep it short.
review-checks-menu-create-pr-on-github = GitHub에서 풀 리퀘스트 만들기

# The branch facts: nothing is uncommitted.
review-checks-uncommitted-none = 커밋하지 않은 변경 사항 없음

# The branch facts: how many files are uncommitted.
review-checks-uncommitted = 커밋하지 않은 파일 { $count }개

# The merge summary when files conflict. $count is how many.
review-checks-merge-blocked-conflicts = 파일 { $count }개가 충돌해 병합할 수 없음

# The merge summary when checks fail. $count is how many.
review-checks-merge-blocked-failing = 검사 { $count }개가 실패해 병합할 수 없음

# The merge summary while checks run. $count is how many.
review-checks-merge-waiting = 검사 { $count }개를 기다리는 중

# The merge summary when nothing blocks. $count is the commits ahead, $base the base branch.
review-checks-merge-merges = 커밋 { $count }개를 { $base }에 병합

# One item of the merge summary's second line: open todos. The items are joined with ' · ' and the first letter of the line is capitalised.
review-checks-merge-open-todos = 미완료 할 일 { $count }개

# One item of the merge summary's second line: unresolved comments.
review-checks-merge-unresolved-comments = 미해결 댓글 { $count }개

# The branch facts: the branch was never pushed.
review-checks-unpushed-never = 아직 푸시하지 않음

# The branch facts: nothing to push. $upstream is the upstream branch.
review-checks-unpushed-up-to-date = { $upstream }과(와) 동일

# The branch facts: commits not pushed. $count is how many, $upstream the upstream branch.
review-checks-unpushed = { $upstream }에 푸시하지 않은 커밋 { $count }개

# The branch against its base. $ahead and $behind are commit counts, $base is the base branch.
review-checks-against = { $base }보다 { $ahead }개 앞섬, { $behind }개 뒤처짐

# A conflict's kind after its file: a merge or rebase is in progress.
review-checks-conflict-unmerged = 병합되지 않음

# A conflict's kind after its file: it conflicts with the base branch.
review-checks-conflict-with-base = 기준 브랜치와 충돌

# Who wrote a comment: the user.
review-checks-author-you = 나

# Who wrote a comment: an agent whose Session has no name.
review-checks-author-agent = 에이전트

# The Comments heading's count of unresolved threads.
review-checks-unresolved = 미해결 { $count }개

# A fold's count row for checks that passed or were skipped.
review-checks-fold-passed = 통과 또는 건너뜀 { $count }개

# A fold's count row for resolved threads.
review-checks-fold-resolved = 해결한 스레드 { $count }개
