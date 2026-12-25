## The code surface's words: its toolbar, its notices, a gap's buttons.

# The toolbar's toggles.
review-surface-unified = 통합 보기

# Side by side.
review-surface-split = 나란히 보기

# Why split is off.
review-surface-split-narrow = 나란히 보려면 너비가 900 px 이상이어야 해요. 창을 넓히거나 패널을 닫으세요.

# The wrap toggle's tooltip: long lines wrap.
review-surface-wrap = 긴 줄 바꿈

# The hidden characters toggle's tooltip.
review-surface-hidden = 숨은 문자 표시

# The whole file toggle's tooltip: the whole file around the changes.
review-surface-whole = 파일 전체 표시

# The file is viewed.
review-surface-viewed = 확인함

# The menu that holds wrap, hidden characters and whole file on a narrow
# surface.
review-surface-view = 보기

# Its items, in Title Case as menu items are.
review-surface-menu-wrap = 줄 바꿈

# Hidden characters, in the View menu.
review-surface-menu-hidden = 숨은 문자 표시

# The whole file, in the View menu.
review-surface-menu-whole = 파일 전체 표시

# A Markdown file's source.
review-surface-source = 원본

# A Markdown file's preview.
review-surface-preview = 미리보기

# A file outside the worktree: read-only.
review-surface-outside = 워크스페이스 외부

# A gap's buttons.
# Same as English.
review-surface-gap-up = ↑ 20

# From its bottom.
# Same as English.
review-surface-gap-down = ↓ 20

# The document is on its way.
review-surface-loading = 여는 중…

# Nothing changed in it.
review-surface-no-diff = 이 파일에 변경 사항이 없어요.

# A picture whose file couldn't be read from its Machine.
review-surface-picture-unfetched = 이 이미지를 불러오지 못했습니다.

# An empty file.
review-surface-empty-file = 빈 파일이에요.

# The composer.
review-surface-composer-placeholder = 댓글 남기기

# Its send button.
review-surface-post = 댓글 달기

# Its cancel button.
review-surface-cancel = 취소

# While it sends.
review-surface-posting = 게시 중…

# A comment on the whole file.
review-surface-on-file = 이 파일에 작성

# A thread's actions.
review-surface-resolve = 해결

# Open it again.
review-surface-reopen = 다시 열기

# Answer it.
review-surface-reply = 답글

# The reply field, empty.
review-surface-reply-placeholder = 답글 쓰기…

# To the chat.
review-surface-to-chat = 채팅에 추가

# The file's diff, from a thread.
review-surface-open-diff = 변경 내용 열기

# Gone.
review-surface-delete = 삭제

# The row menu's copy items.
review-surface-copy-line = 줄 복사

# The whole hunk.
review-surface-copy-hunk = 변경 블록 복사

# A comment on the line.
review-surface-comment-here = 줄에 댓글 달기

# Its one action.
review-surface-ask-agent = 에이전트에게 해결 요청

# A dialog that couldn't load: asks again.
review-surface-try-again = 다시 시도

# A notice: a side is over the display limit. $lines is the side's line count, already formatted with separators.
review-surface-truncated = 전체 { $lines }줄 중 처음 20,000줄을 표시해요. 나머지는 용량이 너무 커서 표시할 수 없어요.

# A binary file's line. $old and $new are the sizes before and after, such as 14.2 KB.
review-surface-binary-changed = 바이너리 파일(변경 전 { $old }, 변경 후 { $new }).

# A binary file's line when it is new. $size is its size.
review-surface-binary-added = 바이너리 파일({ $size }).

# A binary file's line when it was deleted. $size is its former size.
review-surface-binary-deleted = 삭제된 바이너리 파일({ $size }).

# A binary file's line with no sizes.
review-surface-binary = 바이너리 파일이에요.

# A gap's button when one line is hidden.
review-surface-gap-all-one = 숨은 줄 1개 표시

# A gap's button for all of its hidden lines. $lines is the count, formatted with separators.
review-surface-gap-all = 숨은 줄 { $lines }개 표시

# The reply dialog's title when the user answers their own comment.
review-surface-reply-to-you = 내 댓글에 답글

# The reply dialog's title. $author is whoever wrote the comment, such as @mkovacs.
review-surface-reply-to = { $author }에게 답글

# A resolved thread, collapsed. $by is who resolved it.
review-surface-resolved-by = 해결한 사람: { $by }

# The conflict view's line during a merge or rebase, with the sides next to each other.
review-surface-conflict-in-progress-split = 병합되지 않았어요. 왼쪽은 우리 쪽, 오른쪽은 상대 쪽이에요.

# The conflict view's line during a merge or rebase, with one side above the other.
review-surface-conflict-in-progress = 병합되지 않았어요. 우리 쪽, 상대 쪽 순으로 표시해요.

# The conflict view's line for a branch that would conflict with its base, sides next to each other.
review-surface-conflict-against-base-split = 기준 브랜치와 충돌해요. 왼쪽이 이 브랜치, 오른쪽이 기준 브랜치예요.

# The conflict view's line for a branch that would conflict with its base, one side above the other.
review-surface-conflict-against-base = 기준 브랜치와 충돌해요. 이 브랜치, 기준 브랜치 순으로 표시해요.

# A thread's action: open it on its forge. $forge is github, gitlab or other.
review-surface-on-forge = { $forge ->
    [github] GitHub에서 열기
    [gitlab] GitLab에서 열기
   *[other] 포지에서 열기
}
