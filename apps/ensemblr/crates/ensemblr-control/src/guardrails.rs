//! The guardrails' pure core (phase 12's §3.7; Builder B): the counts a
//! call would spend, checked against `app.agentControl`'s numbers on a
//! clock the tests fake, and the reservation the daemon's ledger settles or
//! refunds. The daemon keeps the ledger (`control::ledger`, a local table).
