# A Machine that goes silent is noticed within 45 seconds, and its open Workspace closes

Applies to Ensemblr. Amends [ADR 0193](0193-the-ssh-route-runs-the-systems-ssh-and-the-other-machines-ensemblr-daemon-pipe-and-an-environment-is-known-by-an-id-its-daemon-mints.md). Amended by [ADR 0334](0334-a-wake-is-noticed-within-seconds-and-the-connections-it-left-dead-end.md): a wake is noticed within seconds, and the open Workspace waits 30 seconds. PS-527.

A Machine that falls asleep closes no connection. Over the Fleet nothing checked for that, so the app went on showing the Machine's Workspaces until TCP gave up on something it had sent. That takes many minutes, and on an idle connection it never happens. When the connection did end, the sidebar and the Board dropped the Workspaces, but the open one stayed selected with nothing behind it: a title, an empty chat, the composer and the dock.

## Decision

**The client asks a quiet daemon for a sign of life.** On a connection to another Machine, once nothing has arrived for 15 seconds, the client sends `Status`. If nothing arrives in the 25 seconds after that, the connection ends as if the daemon had hung up, and every subscription and request on it learns so. Any byte counts, not only the answer, because a large frame on a slow link holds back the answer behind it. The 25 seconds start when the question has left the app: a part of an upload or a Move is 4 to 8 MB, and on a slow link it leaves for minutes with the question queued behind it. What is sent after the question buys no time, or someone typing into a terminal of a sleeping Machine would keep it connected. The code is `Pulse` in `ensemblr-socket`. A `Dial` says through `can_go_silent` whether its route needs it, and every route does except the daemon's own socket on this Machine. Concierge's app only talks to the daemon on its own Machine, so it doesn't use `Pulse`.

**The open Workspace closes 10 seconds after its Machine is gone**, and the Workspace view shows the welcome screen. The Board, History, Issues and Settings stay. A Machine removed from the Fleet that has no SSH route counts as gone too. The app keeps the Workspace's chat tabs and unsent messages, and doesn't open it again by itself. A Workspace on this computer stays open while its daemon is away, because that daemon is only restarting or updating.

## Considered options

- **TCP keepalive in the daemon's tunnel.** On Linux it doesn't run while sent data is unacknowledged, which is the case when a request waits. Another option covers that on each system, but `socket2` and `rustix` wrap only Linux's, so macOS would need `unsafe`.
- **A ping of its own in the protocol.** It would raise the protocol version, and Machines on different versions can't connect. `Status` is there already, and answering it takes the daemon one small file read and a look at the network interfaces.
- **Close the open Workspace at once.** A Wi-Fi handover or a daemon restart would close it.

## Consequences

- An idle connection to another Machine carries one small request every 15 seconds.
- A Machine whose network is down for 40 seconds counts as gone, and is dialed again as before.
- An upload on a very slow link can still end the connection to a Machine that is awake. What has left the app may wait in the system's send buffer, up to 4 MiB on macOS, and at less than about 1.3 Mbit/s a full one takes longer than the 25 seconds.
- A connection that ended writes nothing more. A request still queued on it, whose caller was told that the connection dropped, doesn't leave when the Machine wakes.
- Over SSH the client notices before `ssh`'s own `ServerAliveInterval` does. That setting stays, because it ends the `ssh` process.
