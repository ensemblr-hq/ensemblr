# A new Chat asks for its Account only once there are two

Partly supersedes ADR 0097. That ADR put an Account chip in the Composer and the Quick panel of every new Task as soon as the Machine had an Account. With one Account the chip offers that Account and This Machine only, and the user found it noise on every new conversation: they start almost every Chat in the Default Account.

## Decision

**The Composer and the Quick panel show the Account chip only once the Machine has two Accounts.** With one Account, or none, a new Chat or standalone Task starts in the Default Account, and there is no switching it before the first message. Settings still changes the Default Account. With two Accounts or more, the chip works as ADR 0097 describes.

**Everything else that asks for an Account still asks with one.** Creating a Project, an Automation outside a Project or a Skill asks which Account it goes in, and the move menus still offer This Machine only. These come up rarely, and with the chip gone they are how a user with one Account keeps a thing off the server.

## Considered options

- **Hiding every Account choice while there is one Account.** A user with one Account couldn't create a Project on This Machine only or move a Skill there without changing the Default Account first.
- **Keeping the chip with one Account, shrunk to its icon.** It would still be one more control on every Chat, which is what the user asked to lose.

## Consequences

- With one Account, the only way to start a Chat that never reaches the server is to make This Machine only the Default Account first. Moving a Chat there after its first message removes it from the server, but the server had it by then.
- `Accounts::offers_choice` still answers whether anything outside Settings mentions Accounts. The chips ask `Accounts::offers_chat_choice`.
