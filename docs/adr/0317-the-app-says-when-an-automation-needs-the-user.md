# The app says when an automation needs the user, from what each Machine already knows

Applies to Ensemblr. Amends ADR 0276, ADR 0280 and ADR 0315.

An automation that stopped working said so only on its own repository's page. To see all of them the app had to ask every Machine, and the answer to `Overview` worked out each repository's name first, which reads `git` and can reach a forge. The daemon keeps 50 runs of an automation and showed one.

## Decision

**`Overview` looks nothing up.** It answers from what the Machine has already read, so it can be asked on every connection. A repository's name not worked out yet stays unknown until the repository's page asks. ADR 0280 is unchanged for that page and for turning a pickup on.

**You → Automations lists every repository that declares an automation**, on every connected Machine, with its Machine, what it does now and its latest run. The reason comes from the same function as the row on the repository's page. The list has no switches.

**The runs dialog lists every run that is kept**, by day, with empty pickup runs in a row folded into one.

**The app decides when to tell the user, not the daemon.** It tells when an automation that is on can't run for five minutes, when one starts to fail, and when a merged one is ready to turn on. Each is said once, and again only after the automation was seen working. What was said is kept by the app, by Environment, Project, automation and cause, in a file beside its layout; that one was ready is kept by the repository's `origin`, so moving a repository to another Machine doesn't say it again. A cause is kept with its tracker or its kind of hold, so Kaneo signed out after Linear is said too. How often a cause is said depends on whose it is:

- **The Machine's** is said once for the Machine, whatever repositories it stops: no Machine chosen, a sign-in, a missing tool, a member that doesn't let it in, and work whose issues can't be told.
- **The repository's** is said once for each repository, and never held back because another one on that Machine was told the same: no issues linked, links that take nothing, a git remote that can't be read or fetched, no clone on the Machine, and issues shared with another repository. Automations of one repository that start to fail in the same look are one notice too, and one that fails later has its own.
- **The automation's own** is said of each: what it runs, the issue links or the repository changed since it was turned on, or its status or label isn't there. Each of those has a fix of its own.

An automation that stops later for a cause already said of another one of the same owner, which still holds, is only noted. A failed fetch is said once a second run in a row failed to fetch, since a Machine that wakes has no network yet. The repository's page and the overview say it at once.

Machines are told apart by Environment, not by name. What was said of a Project is forgotten once its Environment answers and no longer lists it. A Machine that is asleep, unreachable, connecting, asking the Fleet or waiting for another to stop never causes a notice and never clears one, while a hold only the user can end does cause one.

**The daemon reads a repository's automations again when its base moves**, also when nothing is on there. Without that, no app would hear that an automation was merged. It looks when it closes out a merge, when the watcher sees the base's remote-tracking ref move, whoever fetched it, and when a Workspace starts to be watched. It compares the fetched tip with the commit it read last, so one commit is read once. It takes that tip without asking the remote; only a merge closed out with `update_base_after_merge` off is fetched first, before the Project's gate is taken. There is no timer, so a merge made elsewhere is found at the next fetch of the base. A Project that declares nothing gets no automation checkout.

**The one-time notice of ADR 0276 is gone.** After the update from a release where every Machine could run automations, "can't run" says that no Machine is chosen.

**A repository read for the first time announces nothing.** `Overview` lists every Project that was read, those that declare nothing included, and leaves out the ones that weren't. An app takes in the first list it hears of a clone silently.

A daemon table of notices was turned down: it would need its own requests and clean-up for something only an app shows. So two apps can each show the same notice, as they do for Sessions.

**A pickup's Workspace carries its pickup.** The Board and the sidebar mark it, and the Backlog names it on an issue a batch holds. The app joins that from the Workspaces of every Machine. The Issues view opens the Workspace that holds an issue, and makes no second one. A Workspace's pickup carries the pages and the forge's ids of its GitHub and GitLab issues, so an issue is still found after its repository was renamed (ADR 0271). A Workspace whose pickup start was interrupted holds no issue while it has no Session, neither there nor for Linear's Work on issue. It keeps the pickup's mark and its links.

**A known limit.** Say a repository is renamed on the forge while the Machine that holds one of its issues is away. That Machine's last word has the old name, and a Board card no longer carries the forge's id, so dragging the card or creating a Workspace from it can make a second one, with an unsent draft. A different issue that takes the old name and number is held back instead.
