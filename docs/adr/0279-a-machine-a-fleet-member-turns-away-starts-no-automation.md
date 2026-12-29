# A Machine a Fleet member turns away starts no automation

Amended by [ADR 0316](0316-a-repository-can-have-an-automations-machine-of-its-own.md): a default Automations Machine with repository choices and shared-issue checks.

Applies to Ensemblr. Amends ADR 0276.

ADR 0276 lets a removed Machine run until it hears of its removal, and some Machines never heard. The user removes a sleeping Machine A on B and selects B. B, and every other member that knows, restarts before A wakes. Who still had to be told lived only in memory, and a restart queued the current members alone, so nobody tried A again. A wakes and asks. The members close the handshake on its key, ADR 0276 counts that as an answer, and A fires beside B for good.

A Machine that never sleeps could end the same way. When B can't dial A, A meets the refusal only in its own round of passing the list on, which wrote it to the log and did nothing more.

## Decision

### A Machine that isn't admitted starts nothing

A Machine notes each member whose handshake with it ends in "not admitted". While one of them is still a member of its list, `may_fire` answers `Held::TurnedAway` with their keys, before it looks at whom it waits for or whether it has asked. So the selected Machine starts no automation and picks up no issue. Settings, the CLI and a refused Run now name the members. One member is enough, whatever the others answer, because they may not have heard of the removal yet.

No other failure counts. A member on another Fleet wire version or another protocol version, or one that answers with an error, hasn't said that it doesn't know this Machine. The selected Machine goes on, so updating one Machine doesn't stop another. The wire version is checked before the key (ADR 0192), so a mismatch there leaves the note as it was. A rejected `Hello` or an error answer comes after the key was admitted, so it clears the note.

Every contact counts: the gossip's pass, the question after a start or a wake, and the tunnel the app asked for. The tunnel's request comes from a client, so it counts only when its key is a current member and it was dialed at that member's own endpoints.

A member's entry can list several addresses, and a hostname can resolve to several. Each is tried by itself, and a dial that connects nowhere ends the same way whether it ran out of addresses or of time: a version mismatch any of them showed, else a refusal any of them showed, else nothing that answered. So an address that never answers can't hide a refusal. The gossip's dial gets four seconds, inside the five that the question after a wake waits. No dial tries the address and port of this Machine's own listener, because an entry can list an address both Machines have, such as a container bridge's, and the Machine would turn itself away. Another port at such an address is still tried, since it may be a tunnel to the member.

A note is written in one place, under the Fleet's change lock, and only while the Machine is in the Fleet it dialed for. So a note never lands between a command's last check and its start, or in the next Fleet. A pickup asks again in the transaction that records its Session, so one that was still opening when a note landed isn't recorded. The code that dials only says how the handshake ended; whoever collects that writes it. With it goes what the dial knew when it began: which Fleet the Machine was in, and the refusal the member was noted for, if any. A dial takes both down before it takes this Machine's key. The list a departing Machine sends last is sent while it holds that lock, and notes nothing.

A handshake that passes takes the member off only for the refusal it saw when it began. Every refusal is counted as a new one, also one from a member that is noted already, so a handshake that was still being collected when a refusal came in clears nothing. The next try does, if the member lets the Machine in. A repeated refusal writes and pushes nothing. Only the members' keys are stored, and each one read back at a start counts as a refusal.

A refusal is noted before the tunnel tells the app it failed. A handshake that passed doesn't keep the app waiting for the change lock, because the member hangs up when no `Hello` arrives within a second. The note it may clear is written while the answer and the bytes go through, and with nothing noted it takes no lock.

Once a member is taken off, the Machine asks the whole Fleet again before it starts anything, since what it knows of the selection may be old by then. A round of asking during which a refusal was noted or a member was taken off doesn't count as having asked. A noted member waits with the others still to be told and is dialed again every minute. A member that hadn't heard this Machine joined therefore releases it about a minute after it hears.

The rule reads the set from memory, and `local_settings` keeps it too, so a restart while that member is asleep doesn't forget it. There is no table and no migration, and the store's `user_version` stays where it is (ADR 0275). Leaving the Fleet clears the set. For a member that is gone for good, the way out is to remove it from the Fleet.

### A member goes on telling a removed Machine

The transaction that stores a list which removes a Machine also stores that Machine's entry and the time, in `local_settings`. Every member does this, including one that learned of the removal from a merge. A Machine that left by itself is not stored: it knows. A restarted daemon queues these Machines beside the members.

A removed Machine counts as told once it was sent the `Merge` that removes it, even if the connection ends with no answer. Taking that list in makes it leave, and leaving ends the connection it would have answered on.

The entry also ends 30 days after the removal was noted. A Machine that heard from another member can't be reached again. One that never heard is turned away by whichever member it dials, and then starts nothing.

The Fleet's wire is unchanged. A key that isn't admitted still gets no byte.

### What a Machine that can't be reached is said to do

Settings said "Nothing runs until it is back" of a selected Machine it couldn't reach. That Machine may well be running, so Settings now says that this Machine can't reach it and that it may still be running automations.

## Limits

- **The caller can't tell a refusal from a connection that something else closed during the handshake.** A proxy, a member closing callers because too many arrive at once, another Machine that now has the member's address, or a member that left and joined again with a new key all look the same. In doubt the Machine starts nothing and names the member, until a handshake passes or the user removes the member. One such address is enough while none of the member's others connects.
- **A member that admits this Machine and then stops answering can stay noted a little longer.** The question after a wake gives up on it after five seconds without hearing how the handshake went, and the next try, a minute later, takes it off.
- **A Machine that never slept notices at its next round**, up to ten minutes after the removal. Until then it and a newly selected Machine can both fire.
- **A removed Machine that no refusing member can reach still runs.** If all of them are asleep when it wakes and it noted none before, it tries for 30 seconds and fires, as ADR 0276 has it.
- **Versions can hide a removal.** A removed Machine whose members all speak another Fleet wire version is neither turned away nor told. One on a release without this ADR counts a refusal as an answer until it is updated.

## Considered options

- **Treating every refusal as being turned away.** Rejected, because a Fleet that is halfway through an update would stop the selected Machine.
- **Telling a removed caller at the handshake that it was removed.** It needs a change to the Fleet's wire and answers a key that isn't admitted, which ADR 0192 rules out.
- **Requiring a member to admit the Machine before it fires.** A Fleet whose other Machines are asleep would never run anything.
- **A table for the removed Machines still to be told.** A migration raises `user_version`, which costs the release its rollback.
- **Dialing a removed Machine until it answers.** One that has left listens to nobody, so each member would dial it every minute for good.

## Consequences

`PROTOCOL_VERSION` goes from 92 to 93, one raise together with ADR 0280. `AutomationHost` and the refusal of a held start now carry the members that turned the Machine away.
