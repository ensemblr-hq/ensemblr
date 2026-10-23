# An Account can have an Alias on this Machine

The chips, the pickers and the sidebar's group headings name an Account by its email address, or by its server's host when two Accounts share an address (ADR 0097). A long address gets cut short in the Composer's chip, and two Accounts at the same company read almost alike. The user asked to give a Sync server a name of their own. A Machine has one Account per Sync server, so naming the server and naming its Account come to the same thing, and Concierge names the Account.

## Decision

**The user can give each Account an Alias on this Machine.** The daemon keeps it in `accounts.json` beside the Account and sends it as `AccountEntry.alias`. `Request::SetAccountAlias` sets it, trimmed, and a blank one takes it away. Each Account's card in Settings has an Alias field, with the email address as its placeholder, that saves on Enter or when the user leaves it. The CLI has `concierge account alias ACCOUNT [ALIAS]`, and wherever it takes an Account, an Alias names one too.

**Wherever the app names an Account, it uses the Alias.** That covers the Composer and Quick panel chips, the pickers, the sidebar's group headings and marks, the move dialogs and the warning about another Account's files. The line under an Account in a picker gives its address and its server's host, so the user can still tell which one it is. The cards in Settings keep the address as their title.

**The Alias stays on this Machine.** No event carries it, so no server and no other Machine sees it. Signing in again after another Machine signed this one out keeps it. Signing out removes it with the rest of the Account.

**Setting an Alias goes through while Computer use runs, as renaming a Task does.** It starts no work and reaches nothing new. Claude's pointer can already pick a new Task's Account directly, so a misleading Alias gives it nothing more.

## Considered options

- **Syncing the Alias to the Account's other Machines.** That needs an event about the Account itself, which no stream holds today. An Alias also labels the screen in front of the user, so setting it once per Machine is an acceptable cost.
- **An Alias on the Sync server instead of the Account.** With one Account per server both name the same thing, and the pickers and groups the user sees already list Accounts.
- **A length limit.** Project and Automation names have none, and the chip already cuts a long label short.

## Consequences

- `PROTOCOL_VERSION` goes up to 43.
- Two Accounts can share an Alias. The app shows both as they are, and the line under each in a picker still tells them apart.
- A daemon from before this change reads an `accounts.json` with Aliases, ignores them, and drops them the next time it writes the file.
