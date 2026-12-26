# A Fleet shares its Linear, Kaneo and Infisical accounts and its Secret rows

Amends ADR 0125, ADR 0189, ADR 0191 and ADR 0195. Amended by ADR 0276: the first transaction of leaving also turns the Machine's automations off. Amended by [ADR 0278](0278-a-repositorys-issue-links-are-picked-in-the-app-and-shared-with-the-fleet.md): the Issue links picked for a repository are shared as well, and a value is only ever sent at `revision` 1 or higher.

ADR 0125 keeps a Machine's accounts on that Machine, and ADR 0191 added a copy the user asks for. A user with four Machines connects Linear four times and types each Secret row four times, and a value changed on one Machine stays old on the other three. The Machines of a Fleet already trust each other fully (ADR 0190), and their daemons already pass the Fleet's list on (ADR 0195). This ADR has them pass on accounts and Secret rows too. ADR 0191 rejected that as "Keep sign-ins in step across the Fleet"; the user has now asked for it.

## Decision

### What is shared

**Every Linear, Kaneo and Infisical account of a member is shared with every other member.** There is no switch. Being in the Fleet is the consent.

**Secret rows of the app and of a Project are shared, unless the user marks one "Only on this Machine".** A Workspace's rows are never shared. A Project's rows are matched by its `origin`, normalised as ADR 0193 has it. A member without that Project holds its rows until it has it. A Project with no usable `origin` keeps its rows on its Machine.

**Nothing else is shared.** `gh`, `glab` and Harness credentials, the choice of Infisical account for a Project, approved and dismissed Infisical projects, Backlog dismissals and settings stay where they are.

**Disconnecting a shared account or deleting a shared row applies to the whole Fleet,** and the dialog says so. A member that is off applies it when it next hears from the Fleet.

### Identity and order

**An item is named by what the service or the user calls it, never by a local id.** An item is one shared account or one shared row:

| Item | Named by |
| --- | --- |
| Linear account | organization id |
| Kaneo account | address and user id |
| Infisical account | `site_url` and client id |
| Secret row of the app | variable name |
| Secret row of a Project | normalised `origin` and variable name |

**Each Machine keeps its own id for an account.** The issue caches, the keyring's keys and `infisical_choices` all use that id, and Linear's upsert already keeps it when an account is connected again. One id for the whole Fleet would mean rewriting all of those on the first sync, and nothing that crosses between Machines needs it.

**Each item carries a stamp, and the higher stamp wins.** A stamp is compared field by field, in this order:

1. `revision`: raised by one when the user connects, disconnects, sets or deletes the item.
2. Present beats deleted, at the same revision.
3. `renewal`: raised by one each time a Linear token pair is refreshed, and each time a member stores a received version in place of an account that no longer works or has lost its secret. It starts at 0 again with each new revision.
4. `fresh`: a time that stands for the credential's age, 0 for a row.
5. `by`: the key of the Machine that wrote the version. The key that sorts first wins, as in the Fleet's list.

Every Machine raises the highest `revision` it has seen, so a later change beats an earlier one whatever the clocks say. `fresh` is a clock's reading, and it decides only between two versions that nothing else orders. Both sides compare the same number, so a wrong clock can pick the other working account but can't make two Machines disagree.

A user change to an item already held here but still at revision 0 takes at least revision 2: another member may have shared the same account or row at 1 without this Machine having heard. This includes editing or deleting an unmarked own row before its move to shared storage. A newly added item takes revision 1. Deleting an own row that sits beside a shared one, or whose name the Fleet has already stamped, changes nothing on the other members.

**A deletion leaves its stamp behind.** The tombstone holds no value and stays for good, as the list's do. Connecting the account again takes the next `revision`, so it beats the tombstone. `renewal` ranks below `revision` for the opposite case: a member that was off and kept refreshing its tokens can't bring back an account the Fleet has disconnected.

### The exchange

**One exchange carries both directions, on the connection the caller opened.** A member with listening off can't be dialled, so everything it sends and receives has to fit in its own call. `fleet/gossip.rs` already dials, says `Hello` and sends `Merge`. It goes on like this:

1. The caller merges the list that `Merge` answers with. It stops here if that list no longer has the other side.
2. `Exchange { stamps, left_out }`: the caller sends the stamps of everything it can send, with no values, and the names of the rows it has but can't send. The answer has the items the caller lacks or holds in an older version, the names of those the caller has newer, and the names of those left out.
3. `Give { items }`: the caller sends what was asked for, or an empty list. This ends the exchange.

Each side then applies what it received, comparing against what it holds at that moment, under one lock. The other side must still be a member when values are packed for it and when its items are applied, under the same lock as a removal. A side that changed exchanges with the other members in turn, and an exchange that changes nothing sets off no other. A removed Machine still gets the `Merge` that tells it so, and never an `Exchange`. The daemon answers `Exchange` and `Give` only on a Fleet connection. On its own socket they are refused.

**It runs with the list's gossip.** That is 500 ms after a change to the list or to an item, at start, when a keyring that was locked or late starts to answer, and 60 s after a member couldn't be told. Every member also exchanges with the others every ten minutes. Without that, a change made elsewhere would never reach a Machine that nobody can dial. Two members in step trade only stamps.

**The items of an exchange don't depend on each other.**

- **What can never be sent isn't offered:** an account that is Reconnect required, and an item whose value is gone from the keyring. A member that has the item sends its own version, in every exchange until it is stored. To know what is missing, a daemon reads each value once from its keyring and keeps it in memory.
- **A missing value is filled again** unless the version received is older. Where either version was never shared, any version with a value is taken.
- **An account that needs reconnecting takes any version with another refresh token or key,** whatever its revision. One that was refused before it was shared takes any shared version. Where the received stamp doesn't already win, the version is stored at the held revision with the next renewal. A repair isn't an act of the user, so it never raises a revision that was already shared, and a disconnect one revision up still wins. A tombstone is ordered by the stamps, as for any account. So is a version with the same refresh token or key, so two members that hold one refused pair raise nothing.
- **Known limit: a repair can put an older Linear pair over a newer one.** A takes C's working pair in place of its refused one and stores it with a higher renewal. If A goes to sleep before C hears that stamp, and C refreshes in the meantime, A's stamp still outranks C's when A wakes. C then takes back the pair it had already replaced. More than 30 minutes after the replacement Linear may refuse it (see below), and connecting once repairs every member. It takes A leaving within about a second of the exchange.
- **What can't be read or applied right now is left out and named.** The others go through, and what changed is passed on. A row whose value is gone is named too. A failed read never stands for a missing item: a table that can't be read, or an account record that can't be decoded, refuses the whole exchange.
- **A named item stays at `revision` 0 where it wasn't shared yet.** The Fleet's version hasn't been heard, and only from 0 does a Machine keep its own as the first sync promises. If no member has the Fleet's value for a row any more, it stays that way until the user sets the row on a Machine that holds its stamp, or often enough on another to pass its revision. The same goes for a Linear or Kaneo account that waits for a running sync or call before it is replaced: the exchange names it as left out, and it is applied once that ends.

### The first sync

**What a Machine had before it shared anything is not yet the Fleet's.** It has no stamp in the store and is offered at `revision` 0. **A value is only ever sent at 1 or higher:** before a Machine sends a value of its own, it stamps the item 1 in its store and moves an own row to where shared rows are. If an answer is then lost, both sides still hold the same revision. A Machine that hears of a tombstone or of the Fleet's version before it has sent its own still meets it at 0. A received item at 0 is refused. The same rule covers the first sync after the update and a Machine that joins later with accounts of its own.

- **Accounts.** The most recent one is kept. No table records when an account was last connected, so `fresh` stands in for it: when the access token expires for Linear, when the session expires for Kaneo (an API key, which doesn't expire, beats a session), and when it was added for Infisical. If the joining Machine's account is the more recent, it takes the `revision` after the Fleet's and replaces it. If the Fleet's account is Reconnect required or has lost its secret, a joining Machine's working one replaces it whatever their ages.
- **Secret rows.** The same value on both sides becomes one shared row. Of two different values, neither shared yet, one becomes the Fleet's, by the order of the stamps. The other Machine keeps its own, marked "Only on this Machine". No lock is held while calling the other Machine. When one of them is already the Fleet's, only the other is marked.
- **An old tombstone doesn't delete them.** The joining Machine's own item takes the next `revision` and is kept.

One more case would overwrite something the user typed. Two Machines can each share a row of the same name with a third before they meet, or set one while they are apart. Both rows are then at `revision` 1. The stamp decides which is the Fleet's, and the Machine whose own row lost keeps it, marked "Only on this Machine". If this Machine no longer has the Project, there is no own place for that copy: the losing value is lost. The daemon logs that limit without the row's name.

**A row's place says whether it is shared.** Shared rows are stored apart from the Machine's own: under the app, or under an `origin` instead of a Project's id. A process gets the shared app rows, the Machine's own app rows, the Project's shared rows, the Machine's own Project rows and the Workspace's rows, a later one winning by name. A row marked "Only on this Machine" therefore covers a shared one of the same name. A Project cloned later finds its rows waiting, and removing a Project leaves its shared rows alone.

### Linear's tokens

**The Fleet has one Linear authorization per organization, and its newest tokens win.** The client id travels with the tokens, since `app.linear.clientId` can differ between Machines and a refresh needs the one the authorization was made with. An account from before the migration has no stored client id. It uses this Machine’s configured client id, the one it used before the update, and keeps that id when first offered or refreshed. If the configuration has changed since that authorization was made, the user may have to connect again. Tokens are refreshed only when something needs them, as today:

1. Ask: run the exchange with every other member at once, five seconds each.
2. If a newer pair came back, use it and stop.
3. Otherwise refresh with the newest pair here, and store it with `renewal` raised by one.
4. Pass the new pair on at once, without the 500 ms wait. Nothing waits for the members' answers.

**One pure function in `ensemblr-core` decides whether a Machine may refresh.** `refresh_step` takes how many other members there are, how many were heard about this account, and whether Linear has refused the refresh. It answers `Refresh`, `Wait` or `ReconnectRequired`:

| Linear refused it | Every other member was heard about it | Answer |
| --- | --- | --- |
| no | either | `Refresh` |
| yes | no | `Wait` |
| yes | yes | `ReconnectRequired` |

Being heard means that no newer pair for this account can still be there. A member that is off, on another `PROTOCOL_VERSION` or without a keyring that answers wasn't heard. Neither was one that left this account out, or whose pair this Machine couldn't store yet. Trouble with any other item doesn't count.

**The pair is one keyring entry.** The access and the refresh token are written in one step, by a sign-in, a refresh and an exchange alike, so half a pair can't exist. An account from before this change is read from its two old entries until the next pair is written, which deletes them. A refresh stores its result unless the refresh token it sent has been replaced meanwhile. Only the pair decides that: a stamp can rise while Linear answers.

**A waiting account is a state of its own.** The Integrations pane shows it as waiting for the Fleet, and nothing asks Linear for it. A newer pair ends the wait. So does an exchange that reaches every other member and brings nothing, which makes it Reconnect required. The user can also connect it again at once. That new account reaches every member and repairs it on all of them.

**Two members that refresh at the same time get the same pair.** Linear documents that a refresh token used again within 30 minutes returns the replacement pair. The stamps then differ only in `fresh` or `by`, and either is right.

**Two things about Linear are unverified.** Its documentation says nothing about them, and nobody has tested them:

- What a refresh token does when it is used again more than 30 minutes after it was replaced. This happens when a Machine holding an old pair can't reach any member that has the new one. Linear may refuse it, and the account waits. In the worst case Linear ends the whole authorization. The account then becomes Reconnect required on every member, and connecting it once, on any of them, repairs them all.
- Whether revoking one authorization ends the same user's others. Ensemblr therefore never revokes an authorization that a newer one replaced; it leaves it to expire. Disconnecting still revokes, once, on the Machine where the user did it. In the worst case that also ends an authorization outside this Fleet.

**If Linear turns out to end the authorization, `refresh_step` gets stricter:** `Wait` instead of `Refresh` until every other member was heard. No old pair would be used again. The cost is that a single sleeping laptop stops Linear on every other member within 24 hours, the life of an access token, until it wakes or is removed from the Fleet.

### Leaving

**A Machine that leaves the Fleet forgets every shared account and row,** the ones first added there included. What it never shared stays, with the rows marked "Only on this Machine". Nothing is revoked and no tombstone is written, so the other members keep everything. It happens in this order:

1. One transaction stores the list that removes this Machine and deletes the shared accounts, their caches and the shared rows from the local tables. From here on nothing can find a shared token, since a token is only ever looked up through its account.
2. `leave()` deletes the values from the keyring, item by item, and then the stamps, which name what to delete.
3. The Fleet key and the list go last, as today.

A daemon that stops before step 1 is still a member. One that stops after it has no shared account to use, and finishes the other steps when it starts, because its own key is among the list's tombstones. If the keyring doesn't answer, the Machine still leaves. The stamps stay as the list of what is left to delete, and the daemon tries again when the keyring answers. A refresh that was under way checks under the lock that its account still exists before it stores a pair.

**The dialog that removes a Machine lists what to revoke if that Machine is lost.** A lost Machine never hears that it was removed, and it keeps its copies. For Linear, disconnecting and connecting again is enough. A Kaneo API key or session, an Infisical client secret and the values of the rows have to be replaced where they came from.

### Keyrings and secrets

**An exchange never opens a keyring.** It asks whether one answers, so no unlock prompt appears because another Machine called. A member whose keyring doesn't answer refuses the exchange. Issue links are exchanged all the same: they are in no keyring (ADR 0278). macOS has no safe call that reports the Keychain's lock state, so the daemon asks it to unlock with prompts switched off, which succeeds only when it is unlocked already. A Keychain that locks between that question and a read, or an item whose access list doesn't admit the daemon, can still prompt. A received value goes to the keyring first, and its row and stamp follow in one transaction. A keyring that fails in between leaves the old stamp, and the next exchange brings the value again.

A row move records its source key in the existing item record in the same transaction that removes its own row. Upkeep deletes that key only when no own row still names it, and clears the cleanup metadata afterwards. The source survives a refused deletion, a restart, a newer version of the row and leaving. Listing process rows and reading their values, including remembering them for redaction, hold the items lock together.

A daemon that stops between the keyring and the transaction of an account it receives for the first time leaves a value in the keyring that no table names. The next exchange stores the account under a new id. The stray value stays, and leaving the Fleet doesn't find it.

**A value is in four places and no others:** each member's keyring, or the file store its user accepted; the daemon's memory, in types whose `Debug` hides them; a `Give` or an `Exchange` answer, inside the Fleet's encrypted connection; and the environment of a process that is meant to have it. Stamps, names and lengths are in the local tables. No table holds a value or a hash of one, since a hash would let anyone test guesses against a short secret. Logs and errors name an item's kind and its Machine, and nothing more.

**No agent gets a way in.** Both sockets turn away an agent's processes (ADR 0237), and the Control layer gets no operation for any of this.

### In the app

- The Integrations pane says the accounts are shared with the Fleet, and marks one that waits. The app posts one notice after the first sync.
- A Secret row shows whether it is shared or "Only on this Machine", and can be switched without typing the value again. Marking a shared row keeps a copy of its value here and leaves the Fleet's alone. Sharing a marked row makes its value the Fleet's, in place of any other of that name, and the app asks first when there is one.
- "Copy Sign-in to…" stays for `gh`, `glab` and Environments reached only over SSH. It no longer offers Linear, Kaneo or Infisical for a target in the same Fleet.

## Considered options

- **ADR 0191's copy only.** No token moves unless the user asks. Every change has to be repeated by hand on each Machine, which is what the user wants to stop doing.
- **One Linear authorization per Machine.** No Machine could spoil another's tokens. Each Machine needs its own trip through the browser, a new Machine starts with nothing, and Linear lists one authorization per computer.
- **A switch per Machine or per account.** A member can already open a terminal on any other (ADR 0190), so a switch would protect nothing. It would add states in which two Machines differ on purpose.
- **Sync through the app.** Daemons would stay apart, as ADR 0189 had them. Nothing would sync while no app is open, and a headless Machine would be left holding expired tokens.
- **Order by wall clock.** One counter fewer. A Machine whose clock runs ahead would win every change until the clocks caught up.
- **A quorum, a lease or an elected member that refreshes.** Only one Machine could use a refresh token. Any of them stops Linear when the wrong Machine is asleep, and a Fleet of two has no majority.
- **Send every item in every exchange.** One message fewer. Each call would read every secret out of the keyring and send it, mostly to a member that has it.

## Consequences

- Secrets are at rest on every member, so the least protected Machine sets the level for all of them. A headless member with the file store holds the Fleet's accounts and rows where anyone who can read the user's files can read them. A member could already ask another for most of these secrets, so the reach between members doesn't change.
- Daemons now exchange data of their own. ADR 0189's line that they never talk to each other holds for Workspaces, Sessions and agents.
- A member that was off, or a lost Machine that hasn't heard it was removed, can still refresh the shared pair. Disconnecting Linear and connecting it again ends that.
- `PROTOCOL_VERSION` goes up, so members share only once each has updated. Until then an outdated member counts as not reached, and a refused refresh waits instead of asking to reconnect.
- The store gets a migration, so an older daemon can't open it after the update.
- When each of two Fleets already shares items and a Machine joins them, both sides have revisions of their own and the higher one wins. A row's losing value is gone unless the revision was still 1.
- Two Machines that both change a shared row while apart end up with one of the two values, and the other is lost.
- When two Machines with different values for a row each meet a third at the same moment, during a first sync, both have shared theirs at 1 and the stamps decide. The value that ends up marked "Only on this Machine" can already have reached the third one. No value is lost.
- A Machine that shared an item in an exchange that broke off counts it as shared. If it leaves before another exchange, it forgets an item no other member has.
- A Machine keeps its own item over an old tombstone only while it hasn't shared that item. If it first meets a member that never heard of the deletion, its item becomes the Fleet's at 1, and the tombstone deletes it once the member that holds it is back. The value is lost.
- An exchange that broke off on a version before migration 27 can leave a member with an item at 1 or higher while the Machine that sent it has no stamp. If that member then deletes it, the sender counts as a joining Machine at the next exchange, and the deleted item comes back on every Machine. The migration can't tell such an item from one that was never shared.
- A Project whose `origin` changes no longer finds the rows shared under the old one. They wait there, and pointing `origin` back shows them again.
- When Linear's tokens need a refresh and a member is asleep, the request that needed them waits up to five seconds. That happens about once a day.
