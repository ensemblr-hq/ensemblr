# GitLab

Ensemblr works with GitLab the way it works with GitHub, on gitlab.com and on self-managed hosts. Where GitHub says pull request, GitLab shows merge request, and Ensemblr uses each forge's own word on screen. This page covers opening a GitLab project, signing in, telling Ensemblr which forge a Project is on, how merging works, and what shows as unknown on older servers.

Ensemblr reaches GitLab through `glab`, GitLab's command-line tool, the way it reaches GitHub through `gh`. It does not hold a GitLab token of its own.

## Open a GitLab project

Choose **Open Repository…** from the File menu, the command palette or the sidebar's **New Project** menu. The **Open repository** dialog lists the repositories of every forge you are signed in to, grouped by host, GitHub first. To clone one that isn't listed, type its path or paste an `https` or `ssh` URL. Nested groups work: `gitlab.com/group/subgroup/project` is one project.

A path without a host is read like this:

- two parts, `owner/name`, as a GitHub repository, unless you are signed in to GitLab and not to GitHub;
- three or more parts as a GitLab project on your first signed-in GitLab host, or gitlab.com if you have none.

![The Open repository dialog listing three GitLab projects, with their Private and Internal pills and a Location field](images/gitlab-open-repository.png)

Ensemblr clones the project into its Projects folder, or the **Location** you choose, and adds it to the sidebar, the same as a GitHub project.

If you are signed in to neither forge, the list is empty and says so. You can still paste an address to clone it.

![The Open repository dialog asking you to sign in to gh or glab to list repositories](images/gitlab-open-signed-out.png)

To create a new project instead, use **Quick start**. In the **Create Project** dialog, choose an **Owner**: your own GitLab namespace or one of your groups, or a GitHub account. A group shows **No access** when its settings don't let you create projects in it. Ensemblr creates a GitLab project as private, adds it as `origin` and pushes.

![The Create Project dialog with the Owner list open: your namespace, a group, and a group marked No access](images/gitlab-quick-start.png)

## Sign in

GitLab uses `glab`, version 1.122.0 or newer. Either GitHub or GitLab alone is enough. Diagnostics and **Settings → Git** always show both forges; an unused forge that is not ready stays dimmed. A ready GitLab stays visible even when all Projects use GitHub. Onboarding offers **Set up GitLab too** only while GitLab is not ready.

![The Connect a forge step with GitHub ready and a Set up GitLab too button](images/gitlab-onboarding-too.png)

**Settings → Git** shows the executable, version, global git protocol when available, signed-in accounts and whether a token comes from the CLI store or an environment variable. Diagnostics bundles include hosts and CLI facts but leave logins out.

![The Forges section of Settings, Git, showing the GitHub and GitLab accounts, versions, executables and git protocols](images/gitlab-settings-git.png)

With neither CLI installed, both forges show **Not installed** with a way to get them.

![The Forges section of Settings, Git, with GitHub and GitLab both marked Not installed, each with Install buttons](images/gitlab-forges-missing.png)

![The Forges section of Diagnostics with GitHub ready and the unused GitLab CLI dimmed](images/gitlab-diagnostics.png)

- **GitLab CLI** checks that `glab` runs and is recent enough. On macOS with Homebrew, the fix is **Install**, which runs `brew install glab`; otherwise **Open instructions** links to GitLab's install page. When `glab` is installed but too old, the button reads **Update** instead.
- **GitLab sign-in** passes when `glab` is signed in to every GitLab host your Projects use (any signed-in host is enough when there are none). For each missing host it gives the command `glab auth login --hostname <host>`, or plain `glab auth login` when your Projects name no host. **Run in a terminal** opens a Dock terminal in the selected Workspace on this computer with `glab`'s sign-in typed in. With a remote Workspace or none selected, only **Copy** is offered.

![The Connect a forge step with GitHub and GitLab sign-in marked Needs fixing, and a sign-in command for each GitLab host](images/gitlab-setup-sign-in.png)

A host also counts as signed in when `GITLAB_TOKEN` (or `GITLAB_ACCESS_TOKEN`, or `OAUTH_TOKEN`) is set in the environment `glab` runs in, for the host `GITLAB_HOST` names (gitlab.com when unset). Ensemblr never stores or logs that token.

## Which forge is a Project on

Ensemblr decides from the Project's remote, without sending any request to find out:

- a `github.com` remote is GitHub;
- a `gitlab.com` remote, or a host `glab` is signed in to or `GITLAB_HOST` names, is GitLab;
- any other host is unknown, and the Project has no pull requests or merge requests.

When that is wrong, set `git.forge` for the Project. On the repository's **Git** settings page, the **Forge** row has four values:

| Value | Meaning |
| --- | --- |
| Automatic | Decide from the host. This is the default. |
| GitHub | Treat the Project as GitHub. Only github.com is accepted. |
| GitLab | Treat the Project as GitLab, even when `glab` isn't signed in to the host yet. Use this for a self-managed host you haven't signed in to. |
| None | Treat the Project as having no forge. |

![The Forge row of a repository's Git settings with its menu open: Automatic, GitHub, GitLab and None](images/gitlab-forge-menu.png)

A value committed in `.ensemblr/settings.toml` wins over your personal one.

## Merge requests

A Workspace's merge request shows in the **Checks** tab the way a pull request does: its title and description, the pill in the title bar and sidebar, review threads, deployments and the buttons to create, update, mark ready and merge. The button that opens it in the browser reads **Open on GitLab**. [Review](review.md) covers the tab.

Before there is a merge request, the tab has **Title** and **Description** fields and the title bar offers **Create MR**. The **⋮** menu beside it adds **Create Draft MR…** and **Create MR on GitLab**. **Mark ready** removes the `Draft:` marker from the title.

![The title bar menu before a merge request, with Create Draft MR… and Create MR on GitLab](images/gitlab-menu-before-request.png)

![The title bar menu of merge request !482, with Update MR, Review Changes and Merge…](images/gitlab-menu-open-request.png)

![The Checks tab before a merge request exists: a banner saying glab is missing, Title and Description fields, and Create MR in the title bar](images/gitlab-create-mr.png)

The tab differs from GitHub's in these ways:

- **Stages.** A pipeline's jobs are grouped by stage, in the order GitLab runs them.
- **Warning.** A job that failed but is allowed to fail shows as a warning and doesn't block the merge request.
- **Manual.** A job that waits for someone to start it shows as manual.
- **Approvals.** The tab says Approved, or how many approvals are missing. On a server that doesn't report approvals it says **Approvals: unknown**.
- **GitLab's own reason.** A line below says what GitLab reports, such as **GitLab: the pipeline has to pass first** or **GitLab: it needs approvals**.

![The Checks tab of merge request !482: Approved, a job allowed to fail under test and a manual job under deploy](images/gitlab-checks.png)

![The Checks tab showing Approvals: unknown and GitLab: it needs approvals](images/gitlab-checks-unknown-approvals.png)

After you push, the checks of the previous run stay on screen, dimmed, until the new pipeline appears. This is the same on GitHub.

![The Checks tab with the previous run's jobs dimmed while the new run is not reported yet](images/gitlab-checks-previous-run.png)

When `glab` can't reach GitLab, a banner says why and what you see may be out of date. If it isn't signed in, the banner has the sign-in command.

![The Checks tab with a banner saying glab is not signed in, above the merge request, with the sign-in command](images/gitlab-checks-signed-out.png)

## Merge

The **Merge** dialog names the project's merge method: **Merge commit**, **Merge commit, rebased first** (GitLab's semi-linear history) or **Fast-forward**. GitLab sets the method per project, so the dialog doesn't offer a choice. **Rebase** isn't offered on GitLab.

![The Merge MR !482 dialog with the Fast-forward method and a ticked Squash commits box](images/gitlab-merge.png)

The **Squash commits** toggle follows the project's squash setting:

| Project setting | The toggle |
| --- | --- |
| Do not allow | Off and disabled. |
| Allow | Off; you can turn it on. |
| Encourage | On; you can turn it off. |
| Require | On and disabled. |

A disabled toggle says why, such as **This repository always squashes.**

![The merge dialog with Squash commits ticked and disabled, noting that this repository always squashes](images/gitlab-merge-squash-always.png)

GitLab has no merge-anyway override. With failing or running checks, conflicts or a draft, the dialog says what blocks the merge and **Merge** stays disabled. Ensemblr sends the merge with the head you previewed, so a push made while the dialog was open turns the merge down and asks you to look again.

![The merge dialog listing the failing checks unit and e2e, with Merge disabled](images/gitlab-merge-blocked.png)

When GitLab accepts the merge but the merge request is still open, as with a merge train, a message says it joined the merge train and the rest follows once it merges. Ensemblr doesn't ask GitLab to delete the source branch.

![A message saying Merge request !482 joined the merge train](images/gitlab-merge-train.png)

## Issues, links and Create from

The Board's Backlog lists open GitLab issues that nobody is assigned to, the same rule as for GitHub issues. A project with issues turned off has an empty Backlog and no error. Issue numbers show as `#12` and merge requests as `!12`.

![The Board with three GitLab issues in the Backlog column](images/gitlab-backlog.png)

If the issues can't be read, a banner says why and the Board keeps the last ones it fetched.

![The Board with a banner saying glab is not signed in, with the sign-in command, above the last issues fetched](images/gitlab-backlog-signed-out.png)

**Create from** has a **Merge requests** tab on GitLab Projects. Links to GitLab issues and merge requests attach to a message as chips, the same as GitHub's. Type `#` in the composer to find one.

![The Create from dialog on its Merge requests tab, listing four merge requests](images/gitlab-create-from.png)

![The composer list opened with #, showing GitLab merge requests and issues with their states](images/gitlab-references.png)

![A message being written with chips for issue #12 and merge requests !7 and !9](images/gitlab-chips.png)

Clicking an issue chip opens the issue in the Issues view, and a merge request chip opens in the browser. The view lists GitLab issues whether or not they are assigned, and you can edit them there. See [Integrations](integrations.md#the-issues-view).

## Copy sign-in

To give another Environment your GitLab sign-in, choose **Copy Sign-in to…** in the app menu and pick the row with the GitLab mark. The row reads **GitLab**, not the account name, because the copy sends the token `glab` is using at that moment. Type the host in **GitLab host** (gitlab.com unless your projects are on another one). Ensemblr reads the token from `glab` into memory, sends it over the app's encrypted connection to the other Environment (SSH or your Fleet) and has the other Environment run `glab auth login --hostname <host> --stdin`. It never saves the token on this computer or writes it to a log.

![The Copy sign-in dialog with GitLab selected, the GitLab host field and the computer to copy to](images/gitlab-copy-sign-in.png)

Three cases, all noted in the dialog:

- If `glab` signed in through the browser, the token expires within hours on the other computer, which gets no refresh token. Sign in there with `glab auth login` to keep access.
- If `GITLAB_TOKEN` is set for Ensemblr on this computer, the copy can carry that token.
- A `GITLAB_TOKEN` in the other computer's environment takes precedence over the copied one.

## What is unknown on older servers

Self-managed servers differ by version and by tier. Ensemblr asks each host for its version once a day and treats an endpoint that answers 403 or 404 as unsupported. What it has not asked about stays unknown, and unknown shows as unknown, never as zero:

- A server without approvals shows **Approvals: unknown**.
- A server without `detailed_merge_status` shows a plain merge state, without the reason.
