# The Workspaces' port range moves with a Channel variable

Amends ADR 0107 and ADR 0114.

Amended by ADR 0218, which removes the Dev channel and its port-range variable.

ADR 0107 keeps Ensemblr 0.2's environment, and with it one port per Workspace from 41000 to 41999. A NixOS firewall opens ports by range, and the user wants dev servers in a range of their own choosing so other devices on the network can reach them.

## Decision

**The daemon reads its Channel's port range variable once, when it starts.** It is `ENSEMBLR_PORT_RANGE` on Release and `ENSEMBLR_NEXT_PORT_RANGE` on Dev. It sits beside the Channel's other variables in `ensemblr_core::product`, so a client that starts the daemon passes it on. Its value is `FROM-TO`, both ends included and neither one 0, such as `50000-50999`. Unset or empty, Workspaces get 41000 to 41999 as before. A value that doesn't read stops the daemon with the Environment refusal, and its log names the variable.

**A Workspace keeps the port it has.** Only new Workspaces get ports from a new range. ADR 0107 makes a port stable while its Workspace exists, and a setup script may have written it into a file.

**The Nix modules set both sides.** The Home Manager module's `programs.ensemblr.portRange = { from; to; }` puts the variable on the daemon's user service and owns it, as it owns `ENSEMBLR_LOG`. The NixOS module's `programs.ensemblr.portRange.openFirewall`, with its own `from` and `to`, opens the range for TCP.

## Considered options

- **A setting in `config.json` and the Settings window.** It needs a key that 0.2's schema doesn't have (ADR 0107) and a row in a pane. The range follows the Machine's firewall, which the user keeps in the system's configuration beside the variable.
- **One name for both Channels.** Every runtime variable belongs to its Channel, so a Dev daemon started from a shell set up for Release reads none of Release's settings.
- **Moving existing Workspaces into the new range at start.** That changes `ENSEMBLR_PORT` under running dev servers and under files that hold the old port.

## Consequences

- After the range moves, older Workspaces keep their old ports until they are archived, and a firewall that opens only the new range blocks them.
- A range smaller than the number of live Workspaces makes the next new Workspace fail, and the log says every Workspace port is taken.
- On a Machine with the Home Manager module's user service, a client that finds no daemon, `ensemblr daemon pipe` included, starts that service and never a daemon of its own (ADR 0193), so the variable applies. A daemon that was already running keeps what it was started with until it stops.
- Release and Dev daemons on one Machine still choose ports independently, as before, and can give the same port to a Workspace on each.
