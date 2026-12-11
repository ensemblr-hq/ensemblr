# Either forge CLI is enough, and Open Project is one flow

Amends ADR 0239, ADR 0240 and ADR 0242.

Phase 28 first added GitLab beside GitHub as a second set of everything. Onboarding asked where the user's repositories live and wanted `gh`, `glab` or both. Setup listed both CLIs, so a user who only works on GitLab saw a broken footer for `gh`. The File menu, the palette and the sidebar each had an Open GitHub project and an Open GitLab project command with a dialog apiece, and Quick start asked for a forge before it asked for an owner. An address on a host that neither forge claimed was refused, though plain `git` can clone it.

The user's requirements for the round 1 fixes were: either `gh` or `glab` alone is enough to use Ensemblr, and one Open Project flow detects the forge.

## Decision

**Either forge CLI is enough.** A forge CLI is relevant only when a Project uses that forge, or when neither CLI is set up. The daemon decides this, because the CLI client renders the same Setup report as the app (architecture rule: logic both UIs need goes in Rust). `ensemblr-core`'s `Check` gains `relevant: bool`, true for every check that isn't a forge's. A forge's pair (`GhInstalled` and `GhSignedIn`, `GlabInstalled` and `GlabSignedIn`) is relevant when:

1. a Project resolves to that forge, or
2. its own pair passes and no Project resolves to the other forge, or
3. no forge pair passes at all, so both show as the choice.

`SetupReport` gains `forge_ready: bool`: some forge pair passes. `ready` keeps meaning the Harness only (ADR 0110). Both fields are additive with `#[serde(default)]`; no event or `EVENT_FORMAT` changes. The app hides a check that isn't relevant, leaves it out of the footer's rollup, and lets a forge row break the footer only when it is relevant and `forge_ready` is false. Onboarding has one "Connect a forge" step, passed when Git passes and `forge_ready` is true. Phase 28's step that offered GitHub, GitLab or both goes.

The GitLab sign-in check requires a named host only for Projects that resolve to GitLab. With no GitLab Project, any signed-in account passes, on any host.

**One Open Project flow.** There is one command and one dialog. The address field takes a URL, `owner/name` or `host/group/sub/name` and sends it to `CloneProject` unchanged; the daemon detects the forge (ADR 0239). The host chips list `github.com` and each signed-in GitLab host, and listing repositories and owners goes through `ListForgeRepositories` and `ListForgeOwners` for both forges. Every entry point opens it: the File menu, the palette, the sidebar, the welcome card and onboarding's last step. Quick start has one Owner select grouped by host. The row picked implies the forge, and an empty list means an explicit "This computer only". Create from, the Board and the composer take the forge from the Project or the link, never from a forge picker.

**Explicit addresses keep their transport.** Every explicit `https://`, `ssh://` or scp-like address clones with `git clone` and the address exactly as written. The daemon never converts it to a forge path. This preserves the SSH user, transport and port. For HTTPS on a recognized forge, the daemon probes only that authority. When its CLI is installed and signed in there, that one git invocation clears the credential helper list and adds the absolute, shell-quoted CLI path followed by `auth git-credential`. Git supplies the requested host to the helper through its credential protocol; the user's persistent git configuration does not change. Both `gh auth git-credential` and `glab auth git-credential` accept Git's `get`, `store` and `erase` operations.

Path forms (`owner/name`, `group/sub/name`, or `host/group/sub/name`) still use the chosen forge's CLI by repository path, with `GH_HOST` or `GITLAB_HOST` set to the caller's authority. Every clone, through git or a forge CLI, sets `GIT_ALLOW_PROTOCOL=https:ssh`. This also constrains URLs returned by a forge API. Unknown hosts and missing or signed-out CLIs use git. Forge classification keeps `host:port` for HTTPS origins; an SSH port never becomes an API port. The Project identity key still drops the port.

**Environment tokens belong to one authority.** A GitLab token from `GITLAB_TOKEN`, `GITLAB_ACCESS_TOKEN` or `OAUTH_TOKEN` belongs to the login environment's `GITLAB_HOST`, or `gitlab.com` when unset. A GitHub token from `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN` or `GITHUB_ENTERPRISE_TOKEN` belongs to its `GH_HOST`, or `github.com` when unset. The daemon removes those variables from CLI processes targeting any other authority, so each CLI uses that host's stored sign-in. This applies to API reads and writes, clone subprocesses and the HTTPS credential helper. A host-wide account discovery removes environment tokens before inspecting stored accounts; the login host's environment account is added separately. An unresolved checkout authority receives no environment token.

**The login shell's forge variables go to the daemon's own tools only.** ADR 0240 listed a Workspace's archive script among the children that get them. It gets none, and neither does a queued job: both run repository code, and a token in their environment can be printed. `spawn::command` keeps adding the variables for git, `gh`, `glab` and the other tools the daemon starts itself. `spawn::base_command`, which `spawn::script` and the compute queue's runner use, does not.

**The committed `git.forge` wins over the personal one.** ADR 0239 said the personal layer overrides settings.toml. The code (`layers::forge`) and phase 27's record say the committed layer wins, as for every other repository setting, and ADR 0239 now says so.

## Considered options

- **Keep the forge step with a Both choice.** It gates onboarding on a CLI the user doesn't need, and phase 28 had to word two forges at once with a third `$forge` value.
- **Decide relevance in the app.** The CLI's `ensemblr setup` would then keep showing the unrelated forge, and two UIs would carry the same rule.
- **A forge picker in the Open Project dialog.** The daemon already detects the forge from the address, so a picker only adds a way to disagree with it.
- **Ask the host what it runs before cloning.** ADR 0239 rejected sending requests to hosts the user never named, and plain `git clone` needs no answer.

## Consequences

- A GitLab-only or GitHub-only user sees no row, footer warning or onboarding step for the other CLI. Installing the second CLI later changes nothing until a Project uses it.
- A user can clone from any git host. A host that isn't a forge's gives a Project with no pull requests until they set `git.forge`.
- `ListGhOwners`, `ListGhRepositories` and `GhAvatar`, and the client methods for them, go once the app stops calling them.
- The repository's Forge row reads `git.forge`'s committed and personal layers from the repository settings answer, an additive field.
- A repository's archive script can no longer count on `GH_TOKEN` or `GITLAB_TOKEN` from the user's login shell. A token the daemon inherited from its own environment still reaches it, as before ADR 0240.
