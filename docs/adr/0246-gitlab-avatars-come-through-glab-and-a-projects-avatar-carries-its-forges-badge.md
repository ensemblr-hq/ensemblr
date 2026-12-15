# GitLab avatars come through glab, and a Project's avatar carries its forge's badge

Amends ADR 0242, which said avatars are fetched without credentials.

GitLab Projects showed their initial on a tint, and GitLab owners showed GitLab's mark. GitLab lets each project set a picture of its own, and the user's Projects are mostly private. GitLab serves a private project's or group's picture only to a signed-in reader, so fetching `avatar_url` without credentials could never show one of them.

## Decision

A Project on GitLab shows its own picture. Without one it shows its namespace's, a group's or a user's, and without that the tinted initial. A GitLab owner shows the group's or user's picture where a GitHub owner shows one: Quick start's owner select and Open project's repositories.

The daemon fetches a Project's or group's `avatar_url` without credentials first, as ADR 0242 did. Only when that yields no image, which is what a private picture gives, it reads `GET projects/:id/avatar` (GitLab 16.9 and later) or `GET groups/:id/avatar` (14.0 and later) through `glab api`, so `glab`'s sign-in reaches it and the daemon never sees a token. A user's picture is public, often a Gravatar, and is only ever fetched without credentials. A Project's own file holds only the Project's own picture. When the Project advertises one that yields no image from either fetch, the daemon keeps the Project's file if there is one and otherwise answers its namespace's picture. A Project that advertises none forgets its file and answers the namespace's. The namespace is the one the Project's answer names (`namespace.full_path`, which a transferred Project's clone, keeping its old path, still gets), else the path minus its last segment when the answer gave none. When the answer carries the namespace's `kind` and `avatar_url`, its lookup is built from them with no second request; its picture is the owner file Quick start's GitLab owners use, with that file's own cache, freshness and rules; it is never written into the Project's file. Every body must be a PNG, JPEG, GIF or WebP of at most 512 KiB, and a directly fetched address must be https without user information.

`SettingsRequest::ForgeProjectAvatar { forge, host, path }` is answered by `GhAvatar { path }`, like `ForgeAvatar`. The app sends a GitLab Project's host and path from its `ForgeInfo`. For GitHub the daemon answers the owner's picture, the path's first segment. The protocol version rises to 76.

Pictures are kept under `<data>/cache/avatars/gitlab/`, named by the SHA-256 of the kind (`owner` or `project`), host and path, so a Project `group/sub` and a subgroup `group/sub` keep separate files. A file younger than 24 hours is served without asking GitLab. When GitLab answers that a subject has no picture, the daemon deletes that subject's stale file; a failed request or fetch keeps it. A Project and its namespace with no picture answer none. Avatar fetches still have no single-flight, retry backoff or negative cache. A Project without a fresh file of its own asks GitLab for the Project on every recheck: one with no own picture never gets such a file, and one whose advertised picture can't be read tries that picture again each time, keeping its stale file if it has one. When the namespace's owner file isn't fresh either, the namespace's picture is fetched again, and a namespace with no picture never gets a fresh file; the Project's answer usually names that picture, so this costs no second metadata request. The `shortcut:` marker in `avatars/gitlab.rs` says when to add them.

A Project's avatar carries a small badge in its bottom-right corner, the GitHub or GitLab icon on a round plate in theme colors, over the picture or the initial alike. It shows whenever the Project's forge is decided. Owner and repository pickers have none, because their dialog already names the forge.

## Residual risk

On a server that serves uploads straight from object storage, GitLab answers the avatar endpoint with a redirect to that storage host, and `glab` follows it. The signed-in path runs whenever the credential-free fetch yields no image: a private picture, but also a timeout or an oversize answer for a public one. A personal access token's `Private-Token` header goes to any host the redirect names. An OAuth sign-in sends `Authorization`, which Go's HTTP client keeps on a redirect to the same host or its subdomains and drops for any other host. A public picture that the credential-free fetch reads never takes this path.

## Consequences

Private GitLab Projects show their pictures, and the sidebar tells GitHub and GitLab Projects apart at a glance. On a server older than 16.9 a private Project's own picture can't be read, so it shows the initial. The answer is a path on the daemon's computer, as `ForgeAvatar`'s was; the blob read that serves a remote Environment's files covers GitHub owners only, so GitLab avatars on a remote Environment need a blob place of their own.
