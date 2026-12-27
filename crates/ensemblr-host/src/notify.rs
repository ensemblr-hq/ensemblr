//! The transport to `org.freedesktop.Notifications`: listening for what
//! becomes of notifications and raising them. What to raise, and what a
//! click does, are each process's own.

use std::time::Duration;

use serde::Serialize;
use tokio::time::timeout;
use zbus::message::Type;
use zbus::zvariant::DynamicType;
use zbus::{Connection, MatchRule, MessageStream};

/// The notification server's well-known name and interface.
pub const NOTIFICATIONS: &str = "org.freedesktop.Notifications";

/// Where the notification server serves it.
pub const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

/// The notification server's signals, as `connection` hears them. Listen
/// before raising anything, so none is missed.
///
/// # Errors
///
/// When the bus refuses the match rule.
pub async fn signals(connection: &Connection) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface(NOTIFICATIONS)?
        .path(NOTIFICATIONS_PATH)?
        .build();
    MessageStream::for_match_rule(rule, connection, None).await
}

/// Raises a notification on `connection` with `arguments`, `Notify`'s, and
/// returns the id the server gave it. The server gets `patience` to answer.
///
/// # Errors
///
/// What went wrong, in words for a log: the server didn't answer, refused,
/// or answered something other than an id.
pub async fn notify<A>(
    connection: &Connection,
    arguments: &A,
    patience: Duration,
) -> Result<u32, String>
where
    A: Serialize + DynamicType,
{
    let call = connection.call_method(
        Some(NOTIFICATIONS),
        NOTIFICATIONS_PATH,
        Some(NOTIFICATIONS),
        "Notify",
        arguments,
    );
    let reply = timeout(patience, call)
        .await
        .map_err(|_elapsed| "the notification server didn't answer in time".to_owned())?
        .map_err(|error| error.to_string())?;
    reply
        .body()
        .deserialize()
        .map_err(|error| format!("the notification server's answer isn't an id: {error}"))
}
