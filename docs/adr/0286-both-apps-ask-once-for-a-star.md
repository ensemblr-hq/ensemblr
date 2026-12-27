# Both apps ask once for a star on GitHub

Applies to Ensemblr and Concierge. Refines ADR 0266.

The repository is public and holds both apps. Stars help people find it, and nothing in the apps mentions them.

## Decision

**A dialog in the middle of the Main window asks for a star.** It has two ways out: **Star on GitHub** opens the repository in the browser, and **No thanks**, Esc or a click outside closes it. Either one is the user's answer, and the app doesn't ask again. The dialog, its words and the repository's address are `ensemblr_ui::star_invite`, the same in both apps. Each app adds only its name and its logo.

**A release can ask everybody once more.** `star_invite::ROUND` is a number. Each app keeps the round its user last answered and asks while that is lower. Raising `ROUND` by one asks again, those who starred included, since the app can't tell who did. Leaving it alone asks nobody twice.

**It never shows on the app's first launch, nor in a launch that showed setup.** That covers the time after setup as well as during it, so the earliest is the second launch. An app that finds its layout file as it starts has been launched before. The first launch writes that file at once. Setup is Ensemblr's first-run wizard and Concierge's Setup screen: once either has shown, also when the user opens it again, the app stays quiet until it quits. The dialog also waits while Settings, a cutover review or another dialog is up, and follows as that closes.

The answer is written as it is given, so an app quit at once still remembers it. It is view state, so it lives in the app's layout file beside "the tray was explained" and not in the daemon (ADR 0105). A user of both apps is asked by both, since they meet only through the Bridge (ADR 0112).

A dialog's second button may now say something other than Cancel (`Dialog::decline`). Cancel fits an action the user started. This one the app started.

## Considered options

- **A toast in the corner.** The update notice is one. The user wanted the question where it is seen and answered.
- **Keep the app version of the answer** and ask again when it changes. Every release would then ask unless someone stopped it.
- **Ask `gh` whether the user has starred.** It needs a signed-in CLI and a request to GitHub on each start, to save one click.
- **Ask after some amount of work,** such as the first merged Workspace. That interrupts work, and each app would need its own measure.

## Limits

- A window closed under the dialog is no answer, so the next launch asks again.
- Concierge wrote its layout file only on a change until now. Someone who never changed one is asked a launch later.
- Deleting the layout file forgets the answer.
