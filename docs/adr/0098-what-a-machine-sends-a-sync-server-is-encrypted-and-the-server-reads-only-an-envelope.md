# What a Machine sends a Sync server is encrypted, and the server reads only an envelope

Supersedes ADR 0065's plaintext server. ADR 0065 let the Sync server read every Task so that it could render Published copies and pass a shared Task's events to Collaborators, which left whoever runs the server able to read all of it. THE-310 changes the requirement: nobody who runs a server, the operator included, may be able to read what it holds. Nothing has shipped, so no server holds plaintext that has to carry over. Servers start empty, and each Machine pushes its events again, encrypted.

## Decision

**The Machine encrypts every payload and every blob before it sends them.** The server reads an envelope and nothing else. The envelope says which Machine wrote the event, its sequence number and clock reading, its Task, the thing it is about, which key encrypts it, and what the server needs to pass shared Tasks on (ADR 0086): whether the event starts a Task, which Account it invites or removes, the Task keys sealed for them, and the blobs it names. The event's group and kind are inside the encrypted payload. The thing an event is about is the id of its Task, Project or Automation, or for a Skill its name hashed with a key only the Account has, so a server can remove a moved thing for good (ADR 0097) without learning what it is. The store on the Machine keeps events in plaintext, as it does today.

**Each Account has one Account key, and the keys that encrypt events come from it.** The Machine that makes the Account makes 32 random bytes. Every other key comes from them through HKDF-SHA256:

- a Task key for each Task and epoch, for the Task's events,
- a Project key for each Project, for the Project's own events and those of its Automations and their Runs,
- an Account events key for Automations and Runs outside a Project, and for Skills,
- the Account's X25519 key pair for Collaborators, the same on every Machine of the Account,
- a key for each Published copy.

**Events are encrypted with AES-256-GCM-SIV, with a nonce taken from the event's Machine and sequence number.** A retried batch then encrypts to the same bytes, so the server's conflict check can still compare what it holds with what it gets (ADR 0073). The envelope is the associated data: a server that changes a fact in it, or moves a payload to another event, makes the payload unreadable rather than wrong. The store records which epoch of its Task's key an event is encrypted with when it writes the event, so encrypting the event again after the key changes gives the same bytes too.

**A blob has a key of its own, made from the Account key and the blob's content, and the event that names the blob carries that key.** The blob is encrypted with AES-256-GCM-SIV and named by the SHA-256 of the bytes the server stores. The same file stored twice in one Account is still one blob (ADR 0074). Reading a blob takes reading the event that names it, which is how a Collaborator already reaches one through the Task (ADR 0086), and a change of the Task's key never means encrypting its blobs again. The envelope lists the blobs an event names, so the server can still let a Collaborator fetch them and delete the ones nothing names any more.

**A Recovery key wraps the Account key, and the server keeps the wrapped key.** The Recovery key is 160 random bits, written as 32 letters and digits in groups of four, and shown once, when the Account is made. The server hands the wrapped key to a Machine once it has signed in with the emailed code. A new Machine therefore needs both: the code to sign in, and the Recovery key to read anything. Until it has the key, the Machine is signed in but syncs nothing, and Settings asks for the key. Any signed-in Machine can make a new Recovery key, which replaces the old one on the server. Each Machine keeps the Account key in `accounts.json`, beside its token.

**A Collaborator gets a shared Task's keys sealed to their Account.** The Account that started a Task invites another Account into it (ADR 0086). The invitation's envelope carries every epoch of the Task's key so far, each sealed to the invited Account's public key with HPKE (X25519, HKDF-SHA256, AES-256-GCM) in auth mode, and the invited Account's Machines open them with the key pair they derive from their own Account key and the starting Account's public key. Auth mode is what stops a server from inventing an invitation: in base mode anyone can seal a key to anyone, while in auth mode the server would also have to swap the starter's public key, which its fingerprint shows. Each Machine keeps the public keys it was first given and flags one that changes. Removing a Collaborator moves the Task to a new epoch. The removal is the last event of the old epoch, so the removed Collaborator can still read it, and its envelope carries the new key sealed to everyone who stays. A removed Collaborator keeps what they already had, as ADR 0086 says. The server keeps each Account's public key and hands it out with `accounts/find`, and by the Account's id to a Machine that has to open a key the Account sealed. The Collaborator list shows each Account's fingerprint, the start of a hash of its public key, so a key the server swapped shows when two people compare theirs.

**A Published copy is rendered and encrypted on the Machine, and its key goes in the address after `#`.** The daemon builds the copy from the history as ADR 0095 says, and now renders the page as well, with the renderer that moved out of the server into a crate of its own. It encrypts the page and each of its files with AES-256-GCM under the copy's key; browsers' WebCrypto has no AES-GCM-SIV. The associated data names the copy's id and the part (`concierge published v1`, the id, then `document`, or `file` and the file's number), so the server can't swap one file for another or move a part into another copy. The Machine picks the copy's id, 32 random bytes, and the copy's key comes from the Account key and that id, so every Machine of the Account can show the address again. A browser never sends what follows `#`, so the server serves the ciphertext and one fixed page whose script decrypts it in the browser. The page's policy lets that one script run, by its hash, and nothing else. `open_to` still decides who may fetch the ciphertext.

**When an Account's last Machine signs out, the server deletes the Account and everything it started.** That is the same in the app and in the operator's CLI. What would stay is ciphertext that only someone with the Recovery key could read, so it goes, and the Machines of the Account's Collaborators drop the Tasks it started at their next pull.

## Considered options

- **The server keeps plaintext, as ADR 0065 decided.** The operator could read every Task, which THE-310 rules out.
- **Blobs encrypted with their Task's key.** Removing a Collaborator would mean uploading every blob of the Task again, and the same file in two Tasks would be stored twice.
- **A passphrase instead of a Recovery key.** The server holds the wrapped key, so a passphrase people can remember is one the operator can guess offline.
- **AES-256-GCM-SIV for Published copies, with an implementation of it in the page's JavaScript.** The page would carry its own cryptography for nothing: a copy's key encrypts a handful of things, each under a fresh random nonce.
- **Keeping the server's renderer and sending it the decrypted copy.** The server would read the Task, which is what this decision removes.

## Consequences

- If the Recovery key and every Machine are lost, the Account's data is gone for good. The operator can't recover it.
- The operator still sees metadata: email addresses, Machine names, which Tasks exist and which events are about the same thing, who shares what, sizes and timing, and IP addresses.
- Signing out an Account's last Machine deletes the Account from the server, and that can't be undone.
- The server can't check that an envelope tells the truth about its payload. A Machine that lies there hurts only its own Account's Tasks, and the facts sharing depends on are still checked against the Task's starter (ADR 0086).
- ADR 0095's "a fix to the renderer reaches every copy already published" no longer holds: a copy keeps the page it was published with, and reading it needs JavaScript.
- A key the server swaps during an invitation goes unnoticed unless the two people compare fingerprints.
- The key id of a Project's events names the Project, so the server also sees which Automations belong to which Project.
- Two Machines of the starting Account that remove different Collaborators at the same moment both move the Task to the same next epoch, and each seals it to the Collaborator the other removed. The server stops passing the Task to a removed Collaborator anyway (ADR 0086), so this matters only against a server that keeps passing it. Re-keying once more after such a crossing is left for later.
- A shared Task's first events can reach a Collaborator before the invitation that carries their key. Their Machine keeps them aside, unread, until the key arrives.
- An Account made before its Machines had keys, which only a development build can have, stays locked until its Machine signs out and in again.
- The server's CLI lists Published copies by id and Account, without their titles.
