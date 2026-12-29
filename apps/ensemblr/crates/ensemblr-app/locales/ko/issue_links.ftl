## Repository › Issues: which Linear and Kaneo issues belong to a repository.

# The Linear section's title: the product's name, never translated.
# Same as English.
issue-links-linear = Linear

# The Kaneo section's title: the product's name, never translated.
# Same as English.
issue-links-kaneo = Kaneo

# Button beside a section's title: opens a search dialog that adds a link.
issue-links-add = 추가

# Button on a link's row: the repository stops taking issues from it.
issue-links-remove = 제거

# The Linear section when nothing is linked.
issue-links-everything-linear = 백로그에 모든 Linear 이슈가 표시돼요. 자동 착수는 가져오지 않아요.

# The Kaneo section when nothing is linked.
issue-links-everything-kaneo = 백로그에 모든 Kaneo 이슈가 표시돼요. 자동 착수는 가져오지 않아요.

# The Linear section when no Linear account is connected, beside a button that opens Integrations.
issue-links-unconnected-linear = 연결된 Linear 계정이 없어요.

# The Kaneo section when no Kaneo account is connected, beside a button that opens Integrations.
issue-links-unconnected-kaneo = 연결된 Kaneo 계정이 없어요.

# Under the links when the repository's settings file names them. The part in backticks is a file name.
issue-links-from-file = 이 저장소를 쓰는 모두가 공유하는 `settings.toml`에서 가져왔어요. 여기서 바꾸면 나만의 { $tracker } 목록이 생기고 파일은 그대로 남아요.

# Under the links the user picked, which count instead of what the repository's settings file names, if anything. The part in backticks is a file name.
issue-links-over-file = 모든 기기에서 쓰는 직접 만든 목록이에요. `settings.toml`은 사용하지 않아요.

# Button beside the line above: drops the user's own choice, so the file's list counts again. A file name, so no backticks.
issue-links-use-file = settings.toml 사용

# Under a link that no connected account has any more.
issue-links-missing = 여기에 연결된 계정에서 찾을 수 없어요. 여기서는 이슈를 가져오지 않아요.

# Under a linked Linear project's name: what it is, and its organization.
issue-links-project-of = 프로젝트 · { $organization }

# Under a linked Linear team's name: what it is, and its organization.
issue-links-team-of = 팀 · { $organization }

# Under a linked Linear project's name while its organization isn't known.
issue-links-project = 프로젝트

# Under a linked Linear team's name while its organization isn't known.
issue-links-team = 팀

# Under a Linear project that the settings file narrows to some teams. $about is its kind and its organization, such as Project · Acme. $teams is a list of team keys.
issue-links-in-teams = { $about } · { $teams }만

issue-links-count = 연결 { $count }개

# Under a linked Kaneo project's name: the prefix of its issue keys, and its organization.
issue-links-kaneo-project-of = { $key } · { $organization }

# The name of a linked project when nothing says what it is called.
issue-links-unknown-project = 알 수 없는 프로젝트

# The name of a linked Linear team when nothing says what it is called.
issue-links-unknown-team = 알 수 없는 팀

# The dialog's search field for Linear.
issue-links-search-linear = Linear 팀과 프로젝트 검색

# The dialog's search field for Kaneo.
issue-links-search-kaneo = Kaneo 프로젝트 검색

# The dialog's list when nothing matches the search.
issue-links-nothing-typed = 검색 결과가 없어요.

# The dialog's list when the connected Linear accounts have nothing in them.
issue-links-nothing-linear = 추가할 Linear 팀이나 프로젝트가 없어요.

# The dialog's list when the connected Kaneo accounts have nothing in them.
issue-links-nothing-kaneo = 추가할 Kaneo 프로젝트가 없어요.

# One account's teams and projects couldn't be read. $reason is a whole sentence, or `issue-links-reconnect`.
issue-links-unread = { $account }을(를) 읽지 못했어요: { $reason }

# The reason in the message above when the account's sign-in no longer works. Integrations is a Settings page.
issue-links-reconnect = ‘{ settings-pane-integrations }’에서 다시 연결하세요.

# Under the dialog's list when Linear gave as many projects as it gives at once.
issue-links-cut-short = Linear 프로젝트는 처음 250개만 표시해요.

# A section whose saved choice is damaged on this Machine, beside the Use settings.toml button, the one thing that replaces it.
issue-links-unreadable = 이 저장소에 대해 고른 내용을 읽을 수 없어서 여기로는 이슈를 가져오지 않아요.

# Under a link that is a key several Kaneo projects have. The Add button is at the top of the section.
issue-links-ambiguous = 이 키를 쓰는 Kaneo 프로젝트가 여러 개라서 이슈를 가져오지 않아요. 원하는 프로젝트를 추가하세요.

# What a screen reader calls the Add button of the Linear section.
issue-links-add-linear = Linear 팀이나 프로젝트 추가

# What a screen reader calls the Add button of the Kaneo section.
issue-links-add-kaneo = Kaneo 프로젝트 추가

# What a screen reader calls the Use settings.toml button of the Linear section.
issue-links-use-file-linear = Linear에 settings.toml 사용

# What a screen reader calls the Use settings.toml button of the Kaneo section.
issue-links-use-file-kaneo = Kaneo에 settings.toml 사용

# What a screen reader calls a link's Remove button. $name is a team or project.
issue-links-remove-named = { $name } 제거

# The same when more is known. $about is its kind and its organization, such as Team · Acme.
issue-links-remove-of = { $name }, { $about } 제거

# What a screen reader calls a row of the dialog: a team or project, then its kind and its organization.
issue-links-choice = { $name }, { $about }

# The same for one that is linked already, which the row shows with a check.
issue-links-choice-linked = { $name }, { $about }, 이미 추가됨

# Under a section's links that were picked before the repository had a git remote, beside the Share button.
issue-links-this-clone = 이 복제본에서만 쓰는 직접 만든 목록이에요. `settings.toml`은 사용하지 않아요.

# Button beside the line above: gives those links to every clone of the repository and to the whole Fleet.
issue-links-share = 공유

# What a screen reader calls the Share button. $tracker is Linear or Kaneo.
issue-links-share-of = { $tracker } 연결 공유
issue-links-over-file-here = 이 기기의 직접 만든 목록이에요. `settings.toml`은 사용하지 않아요.
issue-links-remove-last-title = 마지막 연결을 제거할까요?
issue-links-remove-last-body = 백로그에 모든 { $tracker } 이슈가 표시되고, 자동 착수는 { $tracker }에서 아무것도 가져오지 않아요.
issue-links-open-automations = 자동화 열기
issue-links-stopped = { $count ->
       *[other] 이슈 연결이 바뀌어 { $names }이(가) 중지됐어요.
    }
issue-links-share-tip = 이 저장소의 모든 복제본에서 이 연결을 사용해요. git 원격 저장소가 생기기 전에 선택했어요.
issue-links-file-at = 이 페이지는 워크스페이스가 아니라 `{ $path }`에 있는 파일을 읽어요.
