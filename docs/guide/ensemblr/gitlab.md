# GitLab

Ensemblr works with GitLab the way it works with GitHub, on gitlab.com and on self-managed hosts. Where GitHub says pull request, GitLab shows merge request, and Ensemblr uses each forge's own word on screen. This page covers opening a GitLab project, signing in, telling Ensemblr which forge a Project is on, how merging works, and what shows as unknown on older servers.

Ensemblr reaches GitLab through `glab`, GitLab's command-line tool, the way it reaches GitHub through `gh`. It does not hold a GitLab token of its own.

## Open a GitLab project

Choose **Open Project** from the File menu, the command palette or the sidebar's New Project menu. Type the project as `host/path`, as an `https` or `ssh` URL, or as a path alone for gitlab.com. Nested groups work: `gitlab.com/group/subgroup/project` is one project. If you have signed in to more than one host, Ensemblr offers them in a list.

Ensemblr clones the project into its Projects folder and adds it to the sidebar, the same as a GitHub project.

To create a new project instead, use **Quick start**. Choose a signed-in GitLab host, then pick the owner: your own namespace or one of your groups. A group is blocked when its settings don't let you create projects in it. Ensemblr creates the project as private, adds it as `origin` and pushes.

## Sign in

GitLab uses `glab`. Either GitHub or GitLab alone is enough. Diagnostics and Settings → Git always show both forges; an unused forge that is not ready stays dimmed. A ready GitLab stays visible even when all Projects use GitHub. Onboarding offers “Set up GitLab too” only while GitLab is not ready.

Settings → Git shows the executable, version, global git protocol when available, signed-in accounts and whether a token comes from the CLI store or an environment variable. Diagnostics bundles include hosts and CLI facts but leave logins out.

- **glab installed** checks that `glab` runs and is recent enough. On macOS with Homebrew, the fix is `brew install glab`; otherwise the row links to the install page.
- **glab signed in** has one row for each GitLab host your Projects use (any signed-in host suffices when there are none). The fix is `glab auth login --hostname <host>`. **Run in a terminal** opens a Dock terminal in the selected Workspace on this computer and starts `glab`'s sign-in there. With a remote Workspace or none selected, only **Copy** is offered.

A host also counts as signed in when `GITLAB_TOKEN` (or `GITLAB_ACCESS_TOKEN`, or `OAUTH_TOKEN`) in the environment `glab` runs in names it. Ensemblr never reads, stores or logs that token.

## Which forge is a Project on

Ensemblr decides from the Project's remote, without sending any request to find out:

- a `github.com` remote is GitHub;
- a host `glab` is signed in to is GitLab;
- any other host is unknown, and the Project has no pull requests or merge requests.

When that is wrong, set `git.forge` for the Project. In the repository's settings, the **Git forge** row has four values:

| Value | Meaning |
| --- | --- |
| Auto | Decide from the remote and from the hosts `glab` is signed in to. This is the default. |
| GitHub | Treat the Project as GitHub. Only github.com is accepted. |
| GitLab | Treat the Project as GitLab, even when `glab` isn't signed in to the host yet. Use this for a self-managed host you haven't signed in to. |
| None | Treat the Project as having no forge. |

A value committed in `.ensemblr/settings.toml` wins over your personal one.

## Merge requests

A Workspace's merge request shows in the **Checks** tab the way a pull request does: its title and description, the pill in the sidebar, review threads, deployments and the buttons to create, update, mark ready and merge. The button that opens it in the browser reads **Open on GitLab**.

The tab differs from GitHub's in these ways:

- **Stages.** A pipeline's jobs are grouped by stage, in the order GitLab runs them.
- **Warning.** A job that failed but is allowed to fail shows as a warning and doesn't block the merge request.
- **Manual.** A job that waits for someone to start it shows as manual.
- **Approvals.** The tab says Approved, or how many approvals are missing. On a server that doesn't report approvals it says Approvals: unknown.
- **Previous run.** After you push, the checks of the previous run stay on screen, dimmed, until the new pipeline appears. This is the same on GitHub.

## Merge

The **Merge** dialog names the project's merge method: merge commit, merge commit with semi-linear history, or fast-forward. GitLab sets the method per project, so the dialog doesn't offer a choice. **Rebase** isn't offered on GitLab.

The **Squash commits** toggle follows the project's squash setting:

| Project setting | The toggle |
| --- | --- |
| Do not allow | Off and disabled. |
| Allow | Off; you can turn it on. |
| Encourage | On; you can turn it off. |
| Require | On and disabled. |

The dialog never offers to merge past blocking checks on GitLab: if the pipeline must succeed and it hasn't, the dialog lists what blocks the merge and the merge is refused until it clears. Ensemblr sends the merge with the head you previewed, so a push made while the dialog was open turns the merge down and asks you to look again.

When the project uses merge trains, a successful merge request that is still open afterwards shows as **Queued**. Ensemblr never removes the source branch on the remote.

## Issues, links and Create from

The Board's Backlog lists open GitLab issues that nobody is assigned to, the same rule as for GitHub issues. A project with issues turned off has an empty Backlog and no error. Issue numbers show as `#12` and merge requests as `!12`.

**Create from** has a **Merge requests** tab on GitLab Projects. Links to GitLab issues and merge requests attach to a message as chips, the same as GitHub's.

## Copy sign-in

To give another Environment your GitLab sign-in, open **Copy sign-in** in the Environment's menu and choose the row with the GitLab mark. The row reads **GitLab**, not the account name, because the copy sends the account `glab` is using at that moment. A self-managed host shows beside it. Type the host (gitlab.com unless your projects are on another one). Ensemblr reads the token from `glab` into memory, sends it over the encrypted Fleet connection and has the other Environment run `glab auth login --hostname <host> --stdin`. It never writes the token to disk or to a log.

Two cases:

- If you signed in to `glab` through the browser, the token expires and the copy stops working when it does. Sign in again on that Environment then.
- If the token comes from `GITLAB_TOKEN` in the environment, the copy carries that token, and the dialog says so.

## What is unknown on older servers

Self-managed servers differ by version and by tier. Ensemblr asks each host for its version once a day and treats an endpoint that answers 403 or 404 as unsupported. What it has not asked about stays unknown, and unknown shows as unknown, never as zero:

- A server without approvals shows no approval count.
- A server without `detailed_merge_status` shows a plain merge state, without the reason.
- A server that can't mark a merge request ready by flag has **Mark ready** change the title instead.
- A server without merge trains never shows **Queued**.
