//! JSON messages exchanged over the WebSocket. Every message has a `type` field.

use crate::game::{Action, Event, View};
use serde::{Deserialize, Serialize};

/// Client to server.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    /// Create a lobby and become its host.
    Create { name: String },
    /// Check whether an invite code belongs to an open lobby (before asking for a name).
    Check { code: String },
    /// Join a lobby with an invite code.
    Join { code: String, name: String },
    /// Take your seat back after a disconnect.
    Reconnect { token: String },
    /// Leave the lobby (in a running game this counts as a disconnect).
    Leave,
    /// Host only, lobby only.
    Kick { player: u32 },
    /// Host only, lobby only: add a bot player, while there are fewer than
    /// [`MAX_WITH_BOTS`](crate::net::MAX_WITH_BOTS) players.
    AddBot,
    /// Host only, needs at least 2 players.
    Start,
    /// Host only: back to the lobby (same code) after the game, or aborting a running game.
    Restart,
    /// Host only: make another player the host.
    TransferHost { player: u32 },
    /// Host only, lobby only: seconds per turn, one of [`TURN_SECONDS`](crate::net::TURN_SECONDS).
    Settings { turn_secs: u64 },
    /// The "buuh" signal, needed before laying an 11.
    Buuh,
    /// Turn AFK on or off.
    Afk { on: bool },
    /// A game action. `epoch` is the epoch of the view the action is based on.
    Action { epoch: u64, action: Action },
}

/// Server to client.
// Boxed where it's queued (`net::Out`), so the size difference doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    /// Answer to `check`: the code belongs to an open lobby.
    CodeValid { code: String },
    /// You're in a lobby/game. Keep `token` to reconnect.
    Joined { code: String, token: String, you: u32 },
    Lobby { code: String, host: u32, players: Vec<LobbyPlayer>, expires_in_ms: u64, turn_secs: u64 },
    /// The game state as you may see it, plus what happened since the last update.
    Game {
        view: View,
        seats: Vec<SeatInfo>,
        events: Vec<Event>,
        deadline_ms: Option<u64>,
        paused: bool,
        /// Player id of the host.
        host: u32,
        /// The time limits of this game, for showing the timer.
        turn_ms: u64,
        choice_ms: u64,
    },
    GameOver { ranking: Vec<RankEntry> },
    /// The host changed (player id).
    Host { host: u32 },
    /// The game ended without a result.
    Aborted { reason: String },
    LobbyExpired,
    /// You were removed from the lobby or game.
    Kicked { reason: String },
    /// Your action was based on an outdated state and was ignored.
    Stale { epoch: u64 },
    Error { message: String },
}

#[derive(Clone, Debug, Serialize)]
pub struct LobbyPlayer {
    pub id: u32,
    pub name: String,
    /// Played by the server's bot, not by a person.
    pub bot: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct SeatInfo {
    pub id: u32,
    pub name: String,
    pub connected: bool,
    pub afk: bool,
    /// Played by the server's bot, not by a person (never `connected`).
    pub bot: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RankEntry {
    pub place: usize,
    pub seat: usize,
    pub id: u32,
    pub name: String,
}
