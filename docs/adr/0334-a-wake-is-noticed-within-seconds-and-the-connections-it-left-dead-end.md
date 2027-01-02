# A wake is noticed within seconds, and the connections it left dead end

Applies to Ensemblr and Concierge. Amends [ADR 0323](0323-a-machine-that-goes-silent-is-noticed-and-its-open-workspace-closes.md).

The clock that tokio's timers run on stops while a Machine sleeps, on macOS and on Linux. The 15 and 25 seconds of ADR 0323 were therefore counted in time awake, and a MacBook that woke held a dead connection to another Machine for up to 40 seconds more. A view first opened in that time failed once and stayed empty until the user left it or quit the app. The pauses between tries stood still too, and so did the 75 seconds after which Concierge's Sync push socket gives up.

## Decision

**A wake is read from two clocks.** `ensemblr_host::awake::slept` is the clock that counts sleep (`CLOCK_BOOTTIME` on Linux, `CLOCK_MONOTONIC` on macOS) less `std::time::Instant`. When it has grown by 5 seconds or more between two looks, the Machine slept. The Fleet's automation runner reads the same clock.

**A connection to another Machine looks every second.** After a wake it sends `Status` at once, even when a question from before the sleep is unanswered, and ends unless a byte arrives within 3 seconds. Any byte brings back the 15 and 25 seconds. It looks only once nothing is left to read, so bytes that arrived before the sleep don't count as the answer. As before, the wait starts when the question has left the app: each write ahead of it starts the 3 seconds again, so an upload that still moves keeps the connection, and one that has stopped ends it.

**A wake ends a pause.** `ensemblr_host::awake::rest` sleeps in steps of a second and returns early after a wake. The app uses it before it tries an unreachable Machine again, and Concierge before it opens its push socket again. Both then start their waits over.

**The open Workspace waits 30 seconds for its Machine**, up from 10. The connection now ends about 4 seconds after the wake, and Wi-Fi can take longer than 10 more.

**Concierge's push socket does the same.** After a wake it pings at once and gives the Sync server 5 seconds instead of 75.

**A view's first open tries again until its Machine answers.** A chat transcript, a Workspace's detail or a terminal that was first opened on a dead connection asked once and kept the failure. Each now asks again while the Machine is away, as the Review tools already did.

## Considered options

- **The system's wake notification.** GPUI has `on_system_wake`, but only the apps run GPUI. Concierge's daemon would need a second source, and the news would have to be passed down to each connection.
- **Shorter waits at all times.** 5 and 5 seconds would still take 10 after a wake, and would end healthy connections on slow links all day, which is what the 25 seconds avoid.
- **Closing `ssh`'s shared master when silence ends a connection**, so that the next dial logs in afresh. The master can outlive a connection that counted as silent, when the daemon hangs or the network takes a few seconds to return. Closing it would then ask for a password or a one-time code again.

## Consequences

- A process with a connection to another Machine wakes every second. The cost isn't measured against ADR 0108's budgets.
- A sleep shorter than 5 seconds isn't noticed, and the usual 40 seconds apply.
- A connection that survived the sleep ends when nothing arrives for 3 seconds, and is dialed again. That includes one whose upload is still draining from a send buffer over a slow link.
- Bytes that a relay on the way held from before the sleep, and passes on after the first look, count as an answer. The usual 40 seconds apply then.
- Over SSH alone, the next dial goes through the shared master, which may be as dead as the connection. The dial hangs until `ssh`'s own keepalive gives the master up (`ServerAliveInterval`, 3 times 15 seconds).
- A Machine that sleeps while a dial is under way, and not during a pause, waits the whole pause after that dial: up to 30 seconds in the app and a minute in Concierge.
