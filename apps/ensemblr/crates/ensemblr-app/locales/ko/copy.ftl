## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = 설정 복사
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = { $from } 기기의 설정을 선택한 기기에 저장해요. 여기서 지정하지 않은 설정은 대상 기기의 기존 값을 유지해요.
# The destination picker's label.
copy-copy-to = 복사 대상
# Shown while the plan of what to copy loads.
copy-planning = 설정 항목 확인 중…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write =
    { $count ->
    [0] { $to } 기기에 복사할 수 있는 설정이 없어요.
    *[other] 설정 { $count }개를 { $to } 기기에 저장해요.
    }
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = 특정 기기에만 해당해 제외한 항목: { $shown }{ $more ->
    [0] {""}
    *[other] {" 외 "}{ $more }개
    }
# The dialog's confirm button once the count is known.
copy-settings-ok = 설정 { $count }개 복사
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = 설정 복사
# The confirm button while the copy runs.
copy-copying = 복사 중…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $to } 기기에 설정 { $count }개를 복사했어요.
# The cancel button.
copy-cancel = 취소
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = 복사할 설정을 읽지 못했어요.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = 로그인 정보 복사
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = { $from }의 로그인 정보와 복사할 대상 기기를 선택해 주세요.
# The sign-in picker's label.
copy-what = 로그인 정보
# Note under the GitHub row.
copy-github-note = gh에서 github.com용으로 출력하는 토큰을 복사해요. 해당 기기에서 Ensemblr에 설정한 GH_TOKEN일 수 있어요. 이 기기에는 저장하지 않아요.
# Note under the Linear row.
copy-linear-note = Linear는 기기마다 따로 로그인해요. 이 기기에서 브라우저를 열고, 다른 기기는 자체 접근 권한을 받아요. 토큰은 복사하지 않아요.
# An Infisical row. $label names the Infisical sign-in.
copy-infisical = Infisical · { $label }
# Note under an Infisical row.
copy-infisical-note = 머신 ID의 클라이언트 ID와 시크릿을 복사해요. 시크릿은 이 앱을 한 번 거치며 여기에 저장되지 않아요.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } 기기에는 키체인이 없어 시크릿을 파일에 보관해요. 해당 사용자의 파일을 읽을 수 있는 사람은 이 로그인 정보도 읽을 수 있어요.
# The sign-in dialog's confirm button.
copy-sign-in-ok = 로그인 정보 복사
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = { $what } 로그인 정보를 { $to } 기기에 복사했어요.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = { $to } 기기에서 Linear가 연결됐어요.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = 브라우저에서 작업을 끝낼 때까지 기다리는 중…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = 복사할 항목이 없어요.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = 사용자의 SSH 설정으로 SSH 연결을 열어요.

# Note under the GitLab row.
copy-gitlab-note = 아래 호스트에 glab이 사용하는 토큰을 복사해요. 해당 호스트용으로 Ensemblr에 설정한 GITLAB_TOKEN일 수도 있어요. 이 컴퓨터에는 저장되지 않아요.

# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = glab이 브라우저로 로그인했다면 그 토큰은 몇 시간 안에 만료돼요. 다른 컴퓨터는 갱신 토큰을 받지 못하기 때문이에요. 유지하려면 그 컴퓨터에서 glab auth login으로 로그인하세요.

# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = 다른 컴퓨터의 환경에 GITLAB_TOKEN이 있으면 복사한 토큰보다 우선해요.

# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = GitLab 호스트

# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = gitlab.com 같은 GitLab 호스트를 입력하세요.

# The GitLab sign-in's name in the toast. $host is the host.
copy-gitlab-named = GitLab({ $host })
