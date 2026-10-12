# Settings edits the sandbox's hosts, and the daemon writes sandbox.json

ADR 0017 has the user list extra hosts for Folder access under `network.allow` in `sandbox.json`, and an MCP server's hosts under its exception in `mcpServers`, by hand. Nothing in the app pointed at the file except the notice a Task shows when MCP servers don't start. A Run of the "Howdy" Automation couldn't reach Linear because the proxy answered `mcp.linear.app` with a 403, and the agent in the Run found nowhere to allow it. THE-266 adds a Network section to Settings that lists the hosts and edits them, which means the app now writes a file the user owns.

## Decision

**The daemon writes `sandbox.json`, and only its hosts.** `Request::NetworkSettings` answers `Response::NetworkSettings` with the file's path, where it links to, whether the daemon can write it, why it can't be read, the built-in hosts (`CLAUDE_HOSTS` and `FOLDER_ACCESS_HOSTS`), the user's own hosts and each MCP server's exception. `Request::SetNetworkSettings` replaces `network.allow` and the `hosts` of each server it names. A server it leaves out keeps its hosts, and a server the file has no exception for is refused, so the request can't create one. Everything else stays as the user wrote it: a server's `read` and `write` paths, `~/` included, and the order of the keys. The daemon reads the file again for every request, as a Task does each time its `claude` starts, so editing it by hand still works.

**A write replaces the file in one step.** The new text goes to a file beside the old one, is synced, gets the old file's mode (`0600` for a new file) and is renamed over it. When `sandbox.json` is a link, the daemon replaces the file the link leads to and the link stays. Writes are serialised, from reading the file to the rename, so two changes can't drop each other's hosts.

**The daemon doesn't write a file it can't own or can't read.** A file that leads into `/nix/store`, as home-manager's `xdg.configFile` makes it, or that has no write permission, is read-only: Settings shows the lists without controls and says where the file comes from. A file that isn't valid JSON for `sandbox.json` is never written over, since that would lose what the user wrote. Every Task below Full access already fails to start with it ("Couldn't read the sandbox settings"), so Settings shows the error and offers to open the file.

**Core reads a host, so Settings checks one as it is typed.** `HostPattern` moves from `concierge-sandbox` to `concierge-core`, as ADR 0044 moved schedules, so the proxy and both UIs agree on what an entry means. `HostPattern::advice` says what is worth knowing before saving: a `*.` wildcard leaves out the name itself, a wildcard over a shared CDN or hosting service (`SHARED_SERVICES`, such as `*.cloudfront.net`) reaches everyone's sites on it, and `*.com` covers a whole top-level domain. Advice never blocks a save. `HostPattern::covers` lets Settings say when a built-in or listed wildcard already covers an entry. The daemon checks every host again and refuses one that isn't a host name, a wildcard or an address.

**The notice links to Settings, with the refused hosts.** A Task's notice can carry a remedy. The one about MCP servers that didn't start below Home access carries `NoticeRemedy::NetworkSettings` with the hosts the Task's proxy had refused by then, so the UI can open the Network section with them ready to add. Each proxy remembers the first 16 hosts it refused for their host, not their port, once each. The notice leaves out Claude Code's telemetry to Datadog (`CLAUDE_TELEMETRY_HOSTS`), which ADR 0017 refuses on purpose and nobody should add. The event log keeps the remedy under the notice's `remedy`; a notice recorded before this has none. The proxy's 403 now tells the user to add the host in Settings, under Network, or to raise the Task's level. At Sandboxed it says that only Claude's own hosts are reached there.

**A running Computer use session holds the hosts back.** `SetNetworkSettings` widens every Task's next sandbox, and Claude's pointer could make the change in Settings, so the daemon refuses it while a session runs, as it refuses new defaults (ADR 0040).

**`concierge network` shows and changes the same lists.** Without a command it prints them with the line about ports. `concierge network add` and `concierge network remove` take hosts, for the user's own list or, with `--server`, for an MCP server's exception, and print the advice for each added host.

## Considered options

- **Keeping the app's hosts in a file or store of its own, merged with `sandbox.json`.** It would work when `sandbox.json` is read-only, but a host could then come from two places, and a user who writes the file with Nix would find hosts the daemon added that their configuration doesn't show.
- **Writing through a read-only link by replacing it with a file.** home-manager refuses to activate over a file it didn't make, or replaces it, so the change would disappear at the next rebuild or block it.
- **Checking hosts only in the daemon.** Every keystroke would be a round trip, Settings would have nothing to say while the daemon is down, and the Mac app would need its own copy of the advice. ADR 0044 turned this down for schedules for the same reasons.
- **Creating an MCP server's exception from Settings.** It needs the server's name, and a server's paths can't be edited yet, so a new exception still starts in the file.
- **Letting Sandboxed take the user's own hosts.** ADR 0017 keeps Sandboxed to Anthropic's hosts so that WebFetch and everything else in the sandbox can't reach the web. An MCP server's exception stays the way to give a server a host at Sandboxed.

## Consequences

- `PROTOCOL_VERSION` is 16. `EntryKind::Notice` has `remedy`, which defaults to none.
- `concierge-sandbox` turns on `serde_json`'s `preserve_order`, so a rewritten file keeps the user's key order. It doesn't keep their indentation or line breaks: the daemon writes JSON pretty-printed with two spaces.
- A hand edit that lands between the daemon reading the file and renaming the new one over it is lost. The window is one read and one write.
- `HostPattern` no longer derives `Deserialize`. `sandbox.json` reads its hosts through a helper in `concierge-sandbox`'s `config`.
- Hosts added in Settings reach Tasks and Runs from the next time their `claude` starts. One that is running keeps the sandbox it started with.
- The Mac app gets the same section in phase 15, through the same requests.

Update (ADR 0063): The Mac app is this same GPUI app, so what this ADR left for the Mac app needs no work of its own.
