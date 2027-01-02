# A wake is noticed within seconds, and the connections it left dead end

Applies to Ensemblr and Concierge. Amends [ADR 0323](0323-a-machine-that-goes-silent-is-noticed-and-its-open-workspace-closes.md).

The clock that tokio's timers run on stops while a Machine sleeps, on macOS and on Linux. The 15 and 25 seconds of ADR 0323 were therefore counted in time awake, and a MacBook that woke held a dead connection to another Machine for up to 40 seconds more. A view first opened in that time failed once and stayed empty until the user left it or quit the app. The pauses between tries stood still too, and so did the 75 seconds after which Concierge's Sync push socket gives up.

## Decision

**A wake is read from two clocks.** `ensemblr_host::awake::slept` is the clock that counts sleep (`CLOCK_BOOTTIME` on Linux, `CLOCK_MONOTONIC` on macOS) less `std::time::Instant`. When it has grown by 5 seconds or more between two looks, the Machine slept. The Fleet's automation runner reads the same clock.

**A connection to another Machine looks every second.** After a wake it sends `Status` at once, even when a question from before the sleep is unanswered, and ends unless a byte arrives within 3 seconds. The 15 and 25 seconds come back once the daemon has answered two questions, because the first thing to arrive may have waited in a relay since before the sleep. It looks only once nothing is left to read, so bytes already here don't count as the answer. The wait starts when the question has left the app: each write ahead of it starts the 3 seconds again. A question that went out behind more than 32 KiB written since the daemon was last heard gets the 25 seconds, as that upload may still be in the buffers on the way. What is written after the question doesn't count, and bytes that were already waiting at the wake don't count as hearing the daemon.

**A connection being opened starts over.** A Fleet dial that a sleep fell into is dropped and made again, whatever it came to. So is the handshake on any route to another Machine, and the whole open starts over with it. Their time limits stood still, and an answer read before the sleep proves nothing now. An SSH dial is left to finish, since `ssh` may be waiting for a password, and its handshake after the wake shows that the link lives.

**A wake ends a pause.** `ensemblr_host::awake::rest` sleeps in steps of a second and returns early after a wake, and at once when the sleep fell into the try before it. The app uses it before it tries an unreachable Machine again, and Concierge before it opens its push socket again. Both then start their waits over.

**The open Workspace waits 30 seconds for its Machine**, up from 10. The connection now ends about 4 seconds after the wake, and Wi-Fi can take longer than 10 more. A wait that this computer slept during starts over.

**Concierge's push socket does the same.** After a wake it pings at once and gives the Sync server 5 seconds instead of 75. A push socket that opens also ends the wait the sync engine was in after a failed round.

**Views come back by themselves.** A first open that fails asks again while the Machine is away: a chat transcript, a Workspace's detail, a terminal, `config.json`, the setup checks, the Backlog, the compute queue and a document's reads. A transcript, detail or terminal whose feed a failed route ended, which a timer can't fix, opens again when the same client next connects. An Environment that gets a new client takes its open views with it. A refusal by the daemon stays final.

## Considered options

- **The system's wake notification.** GPUI has `on_system_wake`, but only the apps run GPUI. Concierge's daemon would need a second source, and the news would have to be passed down to each connection.
- **Shorter waits at all times.** 5 and 5 seconds would still take 10 after a wake, and would end healthy connections on slow links all day, which is what the 25 seconds avoid.
- **Closing `ssh`'s shared master when silence ends a connection**, so that the next dial logs in afresh. The master can outlive a connection that counted as silent, when the daemon hangs or the network takes a few seconds to return. Closing it would then ask for a password or a one-time code again.

## Consequences

- A process with a connection to another Machine wakes every second. The cost isn't measured against ADR 0108's budgets.
- A sleep shorter than 5 seconds isn't noticed, and the usual 40 seconds apply.
- A connection that survived the sleep ends when nothing arrives for 3 seconds, and is dialed again.
- A wake while a big upload is still in the buffers keeps the 25 seconds, even when the connection is dead.
- SSH stays slow. A dial goes through `ssh`'s shared master, which may be as dead as the connection, and hangs until `ssh`'s own keepalive gives the master up (`ServerAliveInterval`, 3 times 15 seconds). A sleep doesn't start it over. That is about a minute, for an SSH route and for a Fleet Machine that fell back to SSH.
- A Concierge sync round that was sending or fetching at the sleep is not cancelled. It can take up to 300 seconds to fail, and no other round runs until then.
