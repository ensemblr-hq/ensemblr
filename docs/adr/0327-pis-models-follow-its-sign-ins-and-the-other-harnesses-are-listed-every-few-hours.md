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

**Claude Code's, Codex's and Muse Code's models are listed again every four hours.** They keep no file that says a new model exists, so a timer is the only way to notice. Four hours is how often Concierge already replaces its warm spare (ADR 0023), and each spare lists Claude Code's models, so Concierge's timer covers Codex and Muse Code only. A listing starts a process for a few seconds, sends no message and costs no API usage. It does run the user's hooks and MCP servers, which is why it isn't more frequent. This is the second exception to ADR 0108's rule, after Linear's (ADR 0238).

**A Harness stays usable while it is listed.** Ensemblr's probe used to drop Pi until its list was back. Now a Harness that runs keeps its readiness and its models until the new list arrives. If the listing fails or takes too long, the daemon logs it and the last list stays. An answer that the Harness is signed out, gone or has no model still counts.

**The newest listing wins over an older process.** A Harness process knows the models it started with, and reports them again with every turn. Both daemons now ignore such a report when the process is older than the last listing.

**Open screens follow.** Ensemblr's daemon sends `HarnessesChanged` again when a list changed, even if no readiness did, and the app asks for the models again. Concierge's has a new update, `ModelsChanged`, and an open chat's options take the new models. Concierge's protocol version goes to 60. Ensemblr's wire is unchanged.

**A chat can move to a model its process doesn't know.** Pi answers "Model not found" for a model added since it started. Concierge already started such a process again before the next message. Ensemblr now does too: the change is accepted, the turn at work finishes, and the next message, queued ones included, goes to a new process that resumes the conversation. A model the Harness doesn't offer is still refused.

## Considered options

- **Put Pi on the timer as well.** A sign-in would show up hours later, and the user is looking at the picker right after it.
- **Read `auth.json` to see whether a provider was added.** It would skip the listing that follows a renewed token, a few times a day. Neither app reads credentials.
- **List again when the app's window comes to the front.** It needs no timer, but each return to the window would start processes, and the command line would still see the old list.
- **Restart a running Pi as soon as the list changes.** Most chats never move to a new model, and the restart costs each of them its warm process.

## Consequences

- Pi renews its sign-in tokens in `auth.json`, so a chat on such a provider causes a listing now and then that finds nothing new.
- A provider key that Pi takes from an environment variable changes no file. It shows up when a daemon starts.
- Signing out of one provider removes its models with the next listing. After the last one, Ensemblr shows Pi as "No models", and Concierge keeps its last list, as before.
- The listing tasks would hold a daemon's store open as it stops. Concierge ends them with its stop signal, and Ensemblr's keep only a weak reference to the daemon's state while they wait.
- With Concierge's warm spare switched off, Claude Code's models there come from Tasks alone.
