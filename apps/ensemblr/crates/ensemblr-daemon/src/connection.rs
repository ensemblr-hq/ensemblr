//! One client's connection: the handshake, then each request answered
//! from its own task, `Status`, `Stop` and subscriptions here, the rest by
//! `ops::handle`, and every frame out through the connection's
//! `outbox::Outbox` (phase 4, Builder B).
