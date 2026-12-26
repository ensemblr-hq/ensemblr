# The `automation` Origin

Applies to Ensemblr. Amends ADR 0111's list of Origins and ADR 0112's list of ops only the Concierge may call. Extends ADR 0121, 0122, 0124, 0180, 0229 and 0237. ADR 0250 covers the automations that carry this Origin. ADR 0252 is separate: it changes `messageConcierge` for the senders allowed today, and this Origin gets no access to that op. Extended by ADR 0275: the lineage's `AutomationRef` says whether an issue pickup started the Session.

Each run of a Project automation calls the Control layer with an identity of its own. It can create a Workspace and start an AFK root Orchestrator, which only the Concierge could do, and it can do nothing else.

## Decision

### The Origin and its token

- `OriginKind::Automation { project, automation, run }` has `workspace: None` and a `Tree` variant of its own, so ADR 0111's guardrails count per run. The root start rate of 10 a minute applies.
- The token is minted when a run's process starts, held in memory only and passed through the environment, never on a command line. It is revoked when the run ends, times out, is cancelled or the daemon stops.
- In `ensemblr-control`'s `registry.rs`: `Registry::mint_automation(project, automation, run) -> Option<Token>` and `Registry::release_automation(run) -> bool`.

### Five ops

The Origin may call exactly `listModels`, `listWorkspaces`, `createWorkspace`, `listTabs` and `startConversation`. Every other op answers `denied-permission`, `setWorkspaceStatus` and `messageConcierge` included. This differs from the Bridge and the withheld sets, which answer `denied-scope`: a token whose Origin has no place for an op is refused for its permission, and `denied-scope` is kept for an id that reaches another Project. The tool list shows the Origin only these five.

For this Origin the policy treats a call as AFK, since nobody is there to confirm:

- A control write is approved at the dispatch boundary.
- A peer or a named frontier model is refused `denied-permission`, as AFK refuses them.
- The Workspace's Permission mode still applies: Read only refuses a write. `createWorkspace` has no Workspace yet and uses the app default.

### Project scope

Scope is modelled on the Concierge's linked Projects (ADR 0124 and 0180). An id that reaches another Project answers `denied-scope`, and `listWorkspaces` lists only the run's Project.

### What changes on the five ops

- **`listWorkspaces`** keeps its args and answer, filtered to the run's Project.
- **`listModels`** is unchanged and now allowed.
- **`createWorkspace`** gains `source`, one of:

  | `source` | Maps to |
  | --- | --- |
  | `{kind: "base", base?}` | `SourceRequest::DefaultBranch` |
  | `{kind: "branch", branch}` (adopt) | `SourceRequest::Branch { duplicate: false }` |
  | `{kind: "pullRequest", number}` | `SourceRequest::PullRequest` |
  | `{kind: "linearIssue", identifier}` | `SourceRequest::LinearIssue` |
  | `{kind: "forgeIssue", number}` | `SourceRequest::Issue` |

  `projectId` becomes optional for this Origin: left out, it is the run's Project, and any other answers `denied-scope`. `source` together with `baseBranch` is invalid. `name` keeps today's validation. The new Workspace is not focused in the app, since nobody is watching.

  A Linear identifier is resolved across the connected Linear accounts as ADR 0229's `OpenLinearIssue` does: none or two matching accounts is a refusal. The resolution is one function in `ensemblr-daemon`, used by this op and by the later `ensemblr workspace create --linear`.
- **`listTabs`** gains `status` for every Origin, using the `status_word` vocabulary: `starting` through `failed`, and `closed`. For this Origin alone it also gains:
  - `firstPrompt`: the Session's first user message, `null` before one is sent. The whole message is redacted with the transcript redactor first and then cut to its first 500 characters, so a secret that crosses the cut can't leave a prefix of itself.
  - `omittedOpenTabs`, always present: how many open tabs were left out to fit the 32,000-character payload budget, an explicit `0` when none were.

  `title` may be `null`.
- **`startConversation`** lets this Origin pass `workspaceId`, `afkMode` and `planMode`, which were the Concierge's alone. It opens a root Orchestrator (depth 0) with its own spawn tree, as from the Concierge. The lineage records which automation run started it: `Lineage.automation: Option<AutomationRef { project, automation, run }>`, with a serde default so older logs still read.

## Considered options

- **Let the Origin call `setWorkspaceStatus` and `messageConcierge`.** The one consumer calls neither, and each widens what an unattended token can do.
- **Answer `denied-scope` for the other ops**, as the Bridge does. The Bridge's scope is a set of Projects it may reach, and this Origin's refusals are about the op itself.
- **Let the Origin call as a person would, with confirmations.** Nobody is there to answer one, so it is treated as AFK.

## Consequences

The wire additions:

- `PROTOCOL_VERSION` goes from 77 to 78.
- `Lineage.automation`, which reaches clients through the Session record.
- The Control layer's `/invoke` args and answers above: `createWorkspace.source`, the optional `projectId`, `listTabs`' `status`, `firstPrompt` and `omittedOpenTabs`, and the three flags `startConversation` now takes from this Origin.
- `IntegrationsRequest::ResolveLinearIssue` and `IntegrationsResponse::LinearIssueResolved`, which resolve an identifier to its account and issue and refuse none or several matching accounts. The CLI calls them.

No other Origin's access changes. The Concierge and the Bridge keep their ops, and `listTabs`' `status` is the only addition any other Origin sees.
