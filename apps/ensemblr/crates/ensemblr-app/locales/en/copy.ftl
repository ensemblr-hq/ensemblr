## Copying settings and sign-ins between Environments, and Open in over SSH.

# Title of the "Copy settings to…" dialog.
copy-settings-title = Copy settings
# What copying settings does. $from is the computer the settings come from.
copy-settings-body = Your settings on { $from } are written to the computer you pick. Settings on that computer that you haven't set here stay as they are.
# The destination picker's label.
copy-copy-to = Copy to
# Shown while the plan of what to copy loads.
copy-planning = Counting settings…
# What would be written. $count is the number of settings, $to the destination computer.
copy-will-write = { $count ->
    [0] Nothing to copy: you haven't set anything that travels to { $to }.
    [one] { $count } setting will be written to { $to }.
   *[other] { $count } settings will be written to { $to }.
}
# What stays behind. $shown is a comma-separated list of up to five setting keys, $more how many further keys are not listed.
copy-left-out = Left out because they belong to one computer: { $shown }{ $more ->
    [0] {""}
   *[other] {" "}and { $more } more
}.
# The dialog's confirm button once the count is known.
copy-settings-ok = { $count ->
    [one] Copy { $count } setting
   *[other] Copy { $count } settings
}
# The dialog's confirm button before the count is known.
copy-settings-ok-plain = Copy settings
# The confirm button while the copy runs.
copy-copying = Copying…
# The toast after settings were copied. $count is the number of settings, $to the destination computer.
copy-settings-copied = { $count ->
    [one] Copied { $count } setting to { $to }.
   *[other] Copied { $count } settings to { $to }.
}
# The cancel button.
copy-cancel = Cancel
# Shown when the plan of settings to copy couldn't be read.
copy-plan-failed = Couldn't read the settings to copy.

# Title of the "Copy sign-in to…" dialog.
copy-sign-in-title = Copy sign-in
# What copying a sign-in does. $from is the computer the sign-in comes from.
copy-sign-in-body = Pick a sign-in on { $from } and the computer to give it to.
# The sign-in picker's label.
copy-what = Sign-in
# Note under the GitHub row.
copy-github-note = Copies the token gh prints for github.com, which can be a GH_TOKEN set for Ensemblr there. It is never saved on this computer.
# Note under the GitLab row.
copy-gitlab-note = Copies the token glab uses for the host below, which can be a GITLAB_TOKEN set for Ensemblr there. It is never saved on this computer.
# Second note under the GitLab row: browser sign-ins give the other computer no refresh token.
copy-gitlab-oauth-note = If glab signed in through the browser, that token expires within hours on the other computer, which gets no refresh token. Sign in there with glab auth login to keep it.
# Third note under the GitLab row: a variable on the other computer wins over the copied token.
copy-gitlab-environment-note = A GITLAB_TOKEN in the other computer's environment takes precedence over the copied token.
# The GitLab host field's label. The field starts as gitlab.com.
copy-gitlab-host = GitLab host
# Shown under the GitLab host field when it holds no host.
copy-gitlab-host-missing = Enter a GitLab host, such as gitlab.com.
# The GitLab sign-in's name in the toast. $host is the host.
copy-gitlab-named = GitLab ({ $host })
# Note under the Linear row.
copy-linear-note = Linear signs each computer in separately: your browser opens here and the other computer gets its own access. Tokens are never copied.
# An Infisical row. $label names the Infisical sign-in.
copy-infisical = Infisical: { $label }
# Note under an Infisical row.
copy-infisical-note = Copies the Machine Identity's client id and secret. The secret passes through this app once and is never saved here.
# Warning shown when the destination keeps secrets in a file. $to is the destination computer.
copy-file-store = { $to } keeps secrets in a file, not in a keychain, because it has none. Anyone who can read that user's files can read this sign-in.
# The sign-in dialog's confirm button.
copy-sign-in-ok = Copy sign-in
# The toast after a sign-in was copied. $what names the sign-in, $to the destination computer.
copy-sign-in-copied = Copied the { $what } sign-in to { $to }.
# The toast after Linear's own sign-in finished on the other computer. $to is that computer.
copy-linear-connected = Linear is connected on { $to }.
# Shown while the user finishes signing in in their browser.
copy-waiting-browser = Waiting for you to finish in your browser…
# Shown when there is no sign-in to copy.
copy-no-sign-ins = Nothing to copy.

# The Open in menu's note for a Workspace on another computer.
copy-remote-note = Opens over SSH with your own SSH setup.
