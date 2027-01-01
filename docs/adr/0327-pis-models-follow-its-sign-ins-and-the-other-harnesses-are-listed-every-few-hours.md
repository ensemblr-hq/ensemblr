# Pi's models follow its sign-ins, and the other Harnesses' are listed every few hours

Applies to both apps. Amends [ADR 0094](0094-the-composer-names-the-harnesss-default-level-and-lists-every-harnesss-models-before-the-first-message.md), which has the daemon list models once, when it starts, and [ADR 0108](0108-ensemblr-stays-smooth-with-50-agents-and-every-phase-is-measured.md), which says nothing polls. PS-533.

Both daemons listed each Harness's models as they started and kept that list. A provider the user signed in to with `/login` in Pi stayed out of both apps until the daemon restarted or a new Pi chat began, and Concierge's Setup told the user to restart it. A new model from Anthropic, OpenAI or Meta waited the same way.

## Decision

**A change to Pi's own files lists Pi's models again.** Each daemon watches `auth.json`, `models.json` and `models-store.json` in Pi's home. The last one matters because some providers have no built-in list: Pi fetches theirs after the sign-in and writes it there. The watch is `HomeWatch` in `ensemblr-pi`, so both apps follow the same rules.

- It looks at each file's metadata and never at its contents. `auth.json` holds credentials (ADR 0089).
- It watches directories, not files: the home, the directory a linked file leads to, or the nearest ancestor that exists while the home doesn't.
- The files have to stay the same for a second. A sign-in and the list fetched for it then usually make one listing.
- A file of two bytes or less counts as missing. Pi writes `{}` into an `auth.json` it doesn't find, which would otherwise make the first listing set off a second. The lock Pi takes beside `auth.json` isn't one of the three files.
- A change that lands during a listing is listed after it. Pi 1.12.0 writes none of these files while it lists. One that did would be listed at growing intervals, up to ten minutes.

**Claude Code's, Codex's and Muse Code's models are listed again every four hours.** They keep no file that says a new model exists, so a timer is the only way to notice. Four hours is how often Concierge already replaces its warm spare (ADR 0023), and each spare lists Claude Code's models. Concierge's timer covers Codex and Muse Code, and Claude Code only when no spare listed it in that time: none starts while Ensemblr is installed, or with the spare switched off. A spare becomes a Chat, which is why Ensemblr keeps it from starting; a listing never does. It starts with a new Chat's Connectors, so a server that is off stays off (ADR 0056). A listing starts a process for a few seconds, sends no message and costs no API usage. It does run the user's hooks and MCP servers, which is why it isn't more frequent. This is the second exception to ADR 0108's rule, after Linear's (ADR 0238).

**A Harness stays usable while it is listed.** Ensemblr's probe used to drop Pi until its list was back. Now a Harness that runs keeps its readiness and its models until the new list arrives. If the listing fails or takes too long, the daemon logs it and the last list stays. An answer that the Harness is signed out, gone or has no model still counts.

**The newest listing wins over an older process.** A Harness process knows the models it started with, and reports them again with every turn. Both daemons now ignore such a report when the process is older than the last listing. Each new warm spare in Concierge counts as a listing of Claude Code's models.

**Open screens follow.** Ensemblr's daemon sends `HarnessesChanged` again when a list changed, even if no readiness did, and the app asks for the models again. Concierge's has a new update, `ModelsChanged`, and an open chat's options take the new models. Concierge's protocol version goes to 60. Ensemblr's wire is unchanged.

**A running Pi takes a model added since it started.** Pi answers "Model not found" for one. Our Pi extension now has a command, `concierge-reload-models`, that has Pi read its sign-ins and models again. After a refusal the driver sends it and asks for the model once more. That takes milliseconds, starts no turn, works while one runs, and keeps the process and its queue. The command is left out of the slash commands a user sees. A model Pi still doesn't find is refused as before.

## Considered options

- **Put Pi on the timer as well.** A sign-in would show up hours later, and the user is looking at the picker right after it.
- **Read `auth.json` to see whether a provider was added.** It would skip the listing that follows a renewed token, a few times a day. Neither app reads credentials.
- **List again when the app's window comes to the front.** It needs no timer, but each return to the window would start processes, and the command line would still see the old list.
- **Restart a running Pi as soon as the list changes.** Most chats never move to a new model, and the restart costs each of them its warm process.
- **Send the next message to a new process after such a refusal.** Built first, and dropped in review: between the old process and the new one, a Stop could be missed and two messages could swap places.

## Consequences

- A home moved away whole, or a linked directory on the way to it that is pointed elsewhere, is noticed only with the next change inside the watched directories. Watching every ancestor would follow all that happens in the user's home.
- A model menu that is open while the list changes keeps its rows until it is opened again.
- Pi renews its sign-in tokens in `auth.json`, so a chat on such a provider causes a listing now and then that finds nothing new.
- A provider key that Pi takes from an environment variable changes no file. It shows up when a daemon starts.
- Signing out of one provider removes its models with the next listing. After the last one, Ensemblr shows Pi as "No models", and Concierge keeps its last list, as before.
- The listing tasks would hold a daemon's store open as it stops. Concierge ends them with its stop signal, and Ensemblr's keep only a weak reference to the daemon's state while they wait.
