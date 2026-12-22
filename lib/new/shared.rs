//! What the server and the clients both use.

/// What the server tells a player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Message {
    /// The player's coins, after a change.
    Coins(i64),
    /// Every coin was found.
    AllFound { seconds: f64 },
}

/// The remote that carries each [`Message`].
pub const REMOTE: &str = "Messages";
