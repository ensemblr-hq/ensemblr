//! Ensemblr's control layer (phase 12, TSC-324; ADR 0111, ADR 0122): the
//! tools agents drive the app with, as one table, and everything that
//! decides who may call which. The daemon starts the server and implements
//! [`Dispatch`]; nothing here reaches the daemon's state.
//!
//! - [`op`] and [`table`]: the 54 MCP tools and the ten `/invoke`-only
//!   ops (the last five the Concierge Bridge's), each with its gate, who
//!   it is withheld from and whether it blocks. Data, frozen.
//! - [`args`]: every op's arguments, strict, with their schemas and the
//!   alias rewrite; the conformance test holds their names against
//!   Ensemblr 0.2's reference (`tests/fixtures/tools-0.2.json`).
//! - [`envelope`]: `{ok: true, result}` or `{ok: false, code, error}`.
//! - [`audience`], [`origin`] and [`policy`]: who is calling (the token
//!   decides, never the agent), and the one decision that both cuts the
//!   tool list and refuses the call, from one look at what it names
//!   (ADR 0270).
//! - [`guardrails`] and [`frontier`]: the budgets and the frontier tier.
//! - [`server`], [`registry`] and [`dispatch`]: the loopback server, the
//!   tokens, and the seam the daemon answers through.
//! - [`describe`], [`plugin`] and [`fit`]: what the model reads, the
//!   `ensemblr` skill, and the 32 000-character fit.
//! - [`bridge`]: the Concierge Bridge's mailbox, where `message_concierge`
//!   waits for the Concierge daemon's long poll (phase 13, ADRs 0124 and
//!   0126).
//!
//! Ownership (phase 12's contracts): the table, the arguments' frame, the
//! envelope, the audience and origin types, the dispatch seam and the fit
//! are the lead's; A owns the server and the registry, B the policy, the
//! guardrails and the frontier tier, C the descriptions and the plugin; each
//! argument file is the Builder's whose ops it holds.

pub mod args;
pub mod audience;
pub mod bridge;
pub mod describe;
pub mod dispatch;
pub mod envelope;
pub mod factory;
pub mod fit;
pub mod frontier;
pub mod guardrails;
pub mod op;
pub mod origin;
pub mod plugin;
pub mod policy;
pub mod registry;
pub mod server;
pub mod table;

pub use args::OpArgs;
pub use audience::{Audience, AudienceKind, ConfirmKind, Moment, Seen, SeenProject, SeenSession};
pub use dispatch::{Dispatch, Pending};
pub use envelope::{Code, Envelope, Reply};
pub use op::Op;
pub use origin::{LeaseId, Origin, OriginKind, Token, Tree};
